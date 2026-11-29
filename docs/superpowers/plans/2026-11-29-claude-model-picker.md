# Claude Code Model Picker Implementation Plan

> **For agentic workers:** execute natively in this session using test-driven-development; preserve the user's existing working tree and request no additional feature-selection confirmation.

**Goal:** Automatically write unified-pool routable models into Claude Code `/model`.
**Architecture:** Add native route IDs to the Claude-specific write plan, merge picker rows in a focused helper, and use the existing config coordinator for every write/refresh path.
**Tech Stack:** Rust, serde_json, SQLx SQLite, React, Vitest.
**Spec:** `docs/superpowers/specs/2026-11-29-claude-model-picker-design.md`

## Global Constraints
- Unified pool storage is `codex`; Claude is a write-target identity only.
- No checkboxes, dependencies, or database migrations.
- Preserve unrelated changes, third-party model catalogs, role env keys, and user picker rows/settings.
- Do not commit or publish mixed pre-existing workspace changes.

## Review Focus
- Precise mode IDs must retain the account prefix, not upstream target names.
- Empty or changed pools must remove only unchanged generated rows.
- Manual duplicate IDs and edited generated rows must remain user-owned.
- Existing malformed picker settings must not be overwritten silently.
- Explicit global client JSON and non-Claude clients must keep their behavior.

## Task 1: Automatic native picker, including UI explanation
Files: `native/src/services/route_config_service.rs`, `native/src/adapters/route_config/{mod.rs,json_agent.rs,claude_model_picker.rs}`, `src/components/accounts/ClaudeSlotSettingsDialog.tsx`, `src/lib/claude-roles.ts`, `tests/{ClientSetupScreen,AccountsScreen}.test.tsx`.
Interfaces: `ClaudeEnvPlan` carries native routable IDs separately from third-party `client_models`; the picker helper merges `serde_json::Map` values.
- [x] Add write-path tests for codex unified members, aggregate/precise IDs, manual rows, refresh and drift; assert updated UI explanation.
- [x] Run targeted native and frontend tests; observe failures caused by missing picker rows/old copy.
- [x] Implement catalog-to-plan projection and generated-row merge, keeping all existing write entry points intact.
- [x] Add preservation, malformed-input, empty-pool and non-Claude helper tests; run all affected suites.
- [x] Run frontend build, native related tests, diff checks and independent final review.

## Execution record
- User clarified automatic behavior and the existing unified `codex` pool; implementation proceeds directly without a new selection workflow.

- RED: the UI copy regression failed; isolated native run had 9 expected missing-feature failures and 1 preservation baseline pass. GREEN: all 10 picker regressions passed.
- Verification limitation: the existing pending `direct_mode_service.rs` companion-write code does not await `lock_for_path` and prevents normal native compilation. Only a temporary source copy receives that workaround; workspace code is unchanged.

## Verification results
- `pnpm test:run`: 93 files / 1006 tests passed after updating the obsolete Subagent placeholder assertion.
- `pnpm build`: passed (existing OCR/Vite dependency warnings remain).
- Feature-scoped `git diff --check` and new-helper `rustfmt --check`: passed. A whole-workspace diff check additionally reports existing blank EOF lines in the unrelated proxy/bridge modifications.
- Initial native tests run from an isolated source copy with only the pre-existing async-lock compile error bypassed. Initial full run: 2219 passed, 6 failed, 6 ignored. All 11 newly added native regressions passed; all 130 Claude-named tests and all 74 config-service tests passed (overlapping groups).
- Normal workspace native compilation remains blocked by `direct_mode_service.rs` using the `lock_for_path` future without awaiting it (E0308/E0599). No workaround was applied to the workspace or shipped artifact.

### Full native failures and baseline comparison
The same isolated workaround was used for the baseline, with this feature's edited native files replaced by their exact pre-task copies.

| Test | Pre-task baseline, individual execution |
| --- | --- |
| `adapters::route_config::tests::registry_keys_are_unique_across_target_and_client_platform_pairs` | Reproduces: Gemini companion adapter duplicate pair |
| `database::repositories::route_credential_repository::tests::reorder_keeps_keyword_filtered_neighbors_adjacent` | Reproduces |
| `services::route_proxy_service::tests::request_compression_manual_on_reaches_the_proxy_upstream` | Reproduces |
| `services::plugin_middleware::tests::composition_recovery_first_wins_and_reordering_changes_winner` | Passes individually; full-run concurrency-sensitive failure |
| `services::route_proxy_service::tests::random_id_installed_retry_and_health_use_production_proxy` | Passes individually; full-run concurrency-sensitive failure |
| `services::route_proxy_service::tests::review_continuation_runs_all_attempt_stages_and_response_headers` | Passes individually; full-run concurrency-sensitive failure |

No unrelated pending changes were reverted, committed, packaged, installed, or published.

- Independent review found one important 1M-safety issue: catalog OR-expansion can offer an aggregate `[1m]` option even when a routable account lacks that capability. Fix pass adds a failing mixed/fallback-target regression, preserves precise account scoping, and leaves literal non-Claude IDs intact.
- Before this review fix, related native cases plus the three concurrency-sensitive cases passed serially: 195/195.

- Final review fix: mixed/fallback 1M regression observed RED, then GREEN. Effective-route-group capability filtering also preserves account-scoped precise 1M options and literal non-Claude IDs. All 197 selected Claude/config-service and retry cases now pass serially, including all 13 new native regressions.

### Final post-review native verification
- Related native/config tests and the formerly concurrency-sensitive cases: **197 passed**, 0 failed, single-threaded.
- Final complete native library run, single-threaded: **2224 passed, 3 failed, 6 ignored**. The three remaining failures exactly match those reproduced against the pre-task source: `registry_keys_are_unique_across_target_and_client_platform_pairs`, `reorder_keeps_keyword_filtered_neighbors_adjacent`, and `request_compression_manual_on_reaches_the_proxy_upstream`.
- All **13 new native regressions passed**, including the independent-review 1M-safety fix. The three transient failures from the initial parallel run also passed in this complete serial run.
- Independent review: one important finding fixed by an observed RED-to-GREEN regression; no other important feature-local findings reported. No deferred feature-local findings.
- Task 1: complete; no package was installed or published. The subsequent user request authorizes committing only this feature, excluding all pre-existing pending changes.

- Native plugin-boundary integration tests: final serial execution **4/4 passed**. A preceding parallel execution had shared-lifecycle interference in `private_state_survives_shutdown_and_can_reinitialize` and `shutdown_is_idempotent_without_initializing_a_runtime`; both pass in the full serial integration run, and no boundary implementation was changed.

## Feature-only commit preparation
- Reconstructed the prospective commit from the exact current HEAD plus this feature, excluding the pending Gemini companion/proxy edits even in shared files. Native validation uses that standalone snapshot without any compile workaround.
- Exact feature-only commit snapshot verification: **194 passed, 0 failed**, single-threaded Claude/config-service tests; no unrelated compile workaround was required.
