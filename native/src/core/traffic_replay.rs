//! Validation and pagination policy for traffic replay history.

use crate::database::repositories::route_pool_repository::RoutePoolRepository;
use crate::error::AppError;
use crate::models::route_pool::{TrafficReplayCursor, TrafficReplayPage};
use chrono::{DateTime, Utc};
use sqlx::SqlitePool;

const DEFAULT_LIMIT: i64 = 100;
const MAX_LIMIT: i64 = 500;

pub async fn get_traffic_replay_events_core(
    pool: &SqlitePool,
    since: String,
    until: String,
    cursor: Option<TrafficReplayCursor>,
    limit: Option<i64>,
) -> Result<TrafficReplayPage, AppError> {
    let since = normalize_timestamp(&since, "since")?;
    let until = normalize_timestamp(&until, "until")?;
    if since >= until {
        return Err(AppError::Validation {
            code: "validation.invalid_timestamp",
            message: "`until` must be later than `since`".to_string(),
            details: None,
            recoverable: true,
        });
    }
    let limit = limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT);
    RoutePoolRepository::list_traffic_replay_events(pool, &since, &until, cursor.as_ref(), limit)
        .await
}

fn normalize_timestamp(value: &str, field: &str) -> Result<String, AppError> {
    DateTime::parse_from_rfc3339(value.trim())
        .map(|parsed| parsed.with_timezone(&Utc).to_rfc3339())
        .map_err(|error| AppError::Validation {
            code: "validation.invalid_timestamp",
            message: format!("{field} must be RFC 3339: {error}"),
            details: Some(value.to_string()),
            recoverable: true,
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::repositories::route_credential_repository::RouteCredentialRepository;
    use crate::database::{create_memory_pool, run_migrations};
    use serde_json::json;

    #[tokio::test]
    async fn validates_and_normalizes_the_replay_window_and_clamps_limit() {
        let pool = create_memory_pool().await.unwrap();
        run_migrations(&pool).await.unwrap();
        let account = RouteCredentialRepository::create(
            &pool,
            "codex",
            "api",
            "Replay",
            None,
            "ok",
            None,
            r#"{"api_key":"sk-test"}"#,
            r#"{"base_url":"https://example.com","interface_format":"openai","model_mappings":[]}"#,
            "{}",
        )
        .await
        .unwrap();
        sqlx::query("INSERT INTO usage_events (id, route_credential_id, source_label, metric_type, amount, unit, metadata_json, created_at) VALUES ('core-row', ?, 'route_proxy', 'request', 1, 'count', ?, '2026-08-20T00:00:00Z')")
            .bind(&account.id)
            .bind(json!({"platform":"codex"}).to_string())
            .execute(&pool)
            .await
            .unwrap();

        let page = get_traffic_replay_events_core(
            &pool,
            "2026-08-20T08:00:00+08:00".to_string(),
            "2026-08-20T09:00:00+08:00".to_string(),
            None,
            Some(9_999),
        )
        .await
        .unwrap();
        assert_eq!(page.events.len(), 1);

        for (since, until) in [
            ("bad", "2026-08-20T01:00:00Z"),
            ("2026-08-20T01:00:00Z", "2026-08-20T01:00:00Z"),
            ("2026-08-20T02:00:00Z", "2026-08-20T01:00:00Z"),
        ] {
            let error = get_traffic_replay_events_core(
                &pool,
                since.to_string(),
                until.to_string(),
                None,
                Some(1),
            )
            .await
            .unwrap_err();
            assert!(matches!(
                error,
                AppError::Validation {
                    code: "validation.invalid_timestamp",
                    ..
                }
            ));
        }
    }
}
