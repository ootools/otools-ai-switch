# Gemini gateway and client setup implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Serve Gemini clients from the unified gateway and provide truthful client setup for Gemini CLI, OpenCode and Cursor IDE.

**Architecture:** Add a focused Gemini inbound bridge using Chat as the canonical cross-protocol representation, composing the existing converters. Normalize resource-path models before routing; reuse config snapshots for a dedicated Gemini settings/env group. Extend the existing unified setup screen without touching unrelated account filters.

**Tech Stack:** Rust/axum/serde_json/sqlx; React/TypeScript/Vitest; existing config coordinator.

**Spec:** `docs/superpowers/specs/2026-11-29-gemini-gateway-clients-design.md`

## Global Constraints
- Keep the existing unified model pool, target IDs, retry/accounting/authentication behavior and safe config writer.
- No new dependencies, version bumps, live user config edits, branches or worktrees.
- Preserve concurrent changes in AccountsScreen, SupplierFilterSelect and their tests.
- Cursor is manual IDE BYOK setup, never a fabricated automatic file write.
- Cross-protocol streaming uses the existing buffered transformation architecture.

## Review Focus
- Model aliases containing slashes/percent escapes and body/path disagreement must not bypass routing.
- Native Gemini unknown fields/thought signatures survive; unsupported cross-protocol parts must not disappear.
- A Gemini client key must never leak to the upstream; Gemini-only query flags must not break other dialects.
- Existing Gemini OAuth settings and dotenv comments/quoting must survive unrelated edits and restore correctly.
- Client selection remains opt-in; Cursor must not be marked configured after merely copying fields.

### Task 1: Gemini inbound protocol bridge
**Files:** Create `native/src/services/route_protocol_bridge/gemini_chat.rs`; modify bridge `mod.rs`.
**Interfaces:** Produce `GeminiOperation`, `gemini_model_endpoint(path)`, Gemini request-to-Chat and Chat-response-to-Gemini converters; register GeminiToChat/Responses/Anthropic kinds.
- [ ] Add bridge tests: path versions/unsupported suffixes, path model, generation/system/image/tool conversion, tool response pairing, JSON usage/finish, SSE text/tool argument deltas, native field preservation and malformed unsupported payloads.
- [ ] Run `cargo test --manifest-path native/Cargo.toml --lib gemini_inbound` and observe expected failures.
- [ ] Implement converters and composition with existing chat/Responses/Anthropic helpers, preserving native passthrough.
- [ ] Run bridge tests and existing protocol bridge tests; expected all green.

### Task 2: Gateway Gemini routing and metadata
**Files:** Modify `native/src/services/route_proxy_service.rs`; add `native/src/services/route_proxy_service/gemini_tests.rs`.
**Interfaces:** Consume Task 1 endpoint parser/kinds; inject the resource model before pool routing and rebuild the upstream resource after mappings. Reuse existing model catalog and estimator.
- [ ] Add tests for model alias mapping and path authority, native passthrough, query/auth stripping, Gemini model-list response shape/filter, countTokens shape/auth and POST-only methods.
- [ ] Run `cargo test --manifest-path native/Cargo.toml --lib gemini_gateway`; expected failing assertions.
- [ ] Add localized ingress/routing, model-list/countTokens handling and query filtering.
- [ ] Run gateway tests and native library suite; expected green or explicitly identified baseline failures.

### Task 3: Gemini multi-file config and unified clients
**Files:** Create Gemini adapter and tests; modify route-config registry, config coordinator, target repository/service, route config staleness, client setup helpers/screen; create Cursor panel and tests.
**Interfaces:** Gemini settings/env adapters retain the `gemini_cli` primary target; hidden companion target is only for snapshots/grouped writes. Setup grouping uses the actual descriptor platform rather than a guessed protocol family.
- [ ] Add tests for Gemini env/auth/model merge and idempotence, malformed files, companion atomic failure and snapshots; registry visibility; frontend Gemini/OpenCode visibility and Cursor manual copy.
- [ ] Run focused Rust/Vitest tests; expected new tests fail.
- [ ] Implement grouped Gemini writes, safe env quoting, client discovery and Cursor guide with explicit reachability warning.
- [ ] Run native suite, `pnpm test:run`, `pnpm typecheck`, `pnpm build`; inspect results and final diff. Expected green, with unrelated existing failures reported.

## Execution record
Native inline execution was explicitly requested. Record RED/GREEN results and deviations in this plan's ignored `.superpowers/sdd/2026-11-29-gemini-gateway-clients/progress.md`. Final independent review after implementation.
