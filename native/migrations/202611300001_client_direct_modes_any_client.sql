-- The direct-mode table originally admitted only the first two native CLIs.
-- Client keys come from the adapter registry and must stay extensible.
CREATE TABLE client_direct_modes_new (
    client_key TEXT PRIMARY KEY,
    credential_id TEXT NOT NULL,
    platform TEXT NOT NULL,
    credential_kind TEXT NOT NULL,
    config_path TEXT NOT NULL,
    auth_location TEXT NOT NULL,
    config_fingerprint TEXT NOT NULL,
    config_backup_path TEXT,
    auth_backup_path TEXT,
    auth_slot TEXT,
    updated_at TEXT NOT NULL
);

INSERT INTO client_direct_modes_new (
    client_key, credential_id, platform, credential_kind, config_path,
    auth_location, config_fingerprint, config_backup_path, auth_backup_path,
    auth_slot, updated_at
)
SELECT
    client_key, credential_id, platform, credential_kind, config_path,
    auth_location, config_fingerprint, config_backup_path, auth_backup_path,
    NULL, updated_at
FROM client_direct_modes;

DROP TABLE client_direct_modes;
ALTER TABLE client_direct_modes_new RENAME TO client_direct_modes;
