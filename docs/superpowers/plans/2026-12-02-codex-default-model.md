# Codex Default Model Implementation Plan

> **For agentic workers:** execute this plan inline in the current session using test-driven-development; preserve the user's working tree and do not begin unrelated queued work. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Let users choose the Codex CLI's root default model from the current Codex model catalog when writing client configuration.

**Architecture:** Keep the choice as page-local draft state and pass an optional model ID through the existing config-write and stale-check commands. The native route-config service validates the ID against the freshly resolved catalog, while the Codex adapter writes the root `model` and matching reasoning default; no selection retains current behavior.

**Tech Stack:** React, TypeScript, TanStack Query, Tauri command bridge, Rust, TOML, Vitest, Cargo tests.

**Spec:** `docs/superpowers/specs/2026-12-02-codex-default-model-design.md`

## Global Constraints
- The selector is in the Codex card's expanded details and uses the current `list_route_proxy_models("codex")` catalog.
- No explicit choice preserves the existing valid-model-then-first-model behavior.
- An explicit choice is applied only on the existing “写入配置” action and writes the root-level `model` plus that model's default reasoning level.
- Revalidate the explicit model against the current catalog at write time; reject a missing ID instead of silently choosing another model.
- Treat the choice as page-local draft state; add no database field, setting, or migration.
- Pass the same override to config staleness detection; non-Codex clients retain existing behavior.

## Review Focus
- A catalog refresh removes an already-selected ID: keep it visibly unavailable and reject the write rather than clearing it or falling back. Test: `write_config_rejects_codex_default_model_missing_from_current_catalog` and the stale-selection UI regression.
- Existing `config.toml` has a different still-valid model: explicit selection must win, but no selection must preserve it. Test: `explicit_codex_model_overrides_existing_root_model_and_sets_its_reasoning_default` plus the existing no-override fallback tests.
- The selected model has no reasoning levels: remove a stale root `model_reasoning_effort` rather than retaining an unsupported value. Test: `explicit_codex_model_without_reasoning_levels_removes_existing_effort`.
- A model choice differs from the written config: the stale indicator must reflect that same choice. Test: `stale_check_uses_codex_default_model_override` and the UI stale-query argument assertion.
- A non-Codex client/group is written while a Codex choice exists: its generated config and command arguments remain unaffected. Test: UI regression for non-Codex writes and native adapter/service regression for non-Codex inputs.

## File Structure
- `native/src/adapters/route_config/mod.rs`: add the optional Codex model override to the shared route-config input.
- `native/src/adapters/route_config/codex.rs`: apply the override to the root Codex model and reasoning setting; retain the current fallback when absent.
- `native/src/services/route_config_service.rs`: validate the selected ID against resolved Codex models and feed the same input to write and rendered-config stale-check paths. Preserve existing service entry points for callers that do not specify a model; add model-aware variants used by the web handler.
- `native/src/web/handlers/mod.rs`: parse `codexDefaultModel` and forward it to the model-aware write and stale-check service methods.
- `src/lib/api/client.ts`: add an optional model argument to the existing write and stale-check wrappers and serialize it as `codexDefaultModel`.
- `src/screens/ClientSetupScreen.tsx`: render the Codex-only selector, hold a page-local draft, and pass it only for groups containing the native `codex` client in both write and stale-check flows.
- `tests/ClientSetupScreen.test.tsx`: verify selector/catalog behavior, write/stale propagation, expired choices, and isolation from other client groups.
- Inline Rust tests in `codex.rs` and `route_config_service.rs`: pin adapter selection, validation, stale detection, and unchanged no-override semantics.

---

### Task 1: Native Codex model selection and validation

**Files:** `native/src/adapters/route_config/mod.rs`, `native/src/adapters/route_config/codex.rs`, `native/src/services/route_config_service.rs`

- [x] Add adapter regression `explicit_codex_model_overrides_existing_root_model_and_sets_its_reasoning_default`; assert the explicitly selected catalog ID replaces a different valid root `model`, and `model_reasoning_effort` equals the selected model's last declared reasoning level.
- [x] Add adapter regression `explicit_codex_model_without_reasoning_levels_removes_existing_effort`; seed a root effort, select a catalog model with no levels, and assert the effort key is absent.
- [x] Run the two focused Codex adapter tests; both initially failed on the unchanged root model, then passed after the adapter change.
- [x] Add `codex_default_model: Option<String>` to `RouteConfigInput`; implement explicit-selection precedence in `apply_managed_config`, leaving existing valid-model/first-catalog fallback unchanged when `None`. Update existing `RouteConfigInput` literals with `None` and add the selected model fixtures where required.
- [x] Add model-aware `write_configs_with_codex_default_model` and `write_configs_for_home_with_codex_default_model` service paths; keep existing method signatures delegating with `None`, and populate the override only for the native `codex` adapter.
- [x] Validate a supplied model against the freshly resolved Codex catalog before enqueuing config writes; return recoverable `config.codex_default_model_unavailable` if the native Codex adapter is selected and the ID is no longer present.
- [x] Add service regression `write_config_rejects_codex_default_model_missing_from_current_catalog`; assert the error code and that the Codex config file remains unchanged.
- [x] Run `cargo test --manifest-path native/Cargo.toml --lib adapters::route_config::codex::tests` (15 passed) and `cargo test --manifest-path native/Cargo.toml --lib services::route_config_service::tests` (79 passed).

### Task 2: Same override in rendered-config stale detection

**Files:** `native/src/services/route_config_service.rs`, `native/src/adapters/route_config/codex.rs`

- [x] Add `stale_check_uses_codex_default_model_override`; write/seed a config with one valid model, evaluate staleness with a different valid override, and assert `true`; evaluate with the matching override and assert `false`.
- [x] Run the focused test; it first failed to compile because the model-aware stale-check API was missing, then passed after implementation.
- [x] Add `config_write_is_stale_with_codex_default_model` and its home-scoped implementation while preserving the existing no-override stale-check methods as delegating wrappers; feed the override into the same `RouteConfigInput` creation path used for writes.
- [x] Run `cargo test --manifest-path native/Cargo.toml --lib services::route_config_service::tests` — 80 passed; the new regression also confirms absent-override behavior.

### Task 3: Command bridge, Codex picker, and UI propagation

**Files:** `native/src/web/handlers/mod.rs`, `src/lib/api/client.ts`, `src/screens/ClientSetupScreen.tsx`, `tests/ClientSetupScreen.test.tsx`

- [x] Add UI regression `renders_codex_default_model_picker_and_passes_selection_to_write`; with two catalog entries, assert the accessible “Codex 默认模型” selector offers both, defaults to “不覆盖（沿用当前配置）”, and passes the selected ID only with the Codex client group.
- [x] Add UI regression `passes_codex_default_model_to_stale_check_and_keeps_expired_choice_visible`; assert the selected draft participates in the stale-check query and a choice removed from the refreshed catalog remains selected as unavailable instead of silently clearing.
- [x] Add UI regression `does_not_pass_codex_default_model_to_non_codex_groups`; write another platform/client with a Codex draft and assert its wrapper call carries no override.
- [x] Run `pnpm exec vitest run tests/ClientSetupScreen.test.tsx` and confirm the new selector/argument assertions fail before implementation.
- [x] Extend `writeRouteProxyConfigs(baseUrl, platform, clientKeys, codexDefaultModel?)` and `routeConfigWriteIsStale(baseUrl, platform, clientKeys, codexDefaultModel?)` in `src/lib/api/client.ts`; pass `codexDefaultModel` through to the Rust command payload.
- [x] Parse optional `codexDefaultModel` in both Rust handler arms and call the model-aware service methods. Keep `null`/omitted payloads equivalent to the old no-override path.
- [x] Add a page-local `string | null` draft state and a Codex-only `<select>` under the expanded native Codex card. Populate from `cursorModels`; preserve an unavailable selected ID as a visible option if the catalog changes; do not persist the draft to settings.
- [x] Include the draft in the stale query key and pass it to stale checks only for groups whose `clientKeys` include `codex`; pass it to writes under the same condition. A missing explicit model must not be converted to `null` automatically.
- [x] Run the focused screen test, `pnpm test:run`, `pnpm build`, `cargo test --manifest-path native/Cargo.toml --lib adapters::route_config::codex::tests`, focused route-config service tests, and `git diff --check`; record any pre-existing verification blockers without changing unrelated code.

## Self-Review
- Spec coverage: catalog-backed Codex-only picker and local draft (Task 3); no-choice fallback and explicit root model/reasoning behavior (Task 1); fresh-catalog rejection (Task 1); stale detection parity (Task 2); no database migration and non-Codex isolation (Global Constraints and Task 3).
- Step scan: each checklist item names a regression, one implementation boundary, or one verification command; the `RouteConfigService` no-override entry points remain source-compatible for existing callers and tests.
- Type consistency: frontend payload uses `codexDefaultModel`; Rust parses it as `Option<String>`; service receives an optional borrowed/string value and stores the Codex-only value in `RouteConfigInput.codex_default_model`.
- Review Focus coverage: expired selection (Tasks 1 and 3); explicit/no override (Task 1); no reasoning levels (Task 1); stale parity (Task 2 and 3); non-Codex isolation (Task 3).
- Proportion: tasks follow the three feature seams—native behavior, stale rendering, and existing UI/command flow—without adding new persistence or dependencies.
