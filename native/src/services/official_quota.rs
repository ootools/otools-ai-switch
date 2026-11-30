use chrono::Utc;
use serde_json::{json, Value};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OfficialQuotaSnapshot {
    pub subscription_type: Option<String>,
    pub primary_remain: Option<i64>,
    pub weekly_remain: Option<i64>,
    pub reset_primary: Option<String>,
    pub reset_weekly: Option<String>,
    // Legacy detail fields retained in config_json only.
    pub quota_remaining: Option<i64>,
    pub quota_limit: Option<i64>,
    pub quota_used: Option<i64>,
    pub credits_has_credits: Option<bool>,
    pub credits_unlimited: Option<bool>,
    pub credits_balance: Option<String>,
    pub rate_limit_reset_credits_available_count: Option<i64>,
}

/// Reset times and fetch times are independent upstream facts. Never cross-fill.
pub(crate) fn quota_timestamps(config: &Value) -> (Option<String>, Option<String>, Option<String>) {
    let read = |key: &str| {
        config
            .get(key)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|time| !time.is_empty())
            .map(str::to_owned)
    };
    (
        read("reset_primary"),
        read("reset_weekly"),
        read("quota_updated_at"),
    )
}

pub fn apply_official_quota_snapshot(
    config_json: &str,
    snapshot: &OfficialQuotaSnapshot,
) -> Result<String, String> {
    let mut config: Value = serde_json::from_str(config_json)
        .map_err(|err| format!("Route credential config JSON is invalid: {err}"))?;
    let Some(object) = config.as_object_mut() else {
        return Err("Route credential config JSON must be an object".to_string());
    };
    if let Some(subscription_type) = &snapshot.subscription_type {
        object.insert("subscription_type".to_string(), json!(subscription_type));
    }
    if let Some(primary_remain) = snapshot.primary_remain {
        object.insert("primary_remain".to_string(), json!(primary_remain));
        // Keep legacy key dual-written for older readers/filters.
        object.insert("quota_remaining".to_string(), json!(primary_remain));
    } else if let Some(quota_remaining) = snapshot.quota_remaining {
        object.insert("quota_remaining".to_string(), json!(quota_remaining));
        object.insert("primary_remain".to_string(), json!(quota_remaining));
    }
    if let Some(weekly_remain) = snapshot.weekly_remain {
        object.insert("weekly_remain".to_string(), json!(weekly_remain));
    }
    if let Some(reset_primary) = &snapshot.reset_primary {
        object.insert("reset_primary".to_string(), json!(reset_primary));
    }
    if let Some(reset_weekly) = &snapshot.reset_weekly {
        object.insert("reset_weekly".to_string(), json!(reset_weekly));
    }
    if let Some(quota_limit) = snapshot.quota_limit {
        object.insert("quota_limit".to_string(), json!(quota_limit));
    }
    if let Some(quota_used) = snapshot.quota_used {
        object.insert("quota_used".to_string(), json!(quota_used));
    }
    if let Some(has_credits) = snapshot.credits_has_credits {
        object.insert("credits_has_credits".to_string(), json!(has_credits));
    }
    if let Some(unlimited) = snapshot.credits_unlimited {
        object.insert("credits_unlimited".to_string(), json!(unlimited));
    }
    if let Some(balance) = &snapshot.credits_balance {
        object.insert("credits_balance".to_string(), json!(balance));
    }
    if let Some(available_count) = snapshot.rate_limit_reset_credits_available_count {
        object.insert(
            "rate_limit_reset_credits_available_count".to_string(),
            json!(available_count),
        );
    }
    // The proxy response path also updates this summary. Keep already-cached
    // canonical windows in sync, so a real zero cannot remain a stale positive.
    if let Some(windows) = object
        .get_mut("quota_windows")
        .and_then(Value::as_array_mut)
    {
        for window in windows {
            let (remaining, reset) = match window.get("id").and_then(Value::as_str) {
                Some("primary") => (
                    snapshot.primary_remain.or(snapshot.quota_remaining),
                    snapshot.reset_primary.as_ref(),
                ),
                Some("weekly") => (snapshot.weekly_remain, snapshot.reset_weekly.as_ref()),
                _ => continue,
            };
            let Some(window) = window.as_object_mut() else {
                continue;
            };
            if let Some(remaining) = remaining {
                window.insert("remaining".into(), json!(remaining));
            }
            if let Some(reset) = reset {
                window.insert("reset_at".into(), json!(reset));
            }
        }
    }
    let now = Utc::now().to_rfc3339();
    object.insert("quota_updated_at".to_string(), json!(now.clone()));
    Ok(config.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn timestamp_projection_does_not_invent_either_timestamp() {
        assert_eq!(
            quota_timestamps(&json!({"reset_primary":"reset"})),
            (Some("reset".into()), None, None)
        );
        assert_eq!(
            quota_timestamps(&json!({"quota_updated_at":"fetch"})),
            (None, None, Some("fetch".into()))
        );
        assert_eq!(
            quota_timestamps(&json!({"reset_primary":"same","quota_updated_at":"same"})),
            (Some("same".into()), None, Some("same".into()))
        );
    }

    #[test]
    fn response_updates_keep_cached_windows_and_zero_exhaustion_coherent() {
        let config = json!({"other":"keep","quota_provider":"openai","quota_windows":[
            {"id":"primary","label":"2H额度","remaining":250,"unit":"count","reset_at":"2026-12-01T00:00:00Z"},
            {"id":"weekly","label":"周额度","remaining":50,"unit":"percent"}
        ]});
        let snapshot = OfficialQuotaSnapshot {
            primary_remain: Some(0),
            ..Default::default()
        };
        let next: Value = serde_json::from_str(
            &apply_official_quota_snapshot(&config.to_string(), &snapshot).unwrap(),
        )
        .unwrap();
        assert_eq!(next["quota_windows"][0]["remaining"], 0);
        assert_eq!(next["quota_windows"][0]["label"], "2H额度");
        assert_eq!(next["quota_windows"][1]["remaining"], 50);
        assert_eq!(next["other"], "keep");
        assert!(next.get("reset_primary").is_none());
    }
    #[test]
    fn refresh_timestamp_is_not_a_reset_and_upstream_reset_is_preserved() {
        let snapshot = OfficialQuotaSnapshot {
            primary_remain: Some(10),
            reset_weekly: Some("2026-12-06T00:00:00Z".into()),
            ..Default::default()
        };
        let next: Value =
            serde_json::from_str(&apply_official_quota_snapshot("{}", &snapshot).unwrap()).unwrap();
        assert!(next.get("reset_primary").is_none());
        assert!(next.get("quota_updated_at").is_some());
        assert_eq!(next["reset_weekly"], "2026-12-06T00:00:00Z");
    }
}
