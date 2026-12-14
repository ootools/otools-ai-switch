use crate::app_state::AppState;
use crate::core_runtime_host::{event_bindings, prepare_ports, HostProfile};
use crate::services::core_runtime::{
    bind_core_events, common_producers, live_log_writer, prepare_core, CoreRuntime, CoreStartPlan,
    NamedTask,
};
use crate::services::{route_proxy_service::RouteProxyService, settings_service::SettingsService};
use crate::web::event_bridge::{EventEmitter, WebEventBroadcaster};
use serde_json::{json, Value};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use tokio::runtime::{Builder, Runtime};
use tokio::task::JoinHandle;

static PLUGIN: OnceLock<(Mutex<Slot>, Condvar)> = OnceLock::new();
static CANCELLED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub(crate) fn is_cancelled() -> bool {
    CANCELLED.load(std::sync::atomic::Ordering::Acquire)
}
enum Slot {
    Empty,
    Running(PluginRuntime),
    Closing,
    Retired,
}
struct PluginRuntime {
    runtime: Runtime,
    state: Arc<AppState>,
    core: CoreRuntimeOwner,
    commands: Vec<JoinHandle<()>>,
    active: Arc<(Mutex<usize>, Condvar)>,
}
struct ActiveCommand(Arc<(Mutex<usize>, Condvar)>);
impl Drop for ActiveCommand {
    fn drop(&mut self) {
        let (lock, wake) = &*self.0;
        let mut count = lock.lock().unwrap_or_else(|e| e.into_inner());
        *count -= 1;
        wake.notify_all();
    }
}

type CoreRuntimeOwner = Arc<tokio::sync::Mutex<CoreRuntime>>;

fn plugin_producers(state: &Arc<AppState>) -> Vec<NamedTask> {
    let mut producers = common_producers(state.pool.clone(), &state.route_proxy);
    let manager = crate::services::pii_model::pii_model_runtime().clone();
    producers.push(NamedTask {
        name: "pii-idle-watchdog",
        future: Box::pin(async move { manager.idle_watchdog().await }),
    });
    let video_state = (**state).clone();
    producers.push(NamedTask {
        name: "video-generation",
        future: Box::pin(async move {
            crate::videogen::VideoGenerationService::run_loop(video_state).await;
        }),
    });
    producers.push(NamedTask {
        name: "usage-history-compaction",
        future: Box::pin(crate::services::usage_history_compaction_service::compress_stored_previews_after_startup(state.pool.clone())),
    });
    producers
}

async fn shutdown_services(state: &AppState, owner: &CoreRuntimeOwner) {
    state.provider_tasks.shutdown();
    let mut core = owner.lock().await;
    let _ = RouteProxyService::force_stop(&state.route_proxy).await;
    crate::web::handlers::shutdown_oauth().await;
    crate::services::pii_model::pii_model_runtime().shutdown();
    if let Err(error) = core.shutdown().await {
        eprintln!("Core runtime shutdown: {}", error.message);
    }
    state.pool.close().await;
}

async fn finish_startup<T>(
    state: &AppState,
    core: &CoreRuntimeOwner,
    startup: impl std::future::Future<Output = Result<T, crate::error::AppError>>,
) -> Result<T, crate::error::AppError> {
    let result = startup.await;
    if result.is_err() {
        shutdown_services(state, core).await;
    }
    result
}

impl PluginRuntime {
    fn new() -> Result<Self, String> {
        CANCELLED.store(false, std::sync::atomic::Ordering::Release);
        let runtime = Builder::new_multi_thread()
            .worker_threads(4)
            .thread_name("otools-ai-switch")
            .enable_all()
            .build()
            .map_err(|e| e.to_string())?;
        let initialized = runtime.block_on(async {
            let paths = crate::paths::AppPaths::resolve()?;
            paths.ensure().await?;
            let pool = crate::database::open_migrated_pool(&paths.database_file, &paths.backups_dir).await?;
            let core = Arc::new(tokio::sync::Mutex::new(CoreRuntime::new()));
            let settings = match SettingsService::load(&paths).await {
                Ok(settings) => settings,
                Err(error) => {
                    let _ = core.lock().await.shutdown().await;
                    pool.close().await;
                    return Err(error);
                }
            };
            let route_proxy = crate::services::route_proxy_service::RouteProxyRuntimeState::default();
            prepare_core(&paths, Some(&settings), &route_proxy, prepare_ports(HostProfile::Plugin));
            let state = Arc::new(AppState {
                paths,
                pool,
                route_proxy,
                event_broadcaster: Arc::new(WebEventBroadcaster::new()),
                config_writes: Default::default(),
                deeplink_protocols: Default::default(),
                provider_tasks: Default::default(),
                close_to_tray: Default::default(),
            });
            let emitter = EventEmitter::Web(state.event_broadcaster.clone());
            bind_core_events(
                &state.paths,
                &state.route_proxy,
                emitter,
                event_bindings(HostProfile::Plugin),
            );

            finish_startup(&state, &core, async {
                let producers = plugin_producers(&state);
                let (writer, close_log_input) = live_log_writer(&state.route_proxy, state.paths.logs_dir.clone());
                core.lock().await.start(CoreStartPlan { producers, writer, close_log_input }, &tokio::runtime::Handle::current())
                    .map_err(|error| crate::error::AppError::Validation { code: "runtime.core_start", message: error.message, details: None, recoverable: false })?;
            if let Ok(contents) = tokio::fs::read_to_string(state.paths.data_dir.join("model-prices.json")).await {
                let _ = crate::services::model_pricing::load_overrides_from_str(&contents);
            }
            let config = crate::services::route_proxy_https_service::RouteProxyHttpsService::load_config(&state.paths).await?;
            if config.auto_start {
                if let Err(error) = crate::services::route_proxy_https_service::RouteProxyHttpsService::start_proxy(&state).await {
                    state.event_broadcaster.send("route-proxy-error", &json!({"message": error.to_string(), "details": error.details()}));
                }
            }
                Ok(())
            }).await?;
            Ok::<_, crate::error::AppError>((state, core))
        });
        let (state, core) = match initialized {
            Ok(initialized) => initialized,
            Err(error) => {
                crate::services::proxy_service::clear_proxy_env();
                return Err(match error.details() {
                    Some(detail) => format!("{error}: {detail}"),
                    None => error.to_string(),
                });
            }
        };
        Ok(Self {
            runtime,
            state,
            core,
            commands: Vec::new(),
            active: Arc::new((Mutex::new(0), Condvar::new())),
        })
    }

    fn shutdown(self, cancelled: &std::sync::atomic::AtomicBool) {
        cancelled.store(true, std::sync::atomic::Ordering::Release);
        let Self {
            runtime,
            state,
            core,
            commands,
            active,
        } = self;
        runtime.block_on(async {
            // Cancel commands first, including ones waiting on network or a
            // listener lock; join them before shutting down owned resources.
            for task in &commands {
                task.abort();
            }
            for task in commands {
                let _ = task.await;
            }
            shutdown_services(&state, &core).await;
        });
        drop(state);
        // Wait for runtime workers and blocking work before DLL unload.
        drop(runtime);
        let (lock, wake) = &*active;
        let mut count = lock.lock().unwrap_or_else(|e| e.into_inner());
        while *count != 0 {
            count = wake.wait(count).unwrap_or_else(|e| e.into_inner());
        }
        crate::services::proxy_service::clear_proxy_env();
    }
}

pub(crate) fn invoke(method: &str, payload: Value) -> Result<Value, String> {
    let slot = PLUGIN.get_or_init(|| (Mutex::new(Slot::Empty), Condvar::new()));
    invoke_with_slot(slot, method, payload)
}

fn invoke_with_slot(
    slot: &(Mutex<Slot>, Condvar),
    method: &str,
    payload: Value,
) -> Result<Value, String> {
    invoke_with_slot_and_cancel(slot, method, payload, &CANCELLED)
}

fn invoke_with_slot_and_cancel(
    slot: &(Mutex<Slot>, Condvar),
    method: &str,
    payload: Value,
    cancelled: &std::sync::atomic::AtomicBool,
) -> Result<Value, String> {
    let (lock, wake) = slot;
    // Startup migration may be lengthy. A page polling events must never wait
    // behind initialization, and shutdown must not pretend it has completed.
    if method == "poll_events" {
        return Ok(
            json!({"events": lock.try_lock().ok().and_then(|slot| match &*slot {
            Slot::Running(plugin) => Some(plugin.state.event_broadcaster.drain()), _ => None,
        }).unwrap_or_default()}),
        );
    }
    let mut guard = if method == "__otools_shutdown__" {
        lock.try_lock().map_err(|_| {
            "Plugin is initializing or changing lifecycle; retry shutdown".to_string()
        })?
    } else {
        lock.lock().unwrap_or_else(|e| e.into_inner())
    };
    if method == "__otools_shutdown__" {
        while matches!(*guard, Slot::Closing) {
            guard = wake.wait(guard).unwrap_or_else(|e| e.into_inner());
        }
        let previous = std::mem::replace(&mut *guard, Slot::Closing);
        drop(guard);
        if let Slot::Running(plugin) = previous {
            plugin.shutdown(cancelled);
        }
        *lock.lock().unwrap_or_else(|e| e.into_inner()) = Slot::Retired;
        wake.notify_all();
        return Ok(Value::Null);
    }
    if matches!(*guard, Slot::Closing) {
        return Err("Native plugin is shutting down".into());
    }
    if method == "__otools_initialize__" {
        if !matches!(*guard, Slot::Running(_)) {
            *guard = Slot::Running(PluginRuntime::new()?);
        }
        return Ok(Value::Null);
    }
    if matches!(*guard, Slot::Retired) && method != "poll_events" {
        return Err("Native plugin is shut down; explicit initialization is required".into());
    }
    if method == "poll_events" {
        let events = match &*guard {
            Slot::Running(plugin) => plugin.state.event_broadcaster.drain(),
            _ => Vec::new(),
        };
        return Ok(json!({"events": events}));
    }
    if matches!(*guard, Slot::Empty) {
        *guard = Slot::Running(PluginRuntime::new()?);
    }
    let Slot::Running(plugin) = &mut *guard else {
        unreachable!()
    };
    let state = plugin.state.clone();
    let method = method.to_string();
    let (sender, receiver) = std::sync::mpsc::sync_channel(1);
    plugin.commands.retain(|task| !task.is_finished());
    plugin.commands.push(plugin.runtime.spawn(async move {
        let result = if method == "plugin_http_port" {
            Ok(json!({"port": RouteProxyService::status(&state.route_proxy).await.port}))
        } else {
            crate::web::handlers::dispatch_command(state, &method, payload)
                .await
                .map_err(|error| {
                    serde_json::to_string(&error).unwrap_or_else(|_| "Native command failed".into())
                })
        };
        let _ = sender.send(result);
    }));
    *plugin.active.0.lock().unwrap_or_else(|e| e.into_inner()) += 1;
    let _active = ActiveCommand(plugin.active.clone());
    // A long model/network operation never blocks event polling or shutdown.
    drop(guard);
    receiver
        .recv()
        .unwrap_or_else(|_| Err("Native command cancelled or panicked".into()))
}

#[cfg(test)]
#[path = "runtime_tests.rs"]
mod runtime_tests;
