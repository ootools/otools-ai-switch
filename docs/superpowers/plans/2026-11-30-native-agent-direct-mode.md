# Native agent direct-mode implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Route direct mode from credential kind and protocol to compatible native agents, including per-account Claude API slots.
**Architecture:** Add a credential-aware target catalog over the existing route-config adapter registry, then use those adapters and the existing direct-mode transaction to write selected native config/auth and restore gateway config safely. Add a target selector to the existing confirmation dialog.
**Tech Stack:** Rust, SQLite migrations, serde_json, React/TypeScript, Vitest.
**Spec:** `docs/superpowers/specs/2026-11-30-native-agent-direct-mode-design.md`

## Global Constraints
- Follow the official-provider and API-dialect matching rules in the spec exactly; the backend is authoritative.
- Do not expose API keys, OAuth tokens, auth files, or backup contents in target/status responses.
- Preserve account data and existing adapter behavior outside direct mode; do not overwrite unrelated client settings.
- Preserve all pre-existing modifications, including the in-progress Gemini and OAuth changes; do not stage or commit mixed workspace edits.
- No new dependencies, branch/worktree changes, or publish/install side effects.

## Review Focus
- An unsupported official provider or unknown API dialect yields no target and performs no writes.
- A caller-supplied client/platform pair that no longer matches the account is rejected before file mutation.
- A direct-mode write failing on a Gemini companion file rolls back auth/settings/env together and leaves the binding unchanged.
- Claude API role slots use the selected account's upstream `to` names; official Claude receives no synthetic API slots.
- A client with user edits outside adapter-managed fields preserves them across direct→route transitions.

---

### Task 1: Backend direct-target discovery and validation

**Files:**
- Modify: `native/src/models/direct_mode.rs`
- Modify: `native/src/services/direct_mode_service.rs`
- Modify: `native/src/adapters/route_config/mod.rs`
- Create: `native/migrations/202611300001_client_direct_modes_any_client.sql`
- Modify: `native/src/database/migration_checksums.txt`
- Test: `native/src/services/direct_mode_service/tests.rs`
- Test: `native/src/adapters/route_config/mod.rs`

**Interfaces:**
- Produces `DirectModeTarget { client_key: String, client_name: String, platform: String, restart_required: bool }`.
- Produces `DirectModeService::targets(pool: &SqlitePool, credential_id: &str) -> Result<Vec<DirectModeTarget>, AppError>`.
- Produces `DirectModeService::enable(..., credential_id: &str, client_key: &str, platform: &str)`; it must verify the exact pair against freshly computed targets before writes.
- Official mappings: `openai→codex`, `claude→claude_code`, `gemini→gemini_cli`, `grok→grok`.
- API dialect families: `openai-responses→Codex`, `anthropic→Claude`, `gemini→Gemini`, `openai→Grok/OpenCode/OpenClaw/Hermes`; select visible route adapters, deduplicated by `client_key`.

- [x] Write failing native tests for the official mapping, API dialect lists, unknown protocol/provider, and stale/incompatible target rejection.
- [x] Run `cargo test --lib direct_mode_service::tests::targets_ -- --test-threads=1`; in an isolated source copy with only an OAuth compile shim, all four new tests failed first on the missing target APIs (the production OAuth files were untouched).
- [x] Add the serializable target DTO, target discovery, and backend revalidation using registered adapters; exclude non-agent companion targets and deduplicate app targets.
- [x] Add a migration rebuilding `client_direct_modes` without its two-client `CHECK`, preserving every row/column, and append its SHA-384 checksum.
- [x] Run the direct target tests and adapter registry tests; require all new cases to pass.

### Task 2: Native direct config/auth transaction and Claude slots

**Files:**
- Modify: `native/src/services/direct_mode_service.rs`
- Modify: `native/src/services/direct_mode_service/storage.rs`
- Modify: `native/src/services/direct_mode_auth.rs`
- Modify: `native/src/adapters/route_config/mod.rs`
- Modify: `native/src/services/route_config_service.rs` only if an existing Claude slot resolver needs a narrow reusable entry point
- Test: `native/src/services/direct_mode_auth.rs`
- Test: `native/src/services/direct_mode_service/tests.rs`

**Interfaces:**
- Consumes Task 1's `DirectModeTarget` and validated `client_key`/`platform` pair.
- For API accounts, construct each selected adapter's `RouteConfigInput` with the credential's upstream base URL, API key, and concrete upstream model IDs; Gemini companion targets share the existing grouped write transaction.
- Claude API direct env values resolve each `CLAUDE_MODEL_SLOTS` alias, Subagent alias, and fallback alias from the credential's enabled `model_mappings[*].to` values. Empty/missing role mappings stay unset. Official Claude OAuth remains unchanged.
- Credential files use the app-specific native auth location; adapters without a separate auth store use an explicit no-auth location and must still participate safely in direct-mode rollback/restore.

- [x] Write failing renderer tests for Claude per-role upstream model values, subagent/fallback values, absent roles, and unchanged official Claude OAuth behavior.
- [x] Run Claude API renderer coverage in the current working tree; the focused Rust test filter passes without the earlier OAuth blocker.
- [x] Add Claude API slot rendering from account mappings without changing proxy behavior or official Claude auth.
- [x] Write failing service tests for at least one alternate API adapter, native official credential injection, Gemini's two-file atomic direct write/rollback, and direct→route restoration with unrelated config preserved.
- [x] Implement API direct input construction, official credential-to-native-file rendering, generic/official configuration cleanup, and no-auth storage handling through the existing transaction. Keep auth/config writes atomic and restore the previous files on any failure.
- [x] Run auth-renderer, direct-mode service, route-config service, and Gemini adapter tests; require all new cases to pass.

### Task 3: Credential-aware target picker

**Files:**
- Modify: `src/lib/api/types.ts`
- Modify: `src/lib/api/client.ts`
- Modify: `native/src/web/handlers/mod.rs`
- Modify: `src/components/accounts/DirectModeDialog.tsx`
- Modify: `src/screens/AccountsScreen.tsx`
- Test: `tests/AccountsScreen.test.tsx`

**Interfaces:**
- `getClientDirectTargets(credentialId: string): Promise<DirectModeTarget[]>` invokes a desktop-only `get_client_direct_targets` command.
- `enableClientDirectMode(credentialId: string, clientKey: string, platform: string): Promise<DirectModeStatus>` sends the chosen target; backend validation from Task 1 remains authoritative.
- The dialog presents a single official target as informational/default and lets API-account users select among compatible clients; no-target/error/loading states do not submit.

- [x] Add a failing AccountsScreen test proving API accounts show the compatible target picker, official accounts select only their native target, and the selected `client_key`/`platform` reach the mutation.
- [x] Run `pnpm exec vitest run tests/AccountsScreen.test.tsx --reporter=dot`; the final run passes.
- [x] Add the API types/client calls and desktop command dispatch for target discovery and selected-target enable.
- [x] Add loading, empty, error, and single/multiple target states to the confirmation dialog; keep direct-mode warning and restart messaging accurate.
- [x] Run the AccountsScreen tests and `pnpm typecheck`; require both to pass.

### Task 4: End-to-end verification and final review

**Files:**
- Modify only feature files found by the review; never clean or stage unrelated workspace changes.

- [x] Run focused native tests for target resolution, direct auth, direct service and route adapter groups.
- [x] Run `pnpm exec vitest run tests/AccountsScreen.test.tsx --reporter=dot`, `pnpm typecheck`, and `pnpm build`.
- [x] Run `git diff --check` and inspect final direct-mode/status/API changes; known EOF blank-line warnings in concurrent edits were left untouched.
- [x] Verify native tests in the current working tree; the earlier OAuth compile limitation no longer reproduces.
- [x] At the caller's explicit request, commit only the reviewed direct-mode feature changes; preserve concurrent OAuth, quota, and proxy work.
