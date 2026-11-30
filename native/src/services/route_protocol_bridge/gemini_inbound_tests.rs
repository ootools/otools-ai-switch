use super::{prepare_request, transform_response, PreparedBridgeRequest};
use crate::models::platform::{ApiDialect, PlatformId};
use serde_json::{json, Value};

fn prepare(dialect: ApiDialect, path: &str, body: Value) -> Result<PreparedBridgeRequest, String> {
    prepare_request(
        PlatformId::Codex,
        dialect,
        path,
        &serde_json::to_vec(&body).unwrap(),
    )
}
fn response(
    dialect: ApiDialect,
    path: &str,
    content_type: &str,
    body: &[u8],
) -> super::TransformedBridgeResponse {
    let request = prepare(
        dialect,
        path,
        json!({"contents":[{"role":"user","parts":[{"text":"hello"}]}]}),
    )
    .unwrap();
    transform_response(
        request.kind.expect("Gemini inbound bridge"),
        200,
        Some(content_type),
        body,
    )
    .unwrap()
}

#[test]
fn gemini_inbound_converts_system_text_image_and_generation_config() {
    let request = prepare(ApiDialect::OpenAi, "/v1beta/models/pool-alias:generateContent", json!({
        "systemInstruction":{"parts":[{"text":"be helpful"}]},
        "contents":[{"role":"user","parts":[{"text":"describe"},{"inlineData":{"mimeType":"image/png","data":"aGVsbG8="}}]}],
        "generationConfig":{"temperature":0.2,"maxOutputTokens":123,"topP":0.8,"stopSequences":["stop"],"responseMimeType":"application/json","responseJsonSchema":{"type":"object"}}
    })).unwrap();
    assert_eq!(request.upstream_path, "/chat/completions");
    let body: Value = serde_json::from_slice(&request.body).unwrap();
    assert_eq!(body["model"], "pool-alias");
    assert_eq!(
        body["messages"][0],
        json!({"role":"system","content":"be helpful"})
    );
    assert_eq!(
        body["messages"][1]["content"][1]["image_url"]["url"],
        "data:image/png;base64,aGVsbG8="
    );
    assert_eq!(body["max_tokens"], 123);
    assert_eq!(
        body["response_format"]["json_schema"]["schema"],
        json!({"type":"object"})
    );
}

#[test]
fn gemini_inbound_pairs_function_calls_and_results_and_converts_tools() {
    let request = prepare(ApiDialect::OpenAi,"/v1/models/alias:generateContent",json!({
        "contents":[
            {"role":"model","parts":[{"functionCall":{"id":"call_1","name":"read_file","args":{"path":"a.rs"}}}]},
            {"role":"user","parts":[{"functionResponse":{"id":"call_1","name":"read_file","response":{"output":"ok"}}}]}
        ],
        "tools":[{"functionDeclarations":[{"name":"read_file","description":"read","parameters":{"type":"OBJECT","properties":{"path":{"type":"STRING"}}}}]}],
        "toolConfig":{"functionCallingConfig":{"mode":"ANY","allowedFunctionNames":["read_file"]}}
    })).unwrap();
    let body: Value = serde_json::from_slice(&request.body).unwrap();
    assert_eq!(body["messages"][0]["tool_calls"][0]["id"], "call_1");
    assert_eq!(body["messages"][1]["tool_call_id"], "call_1");
    assert_eq!(body["messages"][1]["content"], "{\"output\":\"ok\"}");
    assert_eq!(
        body["tools"][0]["function"]["parameters"]["properties"]["path"]["type"],
        "string"
    );
    assert_eq!(body["tool_choice"]["function"]["name"], "read_file");
}

#[test]
fn gemini_inbound_streaming_comes_from_resource_method_not_json_flag() {
    let request = prepare(
        ApiDialect::OpenAi,
        "/v1alpha/models/alias:streamGenerateContent",
        json!({"stream":false,"contents":[{"parts":[{"text":"hi"}]}]}),
    )
    .unwrap();
    assert!(request.streaming);
    let body: Value = serde_json::from_slice(&request.body).unwrap();
    assert_eq!(body["stream"], true);
}

#[test]
fn gemini_inbound_composes_responses_and_anthropic_requests() {
    for (dialect, path, field) in [
        (ApiDialect::OpenAiResponses, "/responses", "input"),
        (ApiDialect::Anthropic, "/v1/messages", "messages"),
    ] {
        let request = prepare(
            dialect,
            "/v1beta/models/alias:generateContent",
            json!({"contents":[{"parts":[{"text":"hi"}]}]}),
        )
        .unwrap();
        assert_eq!(request.upstream_path, path);
        let body: Value = serde_json::from_slice(&request.body).unwrap();
        assert!(body[field].is_array(), "{body}");
        assert_eq!(body["model"], "alias");
    }
}

#[test]
fn gemini_inbound_native_stream_preserves_unknown_fields_and_signatures() {
    let body = json!({"contents":[{"role":"model","parts":[{"text":"private","thought":true,"thoughtSignature":"opaque"}]}],"cachedContent":"cache/123","safetySettings":[{"category":"x","threshold":"y"}]});
    let request = prepare(
        ApiDialect::Gemini,
        "/v1beta/models/alias:streamGenerateContent",
        body.clone(),
    )
    .unwrap();
    assert!(request.streaming);
    assert_eq!(
        serde_json::from_slice::<Value>(&request.body).unwrap(),
        body
    );
    assert_eq!(request.upstream_query.as_deref(), Some("alt=sse"));
}

#[test]
fn gemini_inbound_rejects_unsupported_parts_tools_and_invalid_contents() {
    for body in [
        json!({"contents":[]}),
        json!({"contents":[{"parts":[{"inlineData":{"mimeType":"audio/wav","data":"abc"}}]}]}),
        json!({"contents":[{"parts":[{"text":"hi"}]}],"tools":[{"codeExecution":{}}]}),
    ] {
        assert!(prepare(
            ApiDialect::OpenAi,
            "/v1beta/models/alias:generateContent",
            body
        )
        .is_err());
    }
}

#[test]
fn gemini_inbound_chat_json_response_has_candidates_usage_and_tools() {
    let converted=response(ApiDialect::OpenAi,"/v1beta/models/alias:generateContent","application/json",&serde_json::to_vec(&json!({
        "id":"resp1","model":"upstream","choices":[{"index":0,"message":{"role":"assistant","content":"answer","tool_calls":[{"id":"call_1","type":"function","function":{"name":"read","arguments":"{\"path\":\"a\"}"}}]},"finish_reason":"tool_calls"}],
        "usage":{"prompt_tokens":10,"completion_tokens":7,"total_tokens":17,"completion_tokens_details":{"reasoning_tokens":2}}
    })).unwrap());
    let body: Value = serde_json::from_slice(&converted.body).unwrap();
    assert_eq!(body["candidates"][0]["content"]["role"], "model");
    assert_eq!(
        body["candidates"][0]["content"]["parts"][1]["functionCall"]["args"],
        json!({"path":"a"})
    );
    assert_eq!(body["candidates"][0]["finishReason"], "STOP");
    assert_eq!(body["usageMetadata"]["promptTokenCount"], 10);
    assert_eq!(body["usageMetadata"]["thoughtsTokenCount"], 2);
    assert_eq!(body["modelVersion"], "upstream");
}

#[test]
fn gemini_inbound_sse_assembles_fragmented_tool_arguments_without_openai_done() {
    let records = [
        json!({"id":"r","model":"m","choices":[{"index":0,"delta":{"content":"let me check"},"finish_reason":null}]}),
        json!({"choices":[{"index":0,"delta":{"tool_calls":[{"index":0,"id":"c","function":{"name":"read","arguments":"{\"path\":"}}]}}]}),
        json!({"choices":[{"index":0,"delta":{"tool_calls":[{"index":0,"function":{"arguments":"\"a\"}"}}]},"finish_reason":"tool_calls"}]}),
        json!({"choices":[],"usage":{"prompt_tokens":3,"completion_tokens":5,"total_tokens":8}}),
    ];
    let mut wire = records
        .iter()
        .map(|v| format!("data: {v}\n\n"))
        .collect::<String>();
    wire.push_str("data: [DONE]\n\n");
    let converted = response(
        ApiDialect::OpenAi,
        "/v1beta/models/alias:streamGenerateContent",
        "text/event-stream",
        wire.as_bytes(),
    );
    assert_eq!(converted.content_type.as_deref(), Some("text/event-stream"));
    let text = String::from_utf8(converted.body.clone()).unwrap();
    assert!(!text.contains("[DONE]"));
    let chunks = super::sse::parse_sse_data_records(&converted.body).unwrap();
    assert!(chunks
        .iter()
        .any(|v| v["candidates"][0]["content"]["parts"][0]["text"] == "let me check"));
    assert!(chunks.iter().any(|v| v["candidates"][0]["content"]["parts"]
        .as_array()
        .is_some_and(|parts| parts
            .iter()
            .any(|p| p["functionCall"]["args"] == json!({"path":"a"})))));
    assert!(chunks
        .iter()
        .any(|v| v["usageMetadata"]["totalTokenCount"] == 8));
}

#[test]
fn gemini_inbound_converts_responses_and_anthropic_json_results() {
    for (dialect, upstream) in [
        (
            ApiDialect::OpenAiResponses,
            json!({"id":"resp1","object":"response","model":"m","status":"completed","output":[{"type":"message","role":"assistant","content":[{"type":"output_text","text":"ok"}]}],"usage":{"input_tokens":2,"output_tokens":1,"total_tokens":3}}),
        ),
        (
            ApiDialect::Anthropic,
            json!({"id":"msg1","model":"m","type":"message","role":"assistant","content":[{"type":"text","text":"ok"}],"stop_reason":"end_turn","usage":{"input_tokens":2,"output_tokens":1}}),
        ),
    ] {
        let converted = response(
            dialect,
            "/v1beta/models/alias:generateContent",
            "application/json",
            &serde_json::to_vec(&upstream).unwrap(),
        );
        let body: Value = serde_json::from_slice(&converted.body).unwrap();
        assert_eq!(body["candidates"][0]["content"]["parts"][0]["text"], "ok");
        assert_eq!(body["usageMetadata"]["totalTokenCount"], 3);
    }
}

#[test]
fn gemini_inbound_canonicalizes_encoded_model_names_without_double_encoding() {
    for (inbound, expected) in [
        ("acct%2Fmodel-a", "acct/model-a"),
        ("literal%25name", "literal%25name"),
        ("acct/model-a", "acct/model-a"),
        ("literal%252Fname", "literal%252Fname"),
    ] {
        let request = prepare(
            ApiDialect::Gemini,
            &format!("/v1beta/models/{inbound}:generateContent"),
            json!({"contents":[{"parts":[{"text":"hi"}]}]}),
        )
        .unwrap();
        assert_eq!(
            request.upstream_path,
            format!("/v1beta/models/{expected}:generateContent")
        );
    }
}

#[test]
fn gemini_inbound_refuses_unrepresentable_parts_and_preserves_them_natively() {
    let bodies = [
        json!({"systemInstruction":{"parts":[{"inlineData":{"mimeType":"image/png","data":"abc"}}]}, "contents":[{"parts":[{"text":"hi"}]}]}),
        json!({"systemInstruction":{"parts":[{"text":"private","thoughtSignature":"opaque"}]}, "contents":[{"parts":[{"text":"hi"}]}]}),
        json!({"contents":[{"role":"model","parts":[{"text":"private","thought":true,"thoughtSignature":"opaque"}]}]}),
        json!({"contents":[{"role":"model","parts":[{"functionCall":{"name":"read","args":{}},"thoughtSignature":"opaque"}]}]}),
        json!({"contents":[{"parts":[{"text":"hi","unknownMetadata":{"x":1}}]}]}),
    ];
    for body in bodies {
        for dialect in [
            ApiDialect::OpenAi,
            ApiDialect::OpenAiResponses,
            ApiDialect::Anthropic,
        ] {
            assert!(
                prepare(
                    dialect,
                    "/v1beta/models/alias:generateContent",
                    body.clone()
                )
                .is_err(),
                "{body}"
            );
        }
        let native = prepare(
            ApiDialect::Gemini,
            "/v1beta/models/alias:generateContent",
            body.clone(),
        )
        .unwrap();
        assert_eq!(serde_json::from_slice::<Value>(&native.body).unwrap(), body);
    }
}

#[test]
fn gemini_inbound_consumes_same_name_calls_in_original_order() {
    for (responses, expected) in [
        (
            json!([{"functionResponse":{"name":"read","response":{"n":1}}},{"functionResponse":{"name":"read","response":{"n":2}}}]),
            ["z", "a"],
        ),
        (
            json!([{"functionResponse":{"id":"a","name":"read","response":{"n":2}}},{"functionResponse":{"name":"read","response":{"n":1}}}]),
            ["a", "z"],
        ),
    ] {
        let converted = prepare(ApiDialect::OpenAi, "/v1beta/models/alias:generateContent", json!({"contents":[
            {"role":"model","parts":[{"functionCall":{"id":"z","name":"read","args":{"n":1}}},{"functionCall":{"id":"a","name":"read","args":{"n":2}}}]},
            {"role":"user","parts":responses}
        ]})).unwrap();
        let body: Value = serde_json::from_slice(&converted.body).unwrap();
        assert_eq!(body["messages"][1]["tool_call_id"], expected[0]);
        assert_eq!(body["messages"][2]["tool_call_id"], expected[1]);
    }
}

#[test]
fn gemini_inbound_refuses_unmatched_or_reused_function_responses() {
    for responses in [
        json!([{"functionResponse":{"id":"missing","name":"read","response":{}}}]),
        json!([{"functionResponse":{"id":"z","name":"other","response":{}}}]),
        json!([{"functionResponse":{"id":"z","name":"read","response":{}}},{"functionResponse":{"id":"z","name":"read","response":{}}}]),
        json!([{"functionResponse":{"name":"read","response":{}}},{"functionResponse":{"name":"read","response":{}}}]),
    ] {
        assert!(prepare(
            ApiDialect::OpenAi,
            "/v1beta/models/alias:generateContent",
            json!({"contents":[
                {"role":"model","parts":[{"functionCall":{"id":"z","name":"read","args":{}}}]},
                {"role":"user","parts":responses}
            ]})
        )
        .is_err());
    }
}

#[test]
fn gemini_inbound_refuses_invalid_chat_tool_arguments_in_json() {
    let prepared = prepare(
        ApiDialect::OpenAi,
        "/v1beta/models/alias:generateContent",
        json!({"contents":[{"parts":[{"text":"hi"}]}]}),
    )
    .unwrap();
    for args in [json!("{broken"), json!("[]"), Value::Null] {
        let wire = json!({"choices":[{"message":{"tool_calls":[{"id":"c","function":{"name":"read","arguments":args}}]},"finish_reason":"tool_calls"}]}).to_string();
        assert!(
            transform_response(
                prepared.kind.unwrap(),
                200,
                Some("application/json"),
                wire.as_bytes()
            )
            .is_err(),
            "{args}"
        );
    }
}

#[test]
fn gemini_inbound_refuses_invalid_chat_tool_arguments_in_sse() {
    let prepared = prepare(
        ApiDialect::OpenAi,
        "/v1beta/models/alias:streamGenerateContent",
        json!({"contents":[{"parts":[{"text":"hi"}]}]}),
    )
    .unwrap();
    for args in ["{broken", "[]", ""] {
        for finish in [json!("tool_calls"), Value::Null] {
            let chunk = json!({"choices":[{"delta":{"tool_calls":[{"index":0,"id":"c","function":{"name":"read","arguments":args}}]},"finish_reason":finish}]}).to_string();
            let wire = format!("data: {chunk}\n\ndata: [DONE]\n\n");
            assert!(
                transform_response(
                    prepared.kind.unwrap(),
                    200,
                    Some("text/event-stream"),
                    wire.as_bytes()
                )
                .is_err(),
                "{args}"
            );
        }
    }
}
