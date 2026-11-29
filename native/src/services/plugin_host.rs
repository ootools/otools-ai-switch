//! Uniform lifecycle hooks and deferred, capability-checked host commands.
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;
#[derive(Debug, Default)]
pub struct HookOutcome {
    pub actions: Vec<Value>,
    pub value: Option<Value>,
    pub error: Option<String>,
}
static DIAGNOSTICS: OnceLock<Mutex<VecDeque<Value>>> = OnceLock::new();
static DIAGNOSTIC_ID: AtomicU64 = AtomicU64::new(0);
fn push_diagnostic(mut row: Value) {
    row["time"] = json!(chrono::Utc::now().to_rfc3339());
    let mut rows = DIAGNOSTICS
        .get_or_init(|| Mutex::new(VecDeque::new()))
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    // Preserve failure/conflict evidence while aggregating high-frequency no-op
    // and stream transformations. This is an aggregate across all accounts.
    if row["kind"] == "execution"
        && (row["outcome"] == "unchanged"
            || row["phase"] == "onStreamEvent" && row["outcome"] == "transformed")
    {
        if let Some(index) = rows.iter().position(|old| {
            old["plugin"] == row["plugin"]
                && old["phase"] == row["phase"]
                && old["outcome"] == row["outcome"]
        }) {
            let old = rows.remove(index).unwrap();
            row["count"] = json!(old["count"].as_u64().unwrap_or(1) + 1);
        }
    }
    row["id"] = json!(DIAGNOSTIC_ID.fetch_add(1, Ordering::Relaxed) + 1);
    if rows.len() >= 256 {
        rows.pop_front();
    }
    rows.push_back(row);
}
pub fn log(plugin: &str, level: &str, message: &str) {
    push_diagnostic(
        json!({"plugin":plugin,"level":level,"message":message.chars().take(1024).collect::<String>(),"kind":"log"}),
    );
}
/// Metadata only: no raw payloads, header values, account secrets or error bodies.
pub fn trace(
    plugin: &str,
    phase: &str,
    outcome: &str,
    message: &str,
    actions: &[String],
    duration_ms: Option<u64>,
) {
    push_diagnostic(
        json!({"plugin":plugin,"level":if matches!(outcome,"failed"|"rejected"){"error"}else if outcome=="ignored"{"warn"}else{"info"},"kind":"execution","phase":phase,"outcome":outcome,"message":message.chars().take(1024).collect::<String>(),"actions":actions.iter().take(32).map(|a|a.chars().take(80).collect::<String>()).collect::<Vec<_>>(),"duration_ms":duration_ms}),
    );
}
pub fn first_action(
    outcomes: Vec<(String, HookOutcome)>,
    phase: &str,
    kinds: &[&str],
) -> Option<(String, Value)> {
    let mut selected: Option<(String, Value)> = None;
    for (plugin, outcome) in outcomes {
        for action in outcome.actions {
            let Some(kind) = action["type"].as_str().filter(|k| kinds.contains(k)) else {
                continue;
            };
            if let Some((winner, _)) = &selected {
                trace(
                    &plugin,
                    phase,
                    "ignored",
                    &format!("前面的插件 {winner} 已给出决定，本动作未采用"),
                    &[kind.into()],
                    None,
                );
            } else {
                trace(
                    &plugin,
                    phase,
                    "selected",
                    "采用首个符合阶段的动作",
                    &[kind.into()],
                    None,
                );
                selected = Some((plugin.clone(), action));
            }
        }
    }
    selected
}
pub fn diagnostics() -> Vec<Value> {
    DIAGNOSTICS
        .get_or_init(|| Mutex::new(VecDeque::new()))
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .cloned()
        .collect()
}
pub fn invoke(id: &str, hook: &str, event: &Value, context: &Value, config: &Value) -> HookOutcome {
    let Some(binding) = crate::services::plugin_middleware::loaded(id) else {
        return HookOutcome::default();
    };
    invoke_bound(&binding, id, hook, event, context, config)
}
fn effective_value_changed(hook: &str, event: &Value, next: &Value) -> bool {
    if !matches!(hook, "onRequestHeaders" | "onResponseHeaders") {
        return next != event;
    }
    let Some(patch) = next.get("headers").and_then(Value::as_object) else {
        return false;
    };
    let normalized = |value: &Value| -> serde_json::Map<String, Value> {
        value
            .get("headers")
            .and_then(Value::as_object)
            .map(|h| {
                h.iter()
                    .map(|(k, v)| (k.to_ascii_lowercase(), v.clone()))
                    .collect()
            })
            .unwrap_or_default()
    };
    let before = normalized(event);
    let mut after = before.clone();
    for (key, value) in patch {
        if value.is_null() {
            after.remove(&key.to_ascii_lowercase());
        } else {
            after.insert(key.to_ascii_lowercase(), value.clone());
        }
    }
    before != after
}
fn diagnostic_failure(error: &str) -> (&'static str, &'static str) {
    if error == "hook_failed" {
        return ("failed", "脚本执行失败或超时，未提交动作");
    }
    if error.starts_with("Missing declared capability") {
        return ("rejected", "插件未声明此动作所需的宿主能力");
    }
    if error.contains("phase")
        || error.contains("only valid")
        || error.contains("belongs to")
        || error.contains("onFailure")
    {
        return ("rejected", "该动作不允许在当前生命周期阶段执行");
    }
    if error.contains("bound by host") {
        return ("rejected", "动作不能指定当前调用作用域之外的账号或插件");
    }
    if error.contains("Unknown action") {
        return ("rejected", "动作类型或参数字段不受宿主接口支持");
    }
    if error == "too_many_actions" {
        return ("rejected", "单次钩子返回超过 32 个动作");
    }
    ("rejected", "动作参数格式无效或超出允许范围")
}
pub fn invoke_bound(
    binding: &crate::services::plugin_middleware::LoadedPlugin,
    id: &str,
    hook: &str,
    event: &Value,
    context: &Value,
    config: &Value,
) -> HookOutcome {
    if !binding
        .descriptor
        .as_ref()
        .is_some_and(|d| d.hooks.iter().any(|h| h == hook))
    {
        return HookOutcome::default();
    }
    let started = Instant::now();
    let result = invoke_bound_inner(binding, id, hook, event, context, config);
    let phase = event["phase"].as_str().unwrap_or(hook);
    let actions = result
        .actions
        .iter()
        .filter_map(|a| a["type"].as_str().map(str::to_owned))
        .collect::<Vec<_>>();
    let (outcome, message) = if let Some(error) = result.error.as_deref() {
        diagnostic_failure(error)
    } else if !actions.is_empty() {
        ("proposed", "插件提出动作，是否采用见后续决策/提交记录")
    } else if result
        .value
        .as_ref()
        .is_some_and(|v| effective_value_changed(hook, event, v))
    {
        ("transformed", "插件返回内容变换")
    } else {
        ("unchanged", "未修改内容，也未提出动作")
    };
    trace(
        id,
        phase,
        outcome,
        message,
        &actions,
        Some(started.elapsed().as_millis() as u64),
    );
    result
}
fn invoke_bound_inner(
    binding: &crate::services::plugin_middleware::LoadedPlugin,
    id: &str,
    hook: &str,
    event: &Value,
    context: &Value,
    config: &Value,
) -> HookOutcome {
    let Some(descriptor) = binding.descriptor.as_ref() else {
        return HookOutcome::default();
    };
    if !descriptor.hooks.iter().any(|h| h == hook) {
        return HookOutcome::default();
    }
    let mut ctx = context.clone();
    if !ctx.is_object() {
        ctx = json!({});
    }
    ctx["config"] = crate::services::plugin_contract::merge_config(&descriptor.defaults, config);
    ctx["plugin_id"] = json!(id);
    ctx["phase"] = json!(hook);
    let result =
        crate::services::plugin_middleware::lifecycle_bound(&binding, id, hook, event, &ctx);
    let Some(result) = result else {
        log(
            id,
            "error",
            "Hook failed or exceeded budget; no actions committed",
        );
        return HookOutcome {
            error: Some("hook_failed".into()),
            ..Default::default()
        };
    };
    let actions = result
        .get("actions")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    if actions.len() > 32 {
        return HookOutcome {
            error: Some("too_many_actions".into()),
            ..Default::default()
        };
    }
    for action in &actions {
        let kind = action["type"].as_str().unwrap_or("");
        let phase = event["phase"].as_str().unwrap_or("");
        let can_write = hook == "onComplete" || (hook == "onFailure" && phase == "account_event");
        if kind == "account.failure" && phase != "account_failure" {
            let message="recordFailure belongs to the account_failure settlement phase; use account.update for explicit state changes";
            log(id, "error", message);
            return HookOutcome {
                error: Some(message.into()),
                ..Default::default()
            };
        }
        if (kind.starts_with("account.") || kind.starts_with("state."))
            && !can_write
            && !(kind == "account.failure" && phase == "account_failure")
        {
            let message="Persistent actions are only valid in account_event/onComplete; no actions committed";
            log(id, "error", message);
            return HookOutcome {
                error: Some(message.into()),
                ..Default::default()
            };
        }
        if kind == "request.replace" && phase != "request_recovery" {
            return HookOutcome {
                error: Some(
                    "Request replacement is only valid before output in request_recovery".into(),
                ),
                ..Default::default()
            };
        }
        if ["retry", "next_account", "return", "continue"].contains(&kind)
            && !["before_output", "stream"].contains(&phase)
        {
            let message = "Recovery actions are only valid in before_output/stream phases";
            log(id, "error", message);
            return HookOutcome {
                error: Some(message.into()),
                ..Default::default()
            };
        }
        if let Err(error) = validate_action(&descriptor.capabilities, hook, action) {
            log(id, "error", &error);
            return HookOutcome {
                error: Some(error),
                ..Default::default()
            };
        }
    }
    for action in &actions {
        if action["type"] == "log" {
            log(
                id,
                action["level"].as_str().unwrap_or("info"),
                action["message"].as_str().unwrap_or(""),
            );
        }
    }
    let capability = match hook {
        "onRequest" | "onRequestHeaders" => "request.transform",
        "onResponse" | "onResponseHeaders" => "response.transform",
        "onStreamEvent" => "stream.transform",
        _ => "",
    };
    let value = if descriptor.capabilities.iter().any(|c| c == capability) {
        result.get("value").cloned()
    } else {
        None
    };
    HookOutcome {
        actions,
        value,
        error: None,
    }
}
pub fn validate_action(capabilities: &[String], hook: &str, action: &Value) -> Result<(), String> {
    let kind = action
        .get("type")
        .and_then(Value::as_str)
        .ok_or("Action has no type")?;
    let capability = match kind {
        "request.replace" => "request.transform",
        "retry" | "next_account" | "return" => "retry.request",
        "continue" => "stream.continue",
        "account.update" | "account.failure" | "account.success" => "account.write",
        "state.set" | "state.increment" => "state.write",
        "log" => "diagnostics.log",
        _ => return Err(format!("Unknown host action: {kind}")),
    };
    let allowed: &[&str] = match kind {
        "account.update" => &["type", "status", "cooldown_seconds"],
        "account.failure" => &[
            "type",
            "cooldown_seconds",
            "error_status_enabled",
            "threshold",
            "rule_id",
            "rule_name",
            "message",
        ],
        "account.success" => &["type"],
        "state.set" => &["type", "key", "value"],
        "state.increment" => &["type", "key", "amount"],
        "request.replace" => &["type", "body"],
        "log" => &["type", "level", "message"],
        _ => &[
            "type",
            "rule_id",
            "rule_name",
            "action",
            "class",
            "observed",
        ],
    };
    if action
        .as_object()
        .is_some_and(|a| a.keys().any(|k| !allowed.contains(&k.as_str())))
    {
        return Err("Unknown action option; no options are silently ignored".into());
    }
    if !capabilities.iter().any(|c| c == capability) {
        return Err(format!("Missing declared capability: {capability}"));
    }
    if action.get("account_id").is_some() || action.get("plugin_id").is_some() {
        return Err("Action target is bound by host context".into());
    }
    if ["retry", "next_account", "continue", "return"].contains(&kind) && hook != "onFailure" {
        return Err("Recovery action is invalid in this phase".into());
    }
    if let Some(s) = action.get("status") {
        if !["ok", "error"].iter().any(|v| s.as_str() == Some(v)) {
            return Err("Plugin status must be ok or error".into());
        }
    }
    if action
        .get("cooldown_seconds")
        .filter(|v| !v.is_null())
        .is_some_and(|v| !v.as_u64().is_some_and(|v| v <= 86400))
    {
        return Err("cooldown_seconds must be 0..86400".into());
    }
    if kind == "request.replace" && (!action["body"].is_object() || hook != "onFailure") {
        return Err("request.replace requires a JSON object from onFailure".into());
    }
    if action
        .get("threshold")
        .is_some_and(|v| !v.as_u64().is_some_and(|v| (1..=1000).contains(&v)))
    {
        return Err("Failure threshold must be 1..1000".into());
    }
    if action
        .get("error_status_enabled")
        .is_some_and(|v| !v.is_boolean())
    {
        return Err("error_status_enabled must be boolean".into());
    }
    if action.get("class").is_some_and(|v| {
        serde_json::from_value::<crate::models::route_credential::RouteFailureClass>(v.clone())
            .is_err()
    }) {
        return Err("Unknown recovery class".into());
    }
    if kind.starts_with("state.") {
        if !action["key"]
            .as_str()
            .is_some_and(|s| !s.is_empty() && s.len() <= 128)
        {
            return Err("Invalid state key".into());
        }
        if action.to_string().len() > 65536 {
            return Err("State value exceeds 64KiB".into());
        }
        if kind == "state.increment"
            && !action["amount"]
                .as_i64()
                .is_some_and(|n| (-1000000..=1000000).contains(&n))
        {
            return Err("Invalid counter increment".into());
        }
    }
    Ok(())
}
pub fn enabled(
    pipeline: &crate::models::pipeline::PipelineConfig,
) -> Vec<&crate::models::pipeline::PluginInstance> {
    [&pipeline.request, &pipeline.response, &pipeline.recovery]
        .into_iter()
        .filter(|lane| lane.mode != crate::models::pipeline::PipelineMode::Passthrough)
        .flat_map(|lane| lane.chain.iter().filter(|p| p.enabled))
        .collect()
}
pub fn dispatch(
    pipeline: &crate::models::pipeline::PipelineConfig,
    hook: &str,
    event: &Value,
    context: &Value,
) -> Vec<(String, HookOutcome)> {
    let mut value = event.clone();
    let mut header_owners = std::collections::HashMap::<String, (String, Value)>::new();
    let lanes: Vec<_> = match hook {
        "onRequest" | "onRequestHeaders" => vec![&pipeline.request],
        "onResponse" | "onResponseHeaders" | "onStreamEvent" => {
            vec![&pipeline.response, &pipeline.recovery]
        }
        _ => vec![&pipeline.request, &pipeline.response, &pipeline.recovery],
    };
    let mut seen = std::collections::HashSet::new();
    lanes
        .into_iter()
        .filter(|l| l.mode != crate::models::pipeline::PipelineMode::Passthrough)
        .flat_map(|l| l.chain.iter().filter(|p| p.enabled))
        .filter(|p| seen.insert(p.id.clone()))
        .map(|p| {
            let outcome = invoke(&p.id, hook, &value, context, &p.config);
            if let Some(next) = &outcome.value {
                if matches!(hook, "onRequestHeaders" | "onResponseHeaders") {
                    if let Some(patch) = next.get("headers").and_then(Value::as_object) {
                        let headers = value["headers"].as_object_mut();
                        if let Some(headers) = headers {
                            for (name, v) in patch {
                                let key = name.to_ascii_lowercase();
                                if let Some((previous, old)) = header_owners.get(&key) {
                                    if old != v {
                                        trace(
                                            &p.id,
                                            hook,
                                            "overrode",
                                            &format!("按顺序覆盖 {previous} 的请求头字段 {key}"),
                                            &[],
                                            None,
                                        );
                                    }
                                }
                                header_owners.insert(key, (p.id.clone(), v.clone()));
                                headers.retain(|k, _| !k.eq_ignore_ascii_case(name));
                                if !v.is_null() {
                                    headers.insert(name.clone(), v.clone());
                                }
                            }
                        }
                    }
                } else {
                    value = next.clone();
                }
            }
            (p.id.clone(), outcome)
        })
        .collect()
}
