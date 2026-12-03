use super::*;
use crate::services::route_protocol_bridge::gemini_chat::{gemini_model_endpoint, GeminiOperation};
use serde_json::Value;

#[test]
fn gemini_resource_methods_are_detected_and_query_flags_are_filtered() {
    assert_eq!(
        gemini_model_endpoint("/v1beta/models/acct/model-a:generateContent"),
        Some(("acct/model-a".into(), GeminiOperation::Generate))
    );
    assert_eq!(
        gemini_model_endpoint("v1alpha/models/foo:streamGenerateContent"),
        Some(("foo".into(), GeminiOperation::StreamGenerate))
    );
    assert_eq!(
        gemini_model_endpoint("/v1/models/foo:countTokens"),
        Some(("foo".into(), GeminiOperation::CountTokens))
    );
    assert!(gemini_model_endpoint("/v1beta/models/foo:delete").is_none());
    assert!(gemini_model_endpoint("/v1beta/models/foo%ZZ:generateContent").is_none());
    assert_eq!(
        strip_gemini_alt_query("alt=sse&foo=bar&ALT=json"),
        "foo=bar"
    );
}

#[test]
fn gemini_metadata_paths_and_payloads_use_gemini_shapes() {
    assert!(is_gemini_models_list_path("/v1beta/models"));
    assert!(!is_gemini_models_list_path("/v1/models"));
    let response = json_gemini_models_list_response("gemini", &[], PoolModelMode::Aggregate, None);
    assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn gemini_count_tokens_is_local_post_only_and_marked_as_estimate() {
    let response = json_gemini_count_tokens_response(
        br#"{"contents":[{"role":"user","parts":[{"text":"hello world"}]}]}"#,
    );
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response
            .headers()
            .get("x-ai-switch-token-estimate")
            .unwrap(),
        "true"
    );
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let payload: Value = serde_json::from_slice(&bytes).unwrap();
    assert!(payload["totalTokens"].as_i64().unwrap() > 0);
}

async fn gemini_test_state() -> ProxyAppState {
    let pool = crate::database::create_memory_pool().await.unwrap();
    crate::database::run_migrations(&pool).await.unwrap();
    RouteProxyKeyRepository::ensure_platform_key(&pool, "codex", "gemini-local-key")
        .await
        .unwrap();
    build_proxy_state(pool, &RouteProxyRuntimeState::default())
}

fn gemini_test_headers() -> HeaderMap {
    let mut headers = HeaderMap::new();
    headers.insert(
        "x-goog-api-key",
        HeaderValue::from_static("gemini-local-key"),
    );
    headers
}

#[tokio::test]
async fn gemini_gateway_rejects_non_post_generation_before_parsing_or_routing() {
    let state = gemini_test_state().await;
    for operation in ["generateContent", "streamGenerateContent", "countTokens"] {
        for method in [Method::GET, Method::PUT] {
            let response = proxy_handler(
                AxumState(state.clone()),
                method.clone(),
                gemini_test_headers(),
                format!("/v1beta/models/alias:{operation}").parse().unwrap(),
                Body::empty(),
            )
            .await;
            assert_eq!(
                response.status(),
                StatusCode::METHOD_NOT_ALLOWED,
                "{method} {operation}"
            );
            assert_eq!(response.headers()["allow"], "POST");
        }
    }
}

#[tokio::test]
async fn gemini_gateway_metadata_keeps_authentication_and_estimation_marker() {
    let state = gemini_test_state().await;
    for (path, method) in [
        ("/v1beta/models", Method::GET),
        ("/v1alpha/models", Method::GET),
        ("/v1beta/models/alias:countTokens", Method::POST),
    ] {
        for authenticated in [false, true] {
            let response = proxy_handler(
                AxumState(state.clone()),
                method.clone(),
                if authenticated {
                    gemini_test_headers()
                } else {
                    HeaderMap::new()
                },
                path.parse().unwrap(),
                Body::from(r#"{"contents":[{"parts":[{"text":"hello world"}]}]}"#),
            )
            .await;
            assert_eq!(
                response.status(),
                if authenticated {
                    StatusCode::OK
                } else {
                    StatusCode::UNAUTHORIZED
                },
                "{path}"
            );
            if authenticated {
                let estimated = response
                    .headers()
                    .get("x-ai-switch-token-estimate")
                    .cloned();
                let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
                    .await
                    .unwrap();
                let payload: Value = serde_json::from_slice(&bytes).unwrap();
                if method == Method::POST {
                    assert_eq!(estimated.unwrap(), "true");
                    assert!(payload["totalTokens"].as_u64().unwrap() > 0);
                } else {
                    assert!(payload["models"].is_array());
                    assert!(payload.get("data").is_none());
                }
            }
        }
    }
}

fn gemini_test_credential(dialect: &str) -> SelectedCredential {
    SelectedCredential {
        id: "gemini-review".into(),
        platform: "codex".into(),
        kind: "api".into(),
        provider: "custom".to_string(),
        display_name: "Gemini review".into(),
        status: "ok".into(),
        route_priority: 0,
        max_concurrency: 1,
        secret_payload_json: r#"{"api_key":"upstream-secret"}"#.into(),
        config_json: json!({"base_url":"https://example.test", "interface_format":dialect})
            .to_string(),
    }
}

#[test]
fn gemini_gateway_alt_filter_preserves_other_protocol_and_native_queries() {
    let cases = [
        (
            "openai",
            "/v1/chat/completions",
            r#"{"model":"alias","messages":[{"role":"user","content":"hi"}]}"#,
            "alt=custom&foo=bar",
            "alt=custom&foo=bar",
        ),
        (
            "openai",
            "/v1beta/models/alias:generateContent",
            r#"{"contents":[{"parts":[{"text":"hi"}]}]}"#,
            "alt=json&foo=bar",
            "foo=bar",
        ),
        (
            "gemini",
            "/v1beta/models/alias:generateContent",
            r#"{"contents":[{"parts":[{"text":"hi"}]}]}"#,
            "alt=json&foo=bar",
            "alt=json&foo=bar",
        ),
        (
            "gemini",
            "/v1beta/models/alias:streamGenerateContent",
            r#"{"contents":[{"parts":[{"text":"hi"}]}]}"#,
            "alt=sse&foo=bar",
            "foo=bar&alt=sse",
        ),
    ];
    for (dialect, path, body, query, expected) in cases {
        let (url, _, _) = build_upstream_request(
            &gemini_test_credential(dialect),
            "codex",
            path,
            Some(query),
            HeaderMap::new(),
            body.as_bytes(),
        )
        .unwrap();
        let actual = url.split_once('?').unwrap().1;
        let actual = actual
            .strip_suffix("&key=upstream-secret")
            .unwrap_or(actual);
        assert_eq!(actual, expected, "{dialect} {path}");
    }
}

#[test]
fn gemini_upstream_fills_gemini_identity_but_keeps_client_headers() {
    let body = br#"{"contents":[{"parts":[{"text":"hi"}]}]}"#;
    let (_, headers, _) = build_upstream_request(
        &gemini_test_credential("gemini"),
        "codex",
        "/v1beta/models/alias:generateContent",
        None,
        HeaderMap::new(),
        body,
    )
    .unwrap();

    assert!(
        headers["user-agent"]
            .to_str()
            .unwrap()
            .starts_with("GeminiCLI-tui/")
    );
    assert_eq!(
        headers["x-goog-api-client"],
        "google-genai-sdk/1.30.0 gl-node/v22.22.2"
    );
    assert!(headers.get("x-gemini-api-privileged-user-id").is_some());
    assert!(headers.get("x-goog-api-key").is_none());

    // A client agent that declares its own identity wins over the defaults;
    // only an explicit request-header plugin/config may change those values.
    let mut inbound = HeaderMap::new();
    inbound.insert("user-agent", HeaderValue::from_static("MyAgent/1.0"));
    inbound.insert(
        "x-goog-api-client",
        HeaderValue::from_static("custom-client/2.0"),
    );
    let (_, headers, _) = build_upstream_request(
        &gemini_test_credential("gemini"),
        "codex",
        "/v1beta/models/alias:generateContent",
        None,
        inbound,
        body,
    )
    .unwrap();
    assert_eq!(headers["user-agent"], "MyAgent/1.0");
    assert_eq!(headers["x-goog-api-client"], "custom-client/2.0");
}

#[test]
fn gemini_gateway_decodes_resource_models_exactly_once() {
    for (encoded, decoded) in [
        ("acct%2Fmodel-a", "acct/model-a"),
        ("literal%25name", "literal%name"),
        ("acct/model-a", "acct/model-a"),
        ("literal%252Fname", "literal%2Fname"),
    ] {
        let path = format!("/v1beta/models/{encoded}:generateContent");
        assert_eq!(
            gemini_model_endpoint(&path),
            Some((decoded.to_string(), GeminiOperation::Generate))
        );
    }
    for encoded in ["bad%", "bad%2", "bad%ZZ", "%FF", "bad%00name", "bad%0Aname"] {
        assert!(
            gemini_model_endpoint(&format!("/v1beta/models/{encoded}:generateContent")).is_none(),
            "{encoded}"
        );
    }
}

#[tokio::test]
async fn gemini_gateway_path_model_wins_before_alias_mapping_and_auth_is_not_forwarded() {
    for dialect in ["openai", "gemini"] {
        let (sender, mut received) = tokio::sync::mpsc::unbounded_channel();
        let native = dialect == "gemini";
        let app = Router::new().fallback(move |method: Method, uri: axum::http::Uri, headers: HeaderMap, body: axum::body::Bytes| {
            let sender = sender.clone();
            async move {
                sender.send((method, uri, headers, body)).unwrap();
                let payload = if native {
                    json!({"candidates":[{"content":{"role":"model","parts":[{"text":"ok"}]},"finishReason":"STOP"}]})
                } else {
                    json!({"choices":[{"message":{"role":"assistant","content":"ok"},"finish_reason":"stop"}]})
                };
                ([("content-type", "application/json")], payload.to_string())
            }
        });
        let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
        let base_url = format!("http://{}", listener.local_addr().unwrap());
        let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        let state = gemini_test_state().await;
        let config = json!({"base_url":base_url,"interface_format":dialect,
            "model_mappings":[{"from":"acct/model-a","to":"upstream%literal/model"}]});
        let credential = RouteCredentialRepository::create(
            &state.pool,
            "codex",
            "api",
            "model authority",
            None,
            "ok",
            None,
            r#"{"api_key":"upstream-secret"}"#,
            &config.to_string(),
            "{}",
        )
        .await
        .unwrap();
        RoutePoolRepository::replace_members(&state.pool, "codex", &[credential.id])
            .await
            .unwrap();
        RoutePoolRepository::save_model_mode(&state.pool, "codex", PoolModelMode::Aggregate)
            .await
            .unwrap();
        let models = proxy_handler(
            AxumState(state.clone()),
            Method::GET,
            gemini_test_headers(),
            "/v1beta/models".parse().unwrap(),
            Body::empty(),
        )
        .await;
        assert_eq!(models.status(), StatusCode::OK);
        let bytes = axum::body::to_bytes(models.into_body(), usize::MAX)
            .await
            .unwrap();
        let catalog: Value = serde_json::from_slice(&bytes).unwrap();
        let model = catalog["models"]
            .as_array()
            .unwrap()
            .iter()
            .find(|model| model["name"] == "models/acct/model-a")
            .expect("advertised client alias");
        assert_eq!(model["displayName"], "acct/model-a");
        assert_eq!(
            model["supportedGenerationMethods"],
            json!(["generateContent", "streamGenerateContent", "countTokens"])
        );
        assert!(catalog.get("data").is_none());
        let response = proxy_handler(
            AxumState(state),
            Method::POST,
            gemini_test_headers(),
            "/v1beta/models/acct%2Fmodel-a:generateContent?key=gemini-local-key&alt=json&foo=bar"
                .parse()
                .unwrap(),
            Body::from(r#"{"model":"wrong-body-model","contents":[{"parts":[{"text":"hi"}]}]}"#),
        )
        .await;
        assert_eq!(response.status(), StatusCode::OK, "{dialect}");
        let (method, uri, headers, body) =
            tokio::time::timeout(Duration::from_secs(2), received.recv())
                .await
                .unwrap()
                .unwrap();
        assert_eq!(method, Method::POST);
        let payload: Value = serde_json::from_slice(&body).unwrap();
        if native {
            assert_eq!(
                uri.path(),
                "/v1beta/models/upstream%25literal/model:generateContent"
            );
            assert_eq!(uri.query(), Some("alt=json&foo=bar&key=upstream-secret"));
            assert!(payload.get("model").is_none());
        } else {
            assert!(uri.path().ends_with("/chat/completions"));
            assert_eq!(uri.query(), Some("foo=bar"));
            assert_eq!(payload["model"], "upstream%literal/model");
            assert_eq!(headers["authorization"], "Bearer upstream-secret");
        }
        assert!(headers.get("x-goog-api-key").is_none());
        assert!(!uri.to_string().contains("gemini-local-key"));
        server.abort();
    }
}
