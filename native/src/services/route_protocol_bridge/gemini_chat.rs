use serde_json::{json, Value};
use std::collections::{BTreeMap, VecDeque};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GeminiOperation {
    Generate,
    StreamGenerate,
    CountTokens,
}

pub fn gemini_model_endpoint(path: &str) -> Option<(String, GeminiOperation)> {
    let mut rest = path.trim().trim_start_matches('/');
    if let Some((version, tail)) = rest.split_once('/') {
        if matches!(version, "v1" | "v1beta" | "v1alpha") {
            rest = tail;
        }
    }
    let rest = rest.strip_prefix("models/")?;
    let (model, method) = rest.rsplit_once(':')?;
    // Resource paths are encoded transport values; routing and model mappings
    // operate on decoded names. Decode exactly once, then encode on egress.
    let model = decode_resource_model(model)?;
    if model.is_empty() || model.chars().any(char::is_control) {
        return None;
    }
    let operation = match method {
        "generateContent" => GeminiOperation::Generate,
        "streamGenerateContent" => GeminiOperation::StreamGenerate,
        "countTokens" => GeminiOperation::CountTokens,
        _ => return None,
    };
    Some((model, operation))
}

fn decode_resource_model(value: &str) -> Option<String> {
    let bytes = value.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let high = (*bytes.get(i + 1)? as char).to_digit(16)?;
            let low = (*bytes.get(i + 2)? as char).to_digit(16)?;
            decoded.push((high * 16 + low) as u8);
            i += 3;
        } else {
            decoded.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(decoded).ok()
}

pub(super) fn gemini_resource_path(model: &str, op: GeminiOperation) -> String {
    let model = model
        .trim()
        .trim_start_matches('/')
        .strip_prefix("models/")
        .unwrap_or(model.trim().trim_start_matches('/'));
    let safe = model
        .bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-._~/".contains(&b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect::<String>();
    let method = match op {
        GeminiOperation::Generate => "generateContent",
        GeminiOperation::StreamGenerate => "streamGenerateContent",
        GeminiOperation::CountTokens => "countTokens",
    };
    format!("/v1beta/models/{safe}:{method}")
}

pub(super) fn gemini_request_to_chat(
    body: &[u8],
    model: &str,
    streaming: bool,
) -> Result<Vec<u8>, String> {
    let value: Value =
        serde_json::from_slice(body).map_err(|e| format!("Gemini request JSON is invalid: {e}"))?;
    let object = value
        .as_object()
        .ok_or("Gemini request must be an object")?;
    let contents = object
        .get("contents")
        .and_then(Value::as_array)
        .ok_or("Gemini request contents must be an array")?;
    if contents.is_empty() {
        return Err("Gemini request contents cannot be empty".into());
    }
    let mut messages = Vec::new();
    if let Some(system) = object.get("systemInstruction") {
        let parts = system
            .get("parts")
            .and_then(Value::as_array)
            .ok_or("Gemini systemInstruction parts must be an array")?;
        let mut text = String::new();
        for part in parts {
            require_fields(part, &["text"], "systemInstruction part")?;
            text.push_str(
                part.get("text")
                    .and_then(Value::as_str)
                    .ok_or("Unsupported Gemini systemInstruction part")?,
            );
        }
        if !text.is_empty() {
            messages.push(json!({"role":"system","content":text}));
        }
    }
    // Preserve call order and consume matches, including explicit-id responses.
    let mut call_ids = VecDeque::<(String, String)>::new();
    let mut generated = 0usize;
    for content in contents {
        let parts = content
            .get("parts")
            .and_then(Value::as_array)
            .ok_or("Gemini content parts must be an array")?;
        let role = match content
            .get("role")
            .and_then(Value::as_str)
            .unwrap_or("user")
        {
            "model" => "assistant",
            "user" => "user",
            other => return Err(format!("Unsupported Gemini content role: {other}")),
        };
        let mut text = String::new();
        let mut calls = Vec::new();
        let mut results = Vec::new();
        let mut images = Vec::new();
        for part in parts {
            let fields = part.as_object().ok_or("Gemini part must be an object")?;
            if fields.len() != 1 {
                return Err("Unsupported Gemini part metadata across protocols".into());
            }
            if let Some(t) = part.get("text").and_then(Value::as_str) {
                text.push_str(t);
                continue;
            }
            if let Some(data) = part.get("inlineData") {
                require_fields(data, &["mimeType", "data"], "inlineData")?;
                let mime = data.get("mimeType").and_then(Value::as_str).unwrap_or("");
                if !mime.starts_with("image/") {
                    return Err(format!("Unsupported Gemini inline media type: {mime}"));
                }
                let encoded = data
                    .get("data")
                    .and_then(Value::as_str)
                    .ok_or("Gemini inlineData is missing data")?;
                images.push(json!({"type":"image_url","image_url":{"url":format!("data:{mime};base64,{encoded}")}}));
                continue;
            }
            if part.get("fileData").is_some() {
                return Err("Gemini fileData cannot be bridged to this protocol".into());
            }
            if let Some(call) = part.get("functionCall") {
                require_fields(call, &["id", "name", "args"], "functionCall")?;
                if call.get("args").is_some_and(|args| !args.is_object()) {
                    return Err("Gemini functionCall args must be an object".into());
                }
                let name = call
                    .get("name")
                    .and_then(Value::as_str)
                    .ok_or("Gemini functionCall is missing name")?;
                generated += 1;
                let id = call
                    .get("id")
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned)
                    .unwrap_or_else(|| format!("call_{name}_{generated}"));
                if call_ids.iter().any(|(pending_id, _)| pending_id == &id) {
                    return Err(format!("Duplicate pending Gemini functionCall id: {id}"));
                }
                call_ids.push_back((id.clone(), name.to_string()));
                calls.push(json!({"id":id,"type":"function","function":{"name":name,"arguments":call.get("args").cloned().unwrap_or_else(||json!({})).to_string()}}));
                continue;
            }
            if let Some(result) = part.get("functionResponse") {
                require_fields(result, &["id", "name", "response"], "functionResponse")?;
                let name = result
                    .get("name")
                    .and_then(Value::as_str)
                    .ok_or("Gemini functionResponse is missing name")?;
                let explicit_id = result
                    .get("id")
                    .and_then(Value::as_str)
                    .filter(|id| !id.is_empty());
                let position = call_ids
                    .iter()
                    .position(|(id, call_name)| {
                        call_name == name && explicit_id.is_none_or(|wanted| wanted == id)
                    })
                    .ok_or_else(|| {
                        format!("Gemini functionResponse has no matching call: {name}")
                    })?;
                let (id, _) = call_ids.remove(position).expect("matched pending call");
                let output = result.get("response").cloned().unwrap_or(Value::Null);
                results.push(json!({"role":"tool","tool_call_id":id,"name":name,"content":output.to_string()}));
                continue;
            }
            if part.get("executableCode").is_some() || part.get("codeExecutionResult").is_some() {
                return Err(
                    "Gemini code execution tools cannot be bridged to this protocol".into(),
                );
            }
            return Err("Unsupported Gemini part".into());
        }
        if role == "assistant" {
            let mut m = json!({"role":"assistant","content":if text.is_empty(){Value::Null}else{json!(text)}});
            if !calls.is_empty() {
                m["tool_calls"] = json!(calls)
            }
            messages.push(m);
        } else {
            let mut content_parts = Vec::new();
            if !text.is_empty() {
                content_parts.push(json!({"type":"text","text":text}));
            }
            content_parts.extend(images);
            if !content_parts.is_empty() {
                messages.push(json!({"role":"user","content":content_parts}));
            }
            messages.extend(results);
        }
    }
    let mut out = json!({"model":model,"messages":messages,"stream":streaming});
    if let Some(cfg) = object.get("generationConfig").and_then(Value::as_object) {
        for (from, to) in [
            ("temperature", "temperature"),
            ("topP", "top_p"),
            ("maxOutputTokens", "max_tokens"),
            ("stopSequences", "stop"),
        ] {
            if let Some(v) = cfg.get(from) {
                out[to] = v.clone();
            }
        }
        if cfg.get("responseMimeType").and_then(Value::as_str) == Some("application/json") {
            if let Some(schema) = cfg
                .get("responseJsonSchema")
                .or_else(|| cfg.get("responseSchema"))
            {
                out["response_format"] = json!({"type":"json_schema","json_schema":{"name":"response","schema":normalize_schema(schema)}});
            } else {
                out["response_format"] = json!({"type":"json_object"});
            }
        }
    }
    if let Some(tools) = object.get("tools").and_then(Value::as_array) {
        let mut converted = Vec::new();
        for tool in tools {
            if tool.get("codeExecution").is_some() {
                return Err("Gemini codeExecution is unsupported across protocols".into());
            }
            if let Some(decls) = tool.get("functionDeclarations").and_then(Value::as_array) {
                for d in decls {
                    converted.push(json!({"type":"function","function":{"name":d.get("name"),"description":d.get("description"),"parameters":normalize_schema(d.get("parameters").unwrap_or(&json!({"type":"object"})))}}));
                }
            } else if !tool.is_null() {
                return Err("Unsupported Gemini tool".into());
            }
        }
        if !converted.is_empty() {
            out["tools"] = json!(converted);
        }
        if let Some(config) = object
            .get("toolConfig")
            .and_then(|v| v.get("functionCallingConfig"))
        {
            let mode = config.get("mode").and_then(Value::as_str).unwrap_or("AUTO");
            out["tool_choice"] = match mode {
                "NONE" => json!("none"),
                "ANY" => {
                    if let Some(name) = config
                        .pointer("/allowedFunctionNames/0")
                        .and_then(Value::as_str)
                    {
                        json!({"type":"function","function":{"name":name}})
                    } else {
                        json!("required")
                    }
                }
                _ => json!("auto"),
            };
        }
    }
    serde_json::to_vec(&out).map_err(|e| e.to_string())
}
fn normalize_schema(value: &Value) -> Value {
    match value {
        Value::Object(m) => Value::Object(
            m.iter()
                .map(|(k, v)| {
                    let v = if k == "type" {
                        v.as_str()
                            .map(|s| json!(s.to_ascii_lowercase()))
                            .unwrap_or_else(|| normalize_schema(v))
                    } else {
                        normalize_schema(v)
                    };
                    (k.clone(), v)
                })
                .collect(),
        ),
        Value::Array(a) => Value::Array(a.iter().map(normalize_schema).collect()),
        _ => value.clone(),
    }
}

pub(super) fn chat_response_to_gemini(
    status: u16,
    content_type: Option<&str>,
    body: &[u8],
) -> Result<super::TransformedBridgeResponse, String> {
    if !(200..300).contains(&status) {
        return Ok(super::TransformedBridgeResponse {
            body: body.to_vec(),
            content_type: content_type.map(str::to_owned),
        });
    }
    if content_type.is_some_and(|s| s.contains("text/event-stream"))
        || body.windows(5).any(|w| w == b"data:")
    {
        return Ok(super::TransformedBridgeResponse {
            body: chat_sse_to_gemini(body)?,
            content_type: Some("text/event-stream".into()),
        });
    }
    let v: Value =
        serde_json::from_slice(body).map_err(|e| format!("Chat response JSON invalid: {e}"))?;
    let choice = v.pointer("/choices/0");
    let msg = choice.and_then(|c| c.get("message"));
    let mut parts = Vec::new();
    if let Some(text) = msg
        .and_then(|m| m.get("content"))
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
    {
        parts.push(json!({"text":text}));
    }
    if let Some(calls) = msg
        .and_then(|m| m.get("tool_calls"))
        .and_then(Value::as_array)
    {
        for c in calls {
            let raw = c
                .pointer("/function/arguments")
                .and_then(Value::as_str)
                .ok_or("Chat function arguments must be a JSON object string")?;
            let args = parse_chat_function_arguments(raw)?;
            parts.push(json!({"functionCall":{"id":c.get("id"),"name":c.pointer("/function/name"),"args":args}}));
        }
    }
    let usage = v.get("usage");
    let prompt = usage
        .and_then(|u| u.get("prompt_tokens"))
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let completion = usage
        .and_then(|u| u.get("completion_tokens"))
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let reasoning = usage
        .and_then(|u| u.pointer("/completion_tokens_details/reasoning_tokens"))
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let reason = match choice
        .and_then(|c| c.get("finish_reason"))
        .and_then(Value::as_str)
    {
        Some("length") => "MAX_TOKENS",
        Some("content_filter") => "SAFETY",
        Some("tool_calls") => "STOP",
        _ => "STOP",
    };
    let result = json!({"responseId":v.get("id"),"modelVersion":v.get("model"),"candidates":[{"content":{"role":"model","parts":parts},"finishReason":reason}],"usageMetadata":{"promptTokenCount":prompt,"candidatesTokenCount":completion.saturating_sub(reasoning),"thoughtsTokenCount":reasoning,"totalTokenCount":prompt+completion}});
    Ok(super::TransformedBridgeResponse {
        body: serde_json::to_vec(&result).map_err(|e| e.to_string())?,
        content_type: Some("application/json".into()),
    })
}
fn chat_sse_to_gemini(body: &[u8]) -> Result<Vec<u8>, String> {
    let records = super::sse::parse_sse_data_records(body)?;
    let mut out = String::new();
    let mut args: BTreeMap<usize, (String, String, String)> = BTreeMap::new();
    for r in records {
        let choice = r.pointer("/choices/0");
        let delta = choice.and_then(|c| c.get("delta"));
        let mut parts = Vec::new();
        if let Some(text) = delta
            .and_then(|d| d.get("content"))
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
        {
            parts.push(json!({"text":text}));
        }
        if let Some(calls) = delta
            .and_then(|d| d.get("tool_calls"))
            .and_then(Value::as_array)
        {
            for call in calls {
                let idx = call.get("index").and_then(Value::as_u64).unwrap_or(0) as usize;
                let entry = args
                    .entry(idx)
                    .or_insert_with(|| (String::new(), String::new(), String::new()));
                if let Some(id) = call.get("id").and_then(Value::as_str) {
                    entry.0 = id.into()
                }
                if let Some(n) = call.pointer("/function/name").and_then(Value::as_str) {
                    entry.1.push_str(n)
                }
                if let Some(a) = call.pointer("/function/arguments").and_then(Value::as_str) {
                    entry.2.push_str(a)
                }
            }
        }
        if choice
            .and_then(|c| c.get("finish_reason"))
            .is_some_and(|r| !r.is_null())
        {
            for (_, (id, name, raw)) in std::mem::take(&mut args) {
                let value = parse_chat_function_arguments(&raw)?;
                parts.push(json!({"functionCall":{"id":id,"name":name,"args":value}}));
            }
        }
        let usage=r.get("usage").map(|u|{let p=u.get("prompt_tokens").and_then(Value::as_u64).unwrap_or(0);let c=u.get("completion_tokens").and_then(Value::as_u64).unwrap_or(0);json!({"promptTokenCount":p,"candidatesTokenCount":c,"totalTokenCount":u.get("total_tokens").and_then(Value::as_u64).unwrap_or(p+c)})});
        if !parts.is_empty() || usage.is_some() {
            let mut item = json!({"candidates":[{"content":{"role":"model","parts":parts}}]});
            if let Some(u) = usage {
                item["usageMetadata"] = u
            }
            if let Some(r) = choice
                .and_then(|c| c.get("finish_reason"))
                .and_then(Value::as_str)
            {
                item["candidates"][0]["finishReason"] = json!(match r {
                    "length" => "MAX_TOKENS",
                    "content_filter" => "SAFETY",
                    _ => "STOP",
                });
            }
            out.push_str(&format!("data: {}\n\n", item));
        }
    }
    if !args.is_empty() {
        return Err("Chat SSE ended before function arguments were completed".into());
    }
    Ok(out.into_bytes())
}

fn require_fields(value: &Value, allowed: &[&str], context: &str) -> Result<(), String> {
    let fields = value
        .as_object()
        .ok_or_else(|| format!("Gemini {context} must be an object"))?;
    if let Some(unsupported) = fields.keys().find(|key| !allowed.contains(&key.as_str())) {
        return Err(format!(
            "Unsupported Gemini {context} field across protocols: {unsupported}"
        ));
    }
    Ok(())
}

fn parse_chat_function_arguments(raw: &str) -> Result<Value, String> {
    let value: Value = serde_json::from_str(raw)
        .map_err(|error| format!("Chat function arguments JSON is invalid: {error}"))?;
    if !value.is_object() {
        return Err("Chat function arguments must be a JSON object".into());
    }
    Ok(value)
}
