# Plugin installation hints and advisory hashes

## Intent and scope
Correct the settings installation hint and stop SHA-256 checks from blocking plugin installs.
Local folders contain `plugin.json` and, when declared, `middleware.js`. URL installation currently accepts only a declarative JSON manifest; do not imply archive or remote-script support.

## Design
SHA-256 is optional throughout the form, client and command handler. An absent/blank value skips checking. A malformed value or digest mismatch returns a non-fatal installation warning, displayed in the settings panel. Compare downloaded bytes in memory rather than sharing a temporary checksum file.
Preserve HTTP/HTTPS restrictions, download bounds, manifest/script validation, atomic installation and all unrelated integrity checks (including PII model downloads).
Warnings are shown for the completed installation, not persisted as permanent plugin metadata. Both English and Chinese hints describe the actual support boundary and reduced integrity protection.

## Non-goals
No new plugin package formats, dependency changes, account changes, releases, unsolicited commits or modifications to unrelated pending work.

## Verification
Frontend regression tests cover accurate hints, omitted/provided hash and warning visibility. Native regressions install a real local HTTP fixture with blank, malformed, mismatched and matching digests; invalid manifests remain rejected. Command tests cover omitted/null/blank hashes. Run relevant suites, TypeScript checking and production build.
