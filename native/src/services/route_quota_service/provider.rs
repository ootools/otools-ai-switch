//! Provider-specific official quota data. The account pool's `platform=codex`
//! is intentionally absent from this module's dispatch contract.
use serde::Serialize;
use serde_json::{json, Value};
use std::time::Duration;

const GEMINI_ENDPOINT: &str = "https://cloudcode-pa.googleapis.com";
const MAX_QUOTA_BODY_BYTES: usize = 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum OfficialQuotaProvider {
    OpenAi,
    Claude,
    Gemini,
    Grok,
}
impl OfficialQuotaProvider {
    pub(super) fn parse(provider: &str) -> Option<Self> {
        match provider.trim().to_ascii_lowercase().as_str() {
            "openai" => Some(Self::OpenAi),
            "claude" => Some(Self::Claude),
            "gemini" => Some(Self::Gemini),
            "grok" => Some(Self::Grok),
            _ => None,
        }
    }
    pub(super) fn as_str(self) -> &'static str {
        match self {
            Self::OpenAi => "openai",
            Self::Claude => "claude",
            Self::Gemini => "gemini",
            Self::Grok => "grok",
        }
    }
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub(super) struct OfficialQuotaWindow {
    pub id: String,
    pub label: String,
    pub remaining: Option<f64>,
    pub unit: Option<String>,
    pub reset_at: Option<String>,
}

#[derive(Debug, Clone)]
pub(super) struct GeminiQuota {
    pub subscription_type: Option<String>,
    pub project_id: Option<String>,
    pub windows: Vec<OfficialQuotaWindow>,
    pub message: Option<String>,
}

fn text(value: &Value, key: &str) -> Option<String> {
    value
        .get(key)?
        .as_str()
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(str::to_owned)
}

fn reset_time(value: &Value, key: &str) -> Option<String> {
    let time = text(value, key)?;
    chrono::DateTime::parse_from_rfc3339(&time).ok()?;
    Some(time)
}

/// Both official Codex used_percent and Claude utilization are percentages,
/// not fractions: 1 means 1% used, never 100% used.
pub(super) fn remaining_percent(value: &Value) -> Option<f64> {
    for key in [
        "used_percent",
        "usedPercent",
        "utilization",
        "utilized",
        "percent_used",
    ] {
        if let Some(raw) = value.get(key) {
            let used = raw.as_f64().or_else(|| raw.as_str()?.parse().ok())?;
            return (used.is_finite() && (0.0..=100.0).contains(&used)).then_some(100.0 - used);
        }
    }
    None
}

type RawWindow<'a> = Option<(&'a Value, &'static str)>;
type RawWindows<'a> = (RawWindow<'a>, RawWindow<'a>);

fn first_window<'a>(value: &'a Value, keys: &[&'static str]) -> RawWindow<'a> {
    for key in keys {
        if let Some(window) = value.get(*key) {
            return window.is_object().then_some((window, *key));
        }
    }
    None
}
fn window_has_data(window: RawWindow<'_>) -> bool {
    let Some((window, _)) = window else {
        return false;
    };
    if remaining_percent(window).is_some() {
        return true;
    }
    for key in [
        "limit",
        "allowed",
        "quota",
        "max",
        "total",
        "used",
        "usage",
        "consumed",
        "remaining",
        "remain",
        "left",
        "remaining_percent",
        "remainingPercent",
        "tokens_remaining",
        "remaining_tokens",
    ] {
        if window.get(key).is_some_and(|v| {
            v.as_f64().is_some()
                || v.as_str()
                    .and_then(|s| s.parse::<f64>().ok())
                    .is_some_and(|n| n.is_finite())
        }) {
            return true;
        }
    }
    for key in [
        "reset_at",
        "resetAt",
        "resets_at",
        "resetsAt",
        "reset_time",
        "resetTime",
        "expires_at",
        "expiresAt",
    ] {
        if window.get(key).is_some_and(|v| {
            v.as_i64().is_some()
                || v.as_str().is_some_and(|s| {
                    chrono::DateTime::parse_from_rfc3339(s).is_ok() || s.parse::<i64>().is_ok()
                })
        }) {
            return true;
        }
    }
    false
}
fn limit_windows(value: &Value) -> RawWindows<'_> {
    (
        first_window(
            value,
            &["primary_window", "primaryWindow", "five_hour", "fiveHour"],
        ),
        first_window(
            value,
            &[
                "secondary_window",
                "secondaryWindow",
                "weekly",
                "seven_day",
                "sevenDay",
            ],
        ),
    )
}
fn windows_have_data(windows: RawWindows<'_>) -> bool {
    window_has_data(windows.0) || window_has_data(windows.1)
}
fn exhausted(root: &Value, limit: &Value) -> bool {
    limit
        .get("limit_reached")
        .or_else(|| limit.get("limitReached"))
        .and_then(Value::as_bool)
        == Some(true)
        || limit.get("allowed").and_then(Value::as_bool) == Some(false)
        || root
            .get("rate_limit_reached_type")
            .or_else(|| root.get("rateLimitReachedType"))
            .is_some_and(|v| !v.is_null())
}
// Match the summary parser's selection order, including the selected metered feature.
// Metadata must never come from a different quota group than its remaining value.
fn codex_windows(value: &Value, depth: usize) -> Option<RawWindows<'_>> {
    if depth > 16 {
        return None;
    }
    if let Some(windows) = value
        .get("rate_limits")
        .or_else(|| value.get("rateLimits"))
        .and_then(|nested| codex_windows(nested, depth + 1))
    {
        return Some(windows);
    }
    if let Some(limit) = value.get("rate_limit").or_else(|| value.get("rateLimit")) {
        let windows = limit_windows(limit);
        if windows_have_data(windows) {
            return Some(windows);
        }
        if exhausted(value, limit) {
            return Some((None, None));
        }
    }
    if let Some(items) = value
        .get("additional_rate_limits")
        .or_else(|| value.get("additionalRateLimits"))
        .and_then(Value::as_array)
    {
        let mut fallback = None;
        for item in items {
            let Some(limit) = item.get("rate_limit").or_else(|| item.get("rateLimit")) else {
                continue;
            };
            let windows = limit_windows(limit);
            let windows = if windows_have_data(windows) {
                windows
            } else if exhausted(value, limit) {
                (None, None)
            } else {
                continue;
            };
            let feature = text(item, "metered_feature")
                .or_else(|| text(item, "meteredFeature"))
                .unwrap_or_default();
            if feature.eq_ignore_ascii_case("codex") {
                return Some(windows);
            }
            if fallback.is_none() {
                fallback = Some(windows);
            }
        }
        if fallback.is_some() {
            return fallback;
        }
    }
    if let Some(spend) = value
        .get("spend_control")
        .or_else(|| value.get("spendControl"))
    {
        if spend.get("reached").and_then(Value::as_bool) == Some(true) {
            return Some((Some((spend, "spend_control")), None));
        }
        let individual = first_window(spend, &["individual_limit", "individualLimit"]);
        if window_has_data(individual) {
            return Some((individual, None));
        }
    }
    let windows = (
        first_window(
            value,
            &["five_hour", "fiveHour", "primary_window", "primaryWindow"],
        ),
        first_window(
            value,
            &[
                "weekly",
                "seven_day",
                "sevenDay",
                "secondary_window",
                "secondaryWindow",
            ],
        ),
    );
    if windows_have_data(windows) {
        return Some(windows);
    }
    [
        "rate_limit",
        "rateLimit",
        "credits",
        "spend_control",
        "spendControl",
        "additional_rate_limits",
        "additionalRateLimits",
        "rate_limit_reset_credits",
        "rateLimitResetCredits",
    ]
    .iter()
    .any(|key| value.get(key).is_some())
    .then_some((None, None))
}
fn claude_windows(value: &Value, depth: usize) -> Option<RawWindows<'_>> {
    if depth > 16 {
        return None;
    }
    let primary = first_window(value, &["five_hour", "fiveHour"])
        .or_else(|| {
            value
                .get("rate_limit")
                .and_then(|v| first_window(v, &["five_hour"]))
        })
        .or_else(|| {
            value
                .get("rateLimit")
                .and_then(|v| first_window(v, &["fiveHour"]))
        });
    let weekly = first_window(value, &["seven_day", "sevenDay", "weekly"])
        .or_else(|| {
            value
                .get("rate_limit")
                .and_then(|v| first_window(v, &["seven_day"]))
        })
        .or_else(|| {
            value
                .get("rateLimit")
                .and_then(|v| first_window(v, &["sevenDay"]))
        });
    if windows_have_data((primary, weekly)) {
        return Some((primary, weekly));
    }
    value
        .get("usage")
        .and_then(|nested| claude_windows(nested, depth + 1))
}
fn find_window(provider: OfficialQuotaProvider, value: &Value, weekly: bool) -> RawWindow<'_> {
    let windows = if provider == OfficialQuotaProvider::Claude {
        claude_windows(value, 0)
    } else {
        codex_windows(value, 0)
    }?;
    if weekly {
        windows.1
    } else {
        windows.0
    }
}

pub(super) fn standard_remaining_percent(
    provider: OfficialQuotaProvider,
    value: &Value,
    weekly: bool,
) -> Option<f64> {
    let (window, _) = find_window(provider, value, weekly)?;
    for key in ["remaining_percent", "remainingPercent"] {
        if let Some(raw) = window.get(key) {
            let remaining = raw.as_f64().or_else(|| raw.as_str()?.parse().ok())?;
            return (remaining.is_finite() && (0.0..=100.0).contains(&remaining))
                .then_some(remaining);
        }
    }
    remaining_percent(window)
}

pub(super) fn standard_window_metadata(
    provider: OfficialQuotaProvider,
    value: &Value,
    weekly: bool,
) -> (String, Option<String>) {
    let found = find_window(provider, value, weekly);
    let seconds = found
        .and_then(|(window, _)| {
            window
                .get("limit_window_seconds")
                .or_else(|| window.get("limitWindowSeconds"))
        })
        .and_then(|v| v.as_u64().or_else(|| v.as_str()?.parse().ok()))
        .filter(|s| *s > 0);
    let key = found.map(|(_, key)| key).unwrap_or("");
    let label = match seconds {
        _ if matches!(
            key,
            "individual_limit" | "individualLimit" | "spend_control"
        ) =>
        {
            "消费额度".into()
        }
        Some(604800) => "周额度".into(),
        Some(86400) => "日额度".into(),
        Some(s) if s % 3600 == 0 => format!("{}H额度", s / 3600),
        Some(s) if s % 60 == 0 => format!("{}分钟额度", s / 60),
        Some(s) => format!("{s}秒额度"),
        None if matches!(key, "five_hour" | "fiveHour")
            || (provider == OfficialQuotaProvider::Claude && !weekly) =>
        {
            "5H额度".into()
        }
        None if matches!(key, "seven_day" | "sevenDay" | "weekly")
            || (provider == OfficialQuotaProvider::Claude && weekly) =>
        {
            "周额度".into()
        }
        None if weekly => "次额度".into(),
        None => "主额度".into(),
    };
    let unit = found.and_then(|(window, _)| {
        if [
            "used_percent",
            "usedPercent",
            "remaining_percent",
            "remainingPercent",
            "utilization",
            "utilized",
            "percent_used",
        ]
        .iter()
        .any(|key| window.get(key).is_some())
        {
            Some("percent".into())
        } else if [
            "remaining",
            "remain",
            "left",
            "used",
            "limit",
            "tokens_remaining",
            "remaining_tokens",
        ]
        .iter()
        .any(|key| window.get(key).is_some())
        {
            Some("count".into())
        } else {
            None
        }
    });
    (label, unit)
}

pub(super) fn parse_gemini_windows(value: &Value) -> Vec<OfficialQuotaWindow> {
    let Some(buckets) = value.get("buckets").and_then(Value::as_array) else {
        return vec![];
    };
    buckets
        .iter()
        .take(200)
        .enumerate()
        .filter_map(|(index, bucket)| {
            let fraction = bucket
                .get("remainingFraction")
                .and_then(Value::as_f64)
                .filter(|v| v.is_finite() && (0.0..=1.0).contains(v));
            let amount = bucket
                .get("remainingAmount")
                .and_then(|v| {
                    v.as_str()
                        .and_then(|s| s.parse::<f64>().ok())
                        .or_else(|| v.as_f64())
                })
                .filter(|v| v.is_finite() && *v >= 0.0);
            let (remaining, unit) = if let Some(fraction) = fraction {
                // Round floating-point noise, retaining precision without turning 0 into unknown.
                (
                    Some((fraction * 10000.0).round() / 100.0),
                    Some("percent".to_string()),
                )
            } else if let Some(amount) = amount {
                (Some(amount), Some("count".to_string()))
            } else {
                (None, None)
            };
            let reset_at = reset_time(bucket, "resetTime");
            if remaining.is_none() && reset_at.is_none() {
                return None;
            }
            let model = text(bucket, "modelId").unwrap_or_else(|| "Gemini".into());
            let label = match text(bucket, "tokenType") {
                Some(kind) => format!("{model} ({kind})"),
                None => model.clone(),
            };
            Some(OfficialQuotaWindow {
                id: format!("{model}:{index}"),
                label,
                remaining,
                unit,
                reset_at,
            })
        })
        .collect()
}

pub(super) async fn fetch_gemini(
    client: &reqwest::Client,
    access_token: &str,
    config: &Value,
) -> Result<GeminiQuota, String> {
    fetch_gemini_at(client, access_token, config, GEMINI_ENDPOINT).await
}

// Protocol reference: google-gemini/gemini-cli, packages/core/src/code_assist/{server,types}.ts.
// Only loadCodeAssist and retrieveUserQuota: never onboard a user or change their tier.
async fn fetch_gemini_at(
    client: &reqwest::Client,
    access_token: &str,
    config: &Value,
    endpoint: &str,
) -> Result<GeminiQuota, String> {
    let configured_project = text(config, "gemini_project_id")
        .or_else(|| text(config, "project_id"))
        .or_else(|| text(config, "projectId"))
        .or_else(|| text(config, "cloudaicompanionProject"))
        .or_else(|| {
            config
                .get("raw")
                .and_then(|raw| text(raw, "project_id").or_else(|| text(raw, "projectId")))
        });
    let mut body = json!({"metadata":{"ideType":"GEMINI_CLI","pluginType":"GEMINI"}});
    if let Some(project) = &configured_project {
        body["cloudaicompanionProject"] = json!(project);
    }
    let load = post_gemini(client, endpoint, "loadCodeAssist", access_token, &body).await;
    let subscription_type = load.as_ref().ok().and_then(|value| {
        let tier = value
            .get("paidTier")
            .filter(|t| text(t, "name").or_else(|| text(t, "id")).is_some())
            .or_else(|| value.get("currentTier"))?;
        text(tier, "name").or_else(|| text(tier, "id"))
    });
    let project_id = load
        .as_ref()
        .ok()
        .and_then(|v| text(v, "cloudaicompanionProject"))
        .or(configured_project);
    let Some(project) = &project_id else {
        if subscription_type.is_none() {
            return Err(load.err().unwrap_or_else(|| {
                "Gemini 未返回项目标识；请先在官方 Gemini CLI 完成登录与初始化".into()
            }));
        }
        return Ok(GeminiQuota {
            subscription_type,
            project_id,
            windows: vec![],
            message: Some(
                "已获取 Gemini 订阅；未返回项目标识，暂无法查询模型额度，请先在官方 CLI 完成初始化"
                    .into(),
            ),
        });
    };
    match post_gemini(
        client,
        endpoint,
        "retrieveUserQuota",
        access_token,
        &json!({"project":project}),
    )
    .await
    {
        Ok(value) => {
            let windows = parse_gemini_windows(&value);
            let message = windows
                .is_empty()
                .then(|| "Gemini 接口暂未提供可显示的模型额度".into());
            Ok(GeminiQuota {
                subscription_type,
                project_id,
                windows,
                message,
            })
        }
        Err(error) if subscription_type.is_some() => Ok(GeminiQuota {
            subscription_type,
            project_id,
            windows: vec![],
            message: Some(error),
        }),
        Err(error) => Err(error),
    }
}

async fn post_gemini(
    client: &reqwest::Client,
    endpoint: &str,
    method: &str,
    access_token: &str,
    body: &Value,
) -> Result<Value, String> {
    let mut response = client
        .post(format!("{endpoint}/v1internal:{method}"))
        .bearer_auth(access_token)
        .header("accept", "application/json")
        .header(
            "user-agent",
            format!("ai-switch/{}", env!("CARGO_PKG_VERSION")),
        )
        .timeout(Duration::from_secs(20))
        .json(body)
        .send()
        .await
        .map_err(|_| format!("Gemini {method} 请求失败，请检查网络与凭证"))?;
    if !response.status().is_success() {
        // Never surface response bodies, token-bearing URLs, or request headers.
        return Err(format!(
            "Gemini {method} 查询失败（HTTP {}）",
            response.status().as_u16()
        ));
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| "Gemini 额度响应读取失败".to_string())?
    {
        if bytes.len() + chunk.len() > MAX_QUOTA_BODY_BYTES {
            return Err("Gemini 额度响应过大".into());
        }
        bytes.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&bytes).map_err(|_| "Gemini 额度响应格式无效".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn metadata_uses_real_window_duration_and_explicit_units() {
        let raw = json!({"rate_limit":{
            "primary_window":{"limit_window_seconds":7200,"used_percent":1},
            "secondary_window":{"limit_window_seconds":604800,"remaining":250}
        }});
        assert_eq!(
            standard_window_metadata(OfficialQuotaProvider::OpenAi, &raw, false),
            ("2H额度".into(), Some("percent".into()))
        );
        assert_eq!(
            standard_window_metadata(OfficialQuotaProvider::OpenAi, &raw, true),
            ("周额度".into(), Some("count".into()))
        );
        assert_eq!(
            standard_window_metadata(OfficialQuotaProvider::OpenAi, &json!({}), false),
            ("主额度".into(), None)
        );
        assert_eq!(
            standard_window_metadata(
                OfficialQuotaProvider::Claude,
                &json!({"five_hour":{"utilization":1}}),
                false
            ),
            ("5H额度".into(), Some("percent".into()))
        );
        assert_eq!(remaining_percent(&json!({"used_percent":1})), Some(99.0));
        assert_eq!(remaining_percent(&json!({"utilization":0.25})), Some(99.75));
        assert_eq!(
            standard_remaining_percent(
                OfficialQuotaProvider::OpenAi,
                &json!({"five_hour":{"utilization":0.25}}),
                false
            ),
            Some(99.75)
        );
    }
    #[test]
    fn metadata_follows_nested_limits_and_selected_codex_feature() {
        let nested = json!({"rate_limits":{"rate_limit":{"primary_window":{"limit_window_seconds":7200,"used_percent":25}}}});
        assert_eq!(
            standard_window_metadata(OfficialQuotaProvider::OpenAi, &nested, false),
            ("2H额度".into(), Some("percent".into()))
        );
        let additional = json!({"additional_rate_limits":[
            {"metered_feature":"other","rate_limit":{"primary_window":{"limit_window_seconds":3600,"used_percent":95}}},
            {"metered_feature":"codex","rate_limit":{"primary_window":{"limit_window_seconds":7200,"used_percent":25}}}
        ]});
        assert_eq!(
            standard_window_metadata(OfficialQuotaProvider::OpenAi, &additional, false),
            ("2H额度".into(), Some("percent".into()))
        );
        assert_eq!(
            standard_remaining_percent(OfficialQuotaProvider::OpenAi, &additional, false),
            Some(75.0)
        );
        let preferred = json!({"rate_limit":{"primary_window":{"limit_window_seconds":18000,"used_percent":80}},"additional_rate_limits":[
            {"metered_feature":"codex","rate_limit":{"primary_window":{"limit_window_seconds":7200,"used_percent":25}}}
        ]});
        assert_eq!(
            standard_remaining_percent(OfficialQuotaProvider::OpenAi, &preferred, false),
            Some(20.0)
        );
        let spend = json!({"spend_control":{"individual_limit":{"limit":100,"used":5}}});
        assert_eq!(
            standard_window_metadata(OfficialQuotaProvider::OpenAi, &spend, false).0,
            "消费额度"
        );
    }

    #[test]
    fn reached_spend_control_does_not_override_exhaustion_with_individual_percent() {
        let raw = json!({"spend_control":{"reached":true,"individual_limit":{"used_percent":5}}});
        assert_eq!(
            standard_window_metadata(OfficialQuotaProvider::OpenAi, &raw, false).0,
            "消费额度"
        );
        assert_eq!(
            standard_remaining_percent(OfficialQuotaProvider::OpenAi, &raw, false),
            None
        );
    }

    #[test]
    fn pool_identity_is_not_a_vendor() {
        assert_eq!(
            OfficialQuotaProvider::parse("openai"),
            Some(OfficialQuotaProvider::OpenAi)
        );
        assert_eq!(
            OfficialQuotaProvider::parse("claude"),
            Some(OfficialQuotaProvider::Claude)
        );
        assert_eq!(
            OfficialQuotaProvider::parse("gemini"),
            Some(OfficialQuotaProvider::Gemini)
        );
        assert_eq!(
            OfficialQuotaProvider::parse("grok"),
            Some(OfficialQuotaProvider::Grok)
        );
        assert_eq!(OfficialQuotaProvider::parse("codex"), None);
        assert_eq!(OfficialQuotaProvider::parse("copilot"), None);
    }

    #[test]
    fn gemini_buckets_keep_model_units_unknowns_and_reset_times() {
        let windows = parse_gemini_windows(&json!({"buckets":[
            {"modelId":"gemini-pro", "remainingFraction":0.425, "remainingAmount":"850", "resetTime":"2026-12-01T00:00:00Z"},
            {"modelId":"gemini-flash", "remainingAmount":"0", "tokenType":"REQUESTS"},
            {"modelId":"unknown"},
            {"modelId":"reset-only", "resetTime":"2026-12-02T00:00:00Z"}
        ]}));
        assert_eq!(windows.len(), 3);
        assert_eq!(windows[0].remaining, Some(42.5));
        assert_eq!(windows[0].unit.as_deref(), Some("percent"));
        assert_eq!(windows[1].remaining, Some(0.0));
        assert_eq!(windows[1].unit.as_deref(), Some("count"));
        assert_eq!(windows[2].remaining, None);
        assert_eq!(windows[2].reset_at.as_deref(), Some("2026-12-02T00:00:00Z"));
    }

    #[test]
    fn invalid_fractions_are_not_clamped_into_fake_quotas() {
        let windows = parse_gemini_windows(&json!({"buckets":[
            {"modelId":"negative", "remainingFraction":-0.2},
            {"modelId":"overflow", "remainingFraction":1.5},
            {"modelId":"string", "remainingFraction":"0.2"},
            {"modelId":"zero", "remainingFraction":0.0},
            {"modelId":"full", "remainingFraction":1.0}
        ]}));
        assert_eq!(windows.len(), 2);
        assert_eq!(windows[0].remaining, Some(0.0));
        assert_eq!(windows[1].remaining, Some(100.0));
    }

    #[tokio::test]
    async fn gemini_fetch_uses_post_project_and_paid_tier_without_onboarding() {
        use axum::{extract::State, routing::post, Json, Router};
        use std::sync::{Arc, Mutex};
        let calls = Arc::new(Mutex::new(Vec::<String>::new()));
        let app = Router::new().route("/:action", post(|State(calls): State<Arc<Mutex<Vec<String>>>>, axum::extract::Path(action): axum::extract::Path<String>, headers: axum::http::HeaderMap, Json(body): Json<Value>| async move {
            assert_eq!(headers["authorization"], "Bearer fixture-token");
            match action.as_str() {
                "v1internal:loadCodeAssist" => {
                    assert_eq!(body["metadata"]["pluginType"], "GEMINI");
                    calls.lock().unwrap().push("load".into());
                    Json(json!({"currentTier":{"id":"free-tier"},"paidTier":{"id":"paid-tier","name":"Google AI Pro"},"cloudaicompanionProject":"project-fixture"}))
                }
                "v1internal:retrieveUserQuota" => {
                    assert_eq!(body["project"], "project-fixture");
                    calls.lock().unwrap().push("quota".into());
                    Json(json!({"buckets":[{"modelId":"gemini-pro","remainingFraction":0.3}]}))
                }
                _ => panic!("unexpected side-effecting Code Assist method"),
            }
        })).with_state(calls.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        let result = fetch_gemini_at(
            &reqwest::Client::new(),
            "fixture-token",
            &json!({}),
            &format!("http://{address}"),
        )
        .await
        .unwrap();
        server.abort();
        assert_eq!(result.subscription_type.as_deref(), Some("Google AI Pro"));
        assert_eq!(result.project_id.as_deref(), Some("project-fixture"));
        assert_eq!(result.windows[0].remaining, Some(30.0));
        assert_eq!(*calls.lock().unwrap(), vec!["load", "quota"]);
    }

    #[tokio::test]
    async fn missing_project_preserves_subscription_without_fabricating_quota() {
        use axum::{routing::post, Json, Router};
        let app = Router::new().route(
            "/v1internal:loadCodeAssist",
            post(|| async { Json(json!({"currentTier":{"id":"free-tier"}})) }),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        let result = fetch_gemini_at(
            &reqwest::Client::new(),
            "fixture-token",
            &json!({}),
            &format!("http://{address}"),
        )
        .await
        .unwrap();
        server.abort();
        assert_eq!(result.subscription_type.as_deref(), Some("free-tier"));
        assert!(result.windows.is_empty());
        assert!(result.message.is_some());
    }
}
