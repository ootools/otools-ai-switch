use super::*;

async fn fixture() -> (tempfile::TempDir, Arc<AppState>) {
    let temp = tempfile::tempdir().unwrap();
    let paths = crate::paths::AppPaths::from_data_dir(temp.path().join("data"));
    paths.ensure().await.unwrap();
    let pool = crate::database::open_migrated_pool(&paths.database_file, &paths.backups_dir)
        .await
        .unwrap();
    let state = Arc::new(AppState {
        paths,
        pool,
        route_proxy: Default::default(),
        event_broadcaster: Default::default(),
        config_writes: Default::default(),
        deeplink_protocols: Default::default(),
        provider_tasks: Default::default(),
        close_to_tray: Default::default(),
    });
    (temp, state)
}

#[tokio::test]
async fn plugin_task_plan_includes_its_independent_pii_watchdog_once() {
    let (_temp, state) = fixture().await;
    let tasks = plugin_producers(&state);
    assert_eq!(
        tasks.iter().map(|task| task.name).collect::<Vec<_>>(),
        [
            "recovery",
            "response-id-backfill",
            "pii-idle-watchdog",
            "video-generation",
            "usage-history-compaction",
        ]
    );
    state.pool.close().await;
}

#[tokio::test]
async fn failed_plugin_startup_joins_all_tasks_before_pool_close() {
    use std::future::pending;
    use std::sync::atomic::{AtomicBool, Ordering};
    struct DropCheck(sqlx::SqlitePool, Arc<AtomicBool>);
    impl Drop for DropCheck {
        fn drop(&mut self) {
            self.1.store(!self.0.is_closed(), Ordering::SeqCst);
        }
    }
    let (_temp, state) = fixture().await;
    let core = Arc::new(tokio::sync::Mutex::new(CoreRuntime::new()));
    let dropped_before_close = Arc::new(AtomicBool::new(false));
    let marker = DropCheck(state.pool.clone(), dropped_before_close.clone());
    let (closed, drained) = tokio::sync::oneshot::channel();
    core.lock()
        .await
        .start(
            CoreStartPlan {
                producers: vec![NamedTask {
                    name: "fixture",
                    future: Box::pin(async move {
                        let _marker = marker;
                        pending::<()>().await;
                    }),
                }],
                writer: Some(NamedTask {
                    name: "writer",
                    future: Box::pin(async move {
                        let _ = drained.await;
                    }),
                }),
                close_log_input: Some(Box::new(move || {
                    let _ = closed.send(());
                })),
            },
            &tokio::runtime::Handle::current(),
        )
        .unwrap();
    let result = finish_startup(&state, &core, async {
        Err::<(), _>(crate::error::AppError::Validation {
            code: "test.startup",
            message: "config failed before ready".into(),
            details: None,
            recoverable: false,
        })
    })
    .await;
    assert!(result.is_err());
    assert!(dropped_before_close.load(Ordering::SeqCst));
    assert!(state.pool.is_closed());
    assert_eq!(
        core.lock().await.phase(),
        crate::services::core_runtime::CorePhase::Closed
    );
}

#[tokio::test]
async fn cancelled_plugin_shutdown_keeps_the_owner_and_pool_alive_for_retry() {
    let (_temp, state) = fixture().await;
    let core = Arc::new(tokio::sync::Mutex::new(CoreRuntime::new()));
    let (close, closed) = tokio::sync::oneshot::channel();
    let (entered, waiting) = tokio::sync::oneshot::channel();
    let (finish, finished) = tokio::sync::oneshot::channel();
    core.lock()
        .await
        .start(
            CoreStartPlan {
                producers: vec![],
                writer: Some(NamedTask {
                    name: "writer",
                    future: Box::pin(async move {
                        let _ = closed.await;
                        let _ = entered.send(());
                        let _ = finished.await;
                    }),
                }),
                close_log_input: Some(Box::new(move || {
                    let _ = close.send(());
                })),
            },
            &tokio::runtime::Handle::current(),
        )
        .unwrap();
    let mut first = Box::pin(shutdown_services(&state, &core));
    tokio::select! {
        _ = &mut first => panic!("shutdown must wait for the owned writer"),
        _ = waiting => {},
    }
    drop(first);
    assert!(!state.pool.is_closed());
    assert_ne!(
        core.lock().await.phase(),
        crate::services::core_runtime::CorePhase::Closed
    );
    finish.send(()).unwrap();
    shutdown_services(&state, &core).await;
    assert!(state.pool.is_closed());
    assert_eq!(
        core.lock().await.phase(),
        crate::services::core_runtime::CorePhase::Closed
    );
}

#[tokio::test]
async fn shutdown_waits_for_blocking_work_aborts_commands_and_retires_its_local_slot() {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc::{self, TryRecvError};
    use std::time::Duration;
    use tokio::runtime::Builder;

    struct CommandDropCheck(sqlx::SqlitePool, mpsc::Sender<bool>);
    impl Drop for CommandDropCheck {
        fn drop(&mut self) {
            let _ = self.1.send(!self.0.is_closed());
        }
    }

    let (_temp, state) = fixture().await;
    let runtime = Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap();
    let (command_dropped_tx, command_dropped_rx) = mpsc::channel();
    let command_marker = CommandDropCheck(state.pool.clone(), command_dropped_tx);
    let (command_started_tx, command_started_rx) = mpsc::channel();
    let command = runtime.spawn(async move {
        let _marker = command_marker;
        let _ = command_started_tx.send(());
        std::future::pending::<()>().await;
    });
    command_started_rx
        .recv_timeout(Duration::from_secs(5))
        .expect("async command started");

    let (blocking_entered_tx, blocking_entered_rx) = mpsc::channel();
    let (release_blocking_tx, release_blocking_rx) = mpsc::channel();
    runtime.spawn_blocking(move || {
        let _ = blocking_entered_tx.send(());
        let _ = release_blocking_rx.recv();
    });
    blocking_entered_rx
        .recv_timeout(Duration::from_secs(5))
        .expect("blocking work reached its barrier");

    let plugin = PluginRuntime {
        runtime,
        state,
        core: Arc::new(tokio::sync::Mutex::new(CoreRuntime::new())),
        commands: vec![command],
        active: Arc::new((Mutex::new(0), Condvar::new())),
    };
    let slot = Arc::new((Mutex::new(Slot::Running(plugin)), Condvar::new()));
    let cancelled = Arc::new(AtomicBool::new(false));
    let shutdown_slot = slot.clone();
    let shutdown_cancelled = cancelled.clone();
    let (shutdown_done_tx, shutdown_done_rx) = mpsc::channel();
    let shutdown_thread = std::thread::spawn(move || {
        let result = invoke_with_slot_and_cancel(
            &shutdown_slot,
            "__otools_shutdown__",
            json!({}),
            &shutdown_cancelled,
        );
        let _ = shutdown_done_tx.send(result);
    });

    assert!(
        command_dropped_rx
            .recv_timeout(Duration::from_secs(5))
            .expect("shutdown aborted and joined the async command"),
        "async command must drop while the database pool is still open"
    );

    assert_eq!(
        invoke_with_slot_and_cancel(&slot, "poll_events", json!({}), &cancelled).unwrap(),
        json!({"events": []}),
        "event polling must remain available during shutdown"
    );
    assert!(
        invoke_with_slot_and_cancel(&slot, "get_settings", json!({}), &cancelled).is_err(),
        "new commands must not be accepted during shutdown"
    );
    assert!(
        matches!(shutdown_done_rx.try_recv(), Err(TryRecvError::Empty)),
        "shutdown must wait for the blocking task"
    );
    release_blocking_tx.send(()).expect("release blocking work");
    shutdown_done_rx
        .recv_timeout(Duration::from_secs(5))
        .expect("shutdown completed after the blocking task exited")
        .expect("shutdown request succeeds");
    shutdown_thread.join().unwrap();

    assert!(matches!(*slot.0.lock().unwrap(), Slot::Retired));
    assert!(cancelled.load(Ordering::Acquire));
    assert!(
        invoke_with_slot_and_cancel(&slot, "get_settings", json!({}), &cancelled).is_err(),
        "retired slot must reject new commands"
    );
    assert_eq!(
        invoke_with_slot_and_cancel(&slot, "poll_events", json!({}), &cancelled).unwrap(),
        json!({"events": []}),
        "polling after retirement remains non-blocking and harmless"
    );
}
