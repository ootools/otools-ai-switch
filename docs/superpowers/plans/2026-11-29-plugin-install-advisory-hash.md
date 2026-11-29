# Plugin Install Advisory Hash Implementation Plan

> **For agentic workers:** Use executing-plans inline. Track the RED/GREEN evidence below; do not delegate or touch unrelated pending changes; commit only when explicitly requested.

**Goal:** Correct installation hints and make plugin SHA-256 advisory.
**Architecture:** Keep folder/URL format support unchanged. Compare downloaded bytes in memory; return non-fatal warnings in the existing PluginSummary.warnings field and display them after installation.
**Tech Stack:** React, TypeScript, Vitest, Rust, Tokio, Axum, sha2.
**Spec:** docs/superpowers/specs/2026-11-29-plugin-install-advisory-hash-design.md

## Global constraints
Preserve existing manifest, script, URL and size validation. Do not change PII checksum enforcement. Preserve unrelated working-tree changes.

## Review focus
- Empty and whitespace hashes must reach installation through both the form and command handler.
- Invalid and mismatched hashes must warn without blocking publication.
- Matching hashes must not warn (including uppercase and surrounding whitespace).
- Invalid manifests and oversized downloads must remain rejected regardless of hash.
- A warning must not remain visible during the next installation attempt.

## Task 1: Correct plugin installation behavior
Files: tests/PluginsSettings.test.tsx, native/src/services/plugin_service.rs, native/src/web/handlers/mod.rs, src/components/settings/PluginsSettings.tsx, src/lib/api/client.ts, src/lib/i18n.tsx, docs/plugins/quickstart.md.
- [x] Add focused UI/service/command regression tests before production changes.
- [x] Run focused tests and record expected failures (RED).
- [x] Make hash optional, compare in memory with advisory warnings, display warnings, correct bilingual hints and document format support.
- [x] Run focused tests and record passing results (GREEN).
- [x] Run related frontend/native checks, typecheck and build; review the final diff.

## Evidence and rulings
- Scope: URL installation remains JSON-only; the stale hint incorrectly applied that restriction to local folder installation.
- Ruling: Hash problems produce visible warnings rather than silently ignoring a supplied digest; no new permanent metadata or archive support is needed.
- RED frontend: 3 expected failures / 6 passes (outdated hints, required digest and absent warning UI).
- RED native: 5 expected failures / 1 pass (blank/invalid/mismatched digests and required command argument); matching uppercase digest already passed.
- Frontend initial GREEN: 9/9; related settings/plugin/PII/i18n regression: 35/35; middleware documentation fixtures: 7/7.
- TypeScript and production build passed; build reports existing OCR eval/chunk-size warnings.
- Final frontend regression: 5 files / 35 tests passed, including clearing warnings while the next request is still pending.
- Final native plugin/command regression: 52 tests passed, including advisory hashes, installation atomicity, local middleware scripts and the unchanged strict shared SHA-256 verifier.
- Final typecheck, scoped Rust formatting and scoped git diff whitespace checks passed. Reviewed all task-owned changes; unrelated concurrent supplier-filter/Gemini changes were not edited.
- Implementation completion: no dependencies, branches, releases, installed plugins or user settings were changed; the implementation was initially left uncommitted.
- Follow-up: the user explicitly requested a local commit; include only this task's code, tests and documentation, without pushing.
