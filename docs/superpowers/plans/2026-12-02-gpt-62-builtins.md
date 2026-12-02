# GPT-6.2 Built-in Defaults Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add `gpt-6.2-astra` and `gpt-6.2-sol` to the built-in Codex model list with `low` through `max` reasoning levels and a 1,000,000-token default context window.

**Architecture:** Extend the Rust baseline model list and server capability tables, mirror capabilities in TypeScript and the account summary, and keep both implementations aligned through the shared JSON fixture. Preserve all existing model entries and behavior. Gemini and Grok retain their existing catalog fallback defaults; only Codex uses the editable persisted baseline.

**Tech Stack:** Rust, TypeScript, Vitest, Cargo tests, shared JSON fixture.

**Spec:** `docs/superpowers/specs/2026-12-02-gpt-62-builtins.md`

## Global Constraints

- Add only `gpt-6.2-astra` and `gpt-6.2-sol`.
- Each new model has exactly `low`, `medium`, `high`, `xhigh`, `max`; do not include `ultra`.
- Each new model defaults to a decimal context window of `1_000_000`.
- Do not alter pre-existing model defaults.

## Review Focus

- Baseline model list fallback and stored custom model order: new defaults must be included without changing custom order/round-trip behavior; pin in the route-pool repository test.
- Rust and TypeScript capability drift: pin both new IDs in the shared fixture and verify each side against it.
- Reasoning default selection: assert each model's catalog default is `max`, the last advertised tier.

---

### Task 1: Extend GPT-6.2 baseline defaults

**Files:**
- Modify: `native/src/services/route_pool_baseline_models.rs`
- Modify: `native/src/services/route_model_capability.rs`
- Modify: `native/src/database/repositories/route_pool_repository.rs`
- Modify: `src/lib/codexModelCapability.ts`
- Modify: `tests/fixtures/codex-model-capability.json`
- Test: `native/src/services/route_model_capability.rs`
- Test: `native/src/database/repositories/route_pool_repository.rs`
- Test: `native/src/services/route_pool_service.rs`
- Test: `native/src/services/route_proxy_service.rs`
- Test: `tests/codexModelCapability.test.ts`

**Interfaces:**
- Rust `default_models("codex")` supplies the built-in list.
- Rust `baseline_reasoning_levels` / `codex_reasoning_profile` and `codex_default_context_window` define catalog behavior.
- TypeScript `codexBaselineReasoningLevels`, `thirdPartyDefaultReasoningLevels`, and `codexDefaultContextWindow` mirror those values.
- `tests/fixtures/codex-model-capability.json` is the cross-language contract.

- [x] Add Rust assertions for each model's exact reasoning ladder, `max` catalog default, and `1_000_000` context window; update the repository fallback expectation and the catalog hardcoded fallback expectation to include both IDs.
- [x] Add TypeScript assertions for each model's exact ladder, `max` default selection, and `1_000_000` context window; add both models to the shared fixture.
- [x] Run the focused Rust and Vitest tests and confirm they fail because the new defaults are absent.
- [x] Add both IDs to the route-pool and model-catalog Rust default lists, the Rust capability tables, and the mirrored TypeScript profile/context tables.
- [x] Run the focused Rust and Vitest tests and confirm they pass.
- [x] Synchronize the account summary baseline and its regression test; refresh frontend API fixtures to include both GPT-6.2 models.
- [x] Run the full frontend suite with `pnpm test:run` (1099 passed) and the native suite with `cargo test -- --test-threads=1` from `native`; frontend passed 1099/1099 and native passed 2346 tests plus 4 plugin-boundary tests (7 ignored).
- [x] Re-verify the account summary test, full frontend suite (1099/1099), typecheck, and Rust model-capability module tests (72 passed).
