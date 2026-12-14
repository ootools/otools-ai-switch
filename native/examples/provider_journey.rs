//! Offline stdio fixture for tests/ProviderAccountJourney.test.tsx. The React
//! client uses the normal plugin envelope, including serialized native errors.
use otools_ai_switch_native::handle_json;
use serde_json::{json, Value};
use std::{
    fs,
    io::{self, BufRead},
    path::Path,
};

fn main() {
    let root = tempfile::tempdir().unwrap();
    std::env::set_var("OTOOLS_AI_SWITCH_DATA_DIR", root.path().join("app"));
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples");
    let relay = examples.join("providers/relay-demo");
    let original = fs::read(relay.join("plugin.json")).unwrap();
    let mut upgrade: Value = serde_json::from_slice(&original).unwrap();
    upgrade["version"] = json!("2.0.0");
    upgrade["contributes"]["providers"][0]["template_version"] = json!(2);
    upgrade["contributes"]["providers"][0]["features"][1]["enabled_by_default"] = json!(false);
    let mut other: Value = serde_json::from_slice(&original).unwrap();
    other["id"] = json!("relay-other");
    other["contributes"]["providers"][0]["label"] = json!("Other Relay");
    for (name, manifest) in [("upgrade", upgrade), ("other", other)] {
        let dir = root.path().join(name);
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join("plugin.json"), manifest.to_string()).unwrap();
    }
    let folders = json!({
        "relay": relay, "v1": examples.join("middleware/response-transform"),
        "xingchi": examples.join("providers/xingchi"),
        "upgrade": root.path().join("upgrade"), "other": root.path().join("other"),
    });
    println!("{folders}");
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let request: Value = serde_json::from_str(&line).unwrap();
        let method = request["method"].as_str().unwrap();
        // Never read client files, start the gateway, run a task, or send a probe.
        let reply = match method {
            "get_client_direct_modes" | "list_config_write_clients" => {
                json!({"ok":true, "data":[]})
            }
            "route_config_write_is_stale" => json!({"ok":true, "data":false}),
            "plugin_pack_install_folder"
                if !folders
                    .as_object()
                    .unwrap()
                    .values()
                    .any(|path| path == &request["payload"]["path"]) =>
            {
                panic!("fixture folder required")
            }
            "set_route_credential_recovery" if request["payload"]["rule"]["mode"] == "off" => {
                handle_json(line.as_bytes())
            }
            "__otools_initialize__"
            | "__otools_shutdown__"
            | "plugin_pack_install_folder"
            | "plugin_pack_set_enabled"
            | "plugin_pack_uninstall"
            | "plugin_pack_list"
            | "plugin_pack_list_presets"
            | "builtin_plugin_list"
            | "plugin_account_usage"
            | "account_provider_catalog"
            | "account_provider_consent"
            | "account_provider_match"
            | "account_provider_preview"
            | "account_provider_apply"
            | "create_api_route_credential"
            | "update_route_credential"
            | "list_route_credentials"
            | "list_route_credentials_page"
            | "get_route_pool"
            | "move_route_pool_group_members"
            | "get_route_proxy_status"
            | "get_settings"
            | "list_platform_capabilities"
            | "get_usage_overview" => handle_json(line.as_bytes()),
            _ => panic!("unexpected command: {method}"),
        };
        println!("{reply}");
    }
    assert_eq!(
        handle_json(br#"{"method":"__otools_shutdown__"}"#)["ok"],
        true
    );
}
