// Sanitized regressions for the observed relay error; no live credentials/data.
use super::*;

const READ_FAILED: &str = "data: {\"type\":\"response.failed\",\"sequence_number\":3,\"response\":{\"id\":\"r1\",\"status\":\"failed\",\"error\":{\"code\":\"upstream_stream_read_error\",\"message\":\"Upstream response stream was interrupted\"}}}\n\n";
const CREATED_ONLY: &str = "data: {\"type\":\"response.created\",\"response\":{\"id\":\"r1\"}}\n\n";

fn config(overrides: Value) -> Value {
    let mut config = json!({"stream_continue_enabled":true,"stream_salvage_enabled":true,
        "stream_continue_max":1,"retry_count":1,"retry_interval_ms":0,
        "max_retry_elapsed_seconds":0,"failover_enabled":false});
    config
        .as_object_mut()
        .unwrap()
        .extend(overrides.as_object().unwrap().clone());
    json!({"interface_format":"openai-responses","pipeline":{"version":2,
        "request":{"mode":"process","chain":[]},"response":{"mode":"process","chain":[]},
        "recovery":{"mode":"process","chain":[{"id":"builtin.recovery.stream","enabled":true,"config":config}]}}})
}

async fn begin(upstream: &str, config: Value) -> (Response, RouteProxyRuntimeState) {
    let pool = create_memory_pool().await.unwrap();
    run_migrations(&pool).await.unwrap();
    let id =
        create_proxy_api_credential_with_config(&pool, "stream-recovery", upstream, config).await;
    RoutePoolRepository::replace_members(&pool, "codex", &[id])
        .await
        .unwrap();
    let key = RouteProxyKeyRepository::ensure_platform_key(&pool, "codex", "sk-recovery-test")
        .await
        .unwrap();
    let runtime = RouteProxyRuntimeState::default();
    let mut headers = HeaderMap::new();
    headers.insert("content-type", HeaderValue::from_static("application/json"));
    headers.insert(
        "authorization",
        HeaderValue::from_str(&format!("Bearer {key}")).unwrap(),
    );
    let response = proxy_handler(
        AxumState(build_proxy_state(pool, &runtime)),
        Method::POST,
        headers,
        "/v1/responses".parse().unwrap(),
        Body::from(
            json!({"model":"gpt-6-astra","stream":true,
        "input":[{"role":"user","content":[{"type":"input_text","text":"private-test-prompt"}]}]})
            .to_string(),
        ),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    (response, runtime)
}

async fn run(scripts: Vec<Vec<&'static str>>, overrides: Value) -> (String, Vec<String>, usize) {
    let (upstream, calls) = start_delayed_scripted_sse_upstream(
        scripts
            .into_iter()
            .map(|chunks| chunks.into_iter().map(|chunk| (chunk, 5)).collect())
            .collect(),
    )
    .await;
    let (response, runtime) = begin(&upstream, config(overrides)).await;
    let bytes = tokio::time::timeout(
        Duration::from_secs(5),
        axum::body::to_bytes(response.into_body(), 1024 * 1024),
    )
    .await
    .expect("bounded recovery")
    .unwrap();
    let entries = runtime.live_log().subscribe("codex");
    assert_eq!(entries.len(), 1);
    let notes = entries[0].notes.clone();
    runtime.live_log().unsubscribe();
    assert!(
        notes.iter().all(|n| !n.contains("private-test-prompt")
            && !n.contains("sk-")
            && !n.contains("http://")
            && !n.contains("前半句")
            && !n.contains("后半句")),
        "metadata-only notes: {notes:?}"
    );
    (
        String::from_utf8(bytes.to_vec()).unwrap(),
        notes,
        calls.load(Ordering::SeqCst),
    )
}

fn has_note(notes: &[String], code: &str) {
    assert!(
        notes.iter().any(|n| n.contains(&format!("[{code}]"))),
        "missing {code}: {notes:?}"
    );
}

#[test]
fn stream_recovery_matches_only_known_transient_errors_and_preserves_hard_verdicts() {
    use crate::services::failure_rules::decide;
    for error in [
        json!({"code":"upstream_stream_read_error","message":"Upstream response stream was interrupted"}),
        json!({"message":"stream disconnected before completion: stream closed before response.completed"}),
        json!({"message":"stream closed before response.completed"}),
    ] {
        let body = json!({"type":"response.failed","response":{"error":error}}).to_string();
        let decision = decide(&json!({}), Some(200), Some(body.as_bytes()), false);
        assert_eq!(decision.action, "retry", "{error}: {}", decision.rule_name);
        assert_eq!(decision.class, RouteFailureClass::Transport);
    }
    for error in [
        json!({"code":"insufficient_quota","message":"Upstream response stream was interrupted; quota exhausted"}),
        json!({"code":"context_length_exceeded","message":"stream disconnected before completion: maximum context length exceeded"}),
        json!({"code":"content_policy_violation","message":"stream disconnected before completion: rejected by the content filter"}),
        json!({"code":"insufficient_permissions","message":"stream disconnected before completion: insufficient permissions"}),
        json!({"code":"unrelated_error","message":"stream setting is invalid"}),
    ] {
        let body = json!({"type":"response.failed","response":{"error":error}}).to_string();
        assert_eq!(
            decide(&json!({}), Some(200), Some(body.as_bytes()), false).action,
            "return",
            "{error}"
        );
    }
    assert_eq!(
        decide(
            &json!({"rules":[]}),
            Some(200),
            Some(READ_FAILED.as_bytes()),
            false
        )
        .action,
        "return"
    );
}

#[tokio::test]
async fn stream_recovery_recovers_the_observed_read_error() {
    let (body, notes, calls) = run(
        vec![vec![SALVAGE_OPENING, READ_FAILED], vec![SALVAGE_RESUME]],
        json!({}),
    )
    .await;
    assert_eq!(calls, 2, "{body}");
    assert!(
        body.contains("前半句，") && body.contains("后半句。"),
        "{body}"
    );
    assert!(
        !body.contains("response.failed") && !body.contains("upstream_stream_read_error"),
        "{body}"
    );
    let events = responses_events(&body);
    assert_eq!(
        events
            .iter()
            .filter(|e| e["type"] == "response.created")
            .count(),
        1
    );
    assert!(events
        .iter()
        .any(|e| e["type"] == "response.completed" && e["response"]["id"] == "r1"));
    for code in ["request_started", "connected", "completed"] {
        has_note(&notes, code);
    }
}

#[tokio::test]
async fn stream_recovery_retains_error_when_salvage_is_disabled() {
    let (body, notes, calls) = run(
        vec![vec![SALVAGE_OPENING, READ_FAILED]],
        json!({"stream_salvage_enabled":false}),
    )
    .await;
    assert_eq!(calls, 1);
    assert!(body.contains("upstream_stream_read_error"));
    has_note(&notes, "salvage_disabled");
}

#[tokio::test]
async fn stream_recovery_retains_error_when_custom_rules_decline() {
    let (body, notes, calls) = run(
        vec![vec![SALVAGE_OPENING, READ_FAILED]],
        json!({"rules":[]}),
    )
    .await;
    assert_eq!(calls, 1);
    assert!(body.contains("upstream_stream_read_error"));
    has_note(&notes, "rule_declined");
}

#[tokio::test]
async fn stream_recovery_explains_prelude_only_disconnect() {
    let (body, notes, calls) = run(vec![vec![CREATED_ONLY]], json!({})).await;
    assert_eq!(calls, 1);
    assert!(!body.contains("response.completed"));
    has_note(&notes, "no_partial_output");
}

#[tokio::test]
async fn stream_recovery_explains_disabled_transport_recovery() {
    let (_, notes, calls) = run(
        vec![vec![SALVAGE_OPENING]],
        json!({"stream_continue_enabled":false}),
    )
    .await;
    assert_eq!(calls, 1);
    has_note(&notes, "continuation_disabled");
}

#[tokio::test]
async fn stream_recovery_explains_exhausted_budget() {
    let (body, notes, calls) = run(
        vec![vec![SALVAGE_OPENING]],
        json!({"stream_continue_max":0}),
    )
    .await;
    assert_eq!(calls, 1);
    assert!(!body.contains("response.completed"));
    has_note(&notes, "round_limit");
}

#[tokio::test]
async fn stream_recovery_retains_failed_salvage_instead_of_inventing_completion() {
    let (body, notes, calls) =
        run(vec![vec![SALVAGE_OPENING, READ_FAILED], vec![]], json!({})).await;
    assert_eq!(calls, 2);
    assert!(body.contains("upstream_stream_read_error"));
    assert!(!body.contains("response.completed"));
    has_note(&notes, "request_started");
    has_note(&notes, "empty_stream");
    assert!(
        notes.iter().any(|n| n.contains("[empty_stream] 第 1 轮")),
        "{notes:?}"
    );
}

#[tokio::test]
async fn stream_recovery_does_not_resume_hard_failures() {
    let (body, notes, calls) =
        run(vec![vec![SALVAGE_OPENING, SALVAGE_QUOTA_FAILED]], json!({})).await;
    assert_eq!(calls, 1);
    assert!(body.contains("insufficient_quota"));
    assert!(!body.contains("response.completed"));
    has_note(&notes, "terminal_failure");
}

#[tokio::test]
async fn stream_recovery_does_not_treat_error_message_as_terminal_event() {
    const MESSAGE_FAILED: &str = "data: {\"type\":\"response.failed\",\"response\":{\"id\":\"r1\",\"error\":{\"message\":\"stream disconnected before completion: stream closed before response.completed\"}}}\n\n";
    let (body, notes, calls) = run(
        vec![vec![SALVAGE_OPENING, MESSAGE_FAILED], vec![SALVAGE_RESUME]],
        json!({}),
    )
    .await;
    assert_eq!(
        calls, 2,
        "a marker mentioned inside an error is not a completion: {body}"
    );
    assert!(body.contains("后半句。"));
    assert!(!body.contains("response.failed"));
    has_note(&notes, "completed");
}

#[tokio::test]
async fn stream_recovery_explains_budget_after_another_interruption() {
    let (body, notes, calls) = run(
        vec![vec![SALVAGE_OPENING], vec![SALVAGE_OPENING]],
        json!({}),
    )
    .await;
    assert_eq!(calls, 2);
    assert!(!body.contains("response.completed"));
    for code in ["request_started", "connected", "round_limit"] {
        has_note(&notes, code);
    }
}

async fn pending_stream() -> (String, tokio::task::JoinHandle<()>) {
    let app = Router::new().fallback(|| async {
        let stream = futures_util::StreamExt::chain(
            futures_util::stream::once(async { Ok::<_, std::io::Error>(SALVAGE_OPENING) }),
            futures_util::stream::pending(),
        );
        Response::builder()
            .header("content-type", "text/event-stream")
            .body(Body::from_stream(stream))
            .unwrap()
    });
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/v1", listener.local_addr().unwrap());
    let task = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (url, task)
}

async fn cancellation_notes(stop: bool) -> Vec<String> {
    let (upstream, server) = pending_stream().await;
    let (response, runtime) = begin(&upstream, config(json!({}))).await;
    let mut body = Box::pin(response.into_body().into_data_stream());
    let first = futures_util::StreamExt::next(&mut body)
        .await
        .unwrap()
        .unwrap();
    assert!(!first.is_empty());
    if stop {
        RouteProxyService::stop(&runtime).await.unwrap();
        let end = tokio::time::timeout(
            Duration::from_secs(1),
            futures_util::StreamExt::next(&mut body),
        )
        .await
        .unwrap();
        assert!(end.is_none() || end.unwrap().is_err());
    }
    drop(body);
    let notes = tokio::time::timeout(Duration::from_secs(2), async {
        loop {
            let entries = runtime.live_log().subscribe("codex");
            runtime.live_log().unsubscribe();
            if let Some(entry) = entries.last() {
                break entry.notes.clone();
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .unwrap();
    server.abort();
    notes
}

#[tokio::test]
async fn stream_recovery_distinguishes_client_abandonment() {
    let notes = cancellation_notes(false).await;
    has_note(&notes, "downstream_disconnected");
    assert!(!notes.iter().any(|n| n.contains("[request_started]")));
}

#[tokio::test]
async fn stream_recovery_distinguishes_gateway_cancellation() {
    has_note(&cancellation_notes(true).await, "gateway_stopped");
}

#[test]
fn stream_recovery_diagnostics_remain_bounded_and_keep_last_outcome() {
    let mut notes = Vec::new();
    for round in 0..100 {
        record_stream_recovery_note(&mut notes, round, "connected", "已取得续接响应", Some(200));
    }
    record_stream_recovery_note(&mut notes, 100, "round_limit", "续接轮数已达上限", None);
    record_stream_recovery_note(&mut notes, 100, "round_limit", "续接轮数已达上限", None);
    assert_eq!(notes.len(), 32);
    assert!(notes[0].contains("第 0 轮"));
    has_note(&notes, "round_limit");
    assert!(notes.last().unwrap().contains("第 100 轮"));
    assert!(notes.iter().all(|n| n.len() < 300));
}

#[tokio::test]
async fn stream_recovery_reports_http_error_without_losing_original_failure() {
    let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let handler_calls = calls.clone();
    let app = Router::new().fallback(move || {
        let index = handler_calls.fetch_add(1, Ordering::SeqCst);
        async move {
            if index == 0 {
                let stream = futures_util::stream::unfold(0, |index| async move {
                    let frame = match index {
                        0 => SALVAGE_OPENING,
                        1 => READ_FAILED,
                        _ => return None,
                    };
                    tokio::time::sleep(Duration::from_millis(5)).await;
                    Some((Ok::<_, std::io::Error>(frame), index + 1))
                });
                Response::builder()
                    .header("content-type", "text/event-stream")
                    .body(Body::from_stream(stream))
                    .unwrap()
            } else {
                Response::builder()
                    .status(503)
                    .body(Body::from("private-upstream-error"))
                    .unwrap()
            }
        }
    });
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/v1", listener.local_addr().unwrap());
    let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let (response, runtime) = begin(&url, config(json!({}))).await;
    let body = axum::body::to_bytes(response.into_body(), 1024 * 1024)
        .await
        .unwrap();
    let body = String::from_utf8_lossy(&body);
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    assert!(body.contains("upstream_stream_read_error"));
    assert!(!body.contains("response.completed"));
    let entries = runtime.live_log().subscribe("codex");
    let notes = &entries[0].notes;
    has_note(notes, "request_started");
    has_note(notes, "http_error");
    assert!(notes.iter().any(|n| n.contains("HTTP 503")));
    assert!(!notes.iter().any(|n| n.contains("private-upstream-error")));
    runtime.live_log().unsubscribe();
    server.abort();
}

#[tokio::test]
async fn stream_recovery_reports_connection_failure() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/v1", listener.local_addr().unwrap());
    let server = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        drop(listener);
        let mut input = Vec::new();
        let mut buf = [0; 4096];
        loop {
            let n = socket.read(&mut buf).await.unwrap();
            assert_ne!(n, 0);
            input.extend_from_slice(&buf[..n]);
            if let Some(end) = input.windows(4).position(|w| w == b"\r\n\r\n") {
                let header = String::from_utf8_lossy(&input[..end]).to_ascii_lowercase();
                let length = header
                    .lines()
                    .find_map(|l| l.strip_prefix("content-length:"))
                    .unwrap()
                    .trim()
                    .parse::<usize>()
                    .unwrap();
                if input.len() >= end + 4 + length {
                    break;
                }
            }
        }
        let body = format!("{SALVAGE_OPENING}{READ_FAILED}");
        socket.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",body.len()).as_bytes()).await.unwrap();
        socket.write_all(SALVAGE_OPENING.as_bytes()).await.unwrap();
        tokio::time::sleep(Duration::from_millis(10)).await;
        socket.write_all(READ_FAILED.as_bytes()).await.unwrap();
        socket.shutdown().await.unwrap();
    });
    let (response, runtime) = begin(&url, config(json!({}))).await;
    let body = tokio::time::timeout(
        Duration::from_secs(3),
        axum::body::to_bytes(response.into_body(), 1024 * 1024),
    )
    .await
    .unwrap()
    .unwrap();
    assert!(String::from_utf8_lossy(&body).contains("upstream_stream_read_error"));
    let entries = runtime.live_log().subscribe("codex");
    has_note(&entries[0].notes, "request_failed");
    assert!(
        entries[0]
            .notes
            .iter()
            .any(|n| n.contains("[request_failed] 第 1 轮")),
        "{:?}",
        entries[0].notes
    );
    runtime.live_log().unsubscribe();
    server.await.unwrap();
}
