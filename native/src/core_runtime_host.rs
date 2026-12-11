use crate::models::settings::AppSettings;
use crate::paths::AppPaths;
use crate::services::core_runtime::{CorePreparePorts, EventBindings};
use crate::services::route_proxy_service::RouteProxyRuntimeState;
use crate::web::event_bridge::EventEmitter;
#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub enum HostProfile { Plugin }
fn apply_proxy(settings: &AppSettings) { crate::services::proxy_service::apply_startup(settings); }
fn apply_privacy(route: &RouteProxyRuntimeState, settings: &AppSettings) { let model=crate::services::pii_model::pii_model_runtime(); model.set_enabled(settings.pii_model_enabled,settings.pii_model_threshold_percent); route.set_privacy_masking(settings.privacy_masking_enabled,settings.privacy_mask_rules_json.clone()); }
fn configure_download(paths: &AppPaths, emitter: EventEmitter) { crate::services::pii_model::pii_download().configure(paths.clone(),emitter); }
pub fn prepare_ports(_profile: HostProfile) -> CorePreparePorts { CorePreparePorts { apply_proxy, apply_privacy } }
pub fn event_bindings(_profile: HostProfile) -> EventBindings { EventBindings { active_attempts:true, configure_download:Some(configure_download) } }
#[cfg(test)] mod tests { use super::*; #[test] fn plugin_binds_optional_features(){ let b=event_bindings(HostProfile::Plugin); assert!(b.active_attempts); assert!(b.configure_download.is_some()); } }
