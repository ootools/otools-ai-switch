# Claude Code model picker extension

## Intent and scope
Automatically extend Claude Code `/model` during the existing client-config write, exactly like other clients. There is one unified account pool, stored as `codex`; `claude` is a client/protocol identity, not a separate pool. No new checkbox or model-selection workflow.

## Approach
Use the unified pool's native route catalog for Claude Code and write `modelPicker.options`. Keep third-party clients' upstream-name catalogs unchanged. Aggregate mode uses mapped request aliases; precise mode uses the existing account prefixes. Reuse the existing coordinator so initial writes, refreshes, drift detection, backups, and direct-mode restoration stay consistent.

## Preservation
Retain fixed role env settings and built-in menu choices. Preserve manual picker rows and picker settings. Track exact generated row snapshots under `aiSwitch`, replacing only those unchanged generated rows on subsequent writes. Deduplicate by model ID. A Claude `[1m]` option is generated only when every target that can receive that route (including catch-all mappings) declares 1M support; precise account-scoped IDs are checked only against their target group. Literal non-Claude IDs ending in `[1m]` remain untouched. Refresh removes stale generated models after pool/mode changes; empty pools remain writable without inventing model IDs. Pool-wide explicit client JSON keeps its established priority, with automatic rows merged into its picker afterward.

## Constraints and verification
`modelPicker` requires Claude Code v2.1.242+. No new dependencies or pool schema. Leave unrelated pending changes untouched. Prove unified codex membership, aggregate/precise routing IDs, idempotent refresh and cleanup, preserved manual rows/settings, malformed-input safety, Claude-only behavior, and updated explanatory UI copy. Alternatives: relying on discovery filters out non-Claude IDs; manual selection contradicts the requested automatic behavior.
