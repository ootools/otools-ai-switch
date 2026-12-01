# Stream Recovery Diagnostics Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [x]`) syntax for tracking.

**Goal:** Recover the observed SSE read-error frame and explain recovery decisions in persisted live logs.

**Architecture:** Extend exact/default failure matching without overriding permanent-error constraints. Accumulate bounded metadata-only notes on `StreamCompletion` and merge them into the existing live-log notes field; keep stream/accounting behavior unchanged except the explicitly approved recoverable errors.

**Tech Stack:** Rust / axum / reqwest / QuickJS; JSON default rules; existing React live-log notes UI.

**Spec:** `docs/superpowers/specs/2026-12-01-stream-recovery-diagnostics.md`

## Global Constraints

- Work on main; no branch, worktree, subagents, release, live configuration change, or install. The user subsequently authorized committing and pushing this plugin repository only; do not commit the parent repository pointer.
- Do not log prompts, response text, keys, URLs, or arbitrary upstream error strings in recovery notes.
- Preserve custom rules, recovery toggles/budgets, hard-error refusal, and existing accounting.
- Use `CARGO_PROFILE_TEST_STRIP=none CARGO_PROFILE_DEV_STRIP=none` for this machine's tests; no repository toolchain changes.

## Review Focus

- HTTP 200 SSE errors must not rely on HTTP 5xx matching.
- Disabled/custom rule policies and hard errors must not be silently overridden.
- EOF with only opening frames has no resumable output and needs an explicit diagnostic.
- Failed recovery must return the held upstream error, not fabricate completion.
- Client cancellation, gateway stop, and repeated rounds must remain bounded and distinguishable without payload previews.

## Task 1: Recover the observed SSE error

**Files:** `native/src/services/builtin_plugins/scripts/failure-rules.json`; new `native/src/services/route_proxy_service/stream_recovery_tests.rs`; include in `route_proxy_service.rs` tests.
**Interfaces:** Existing `configured_decision`, `run_salvage_request`, and scripted local upstream helpers.

- [x] Write failing tests for the observed SSE error and its normal/disabled/failed recovery paths; include hard-error/custom-policy safeguards.
- [x] Run and observe expected failures before changing production behavior.
- [x] Add only exact codes / known message patterns to defaults.
- [x] Run the new behavior tests and existing salvage tests.

## Task 2: Explain stream recovery decisions

**Files:** `native/src/services/route_proxy_service.rs`; `native/src/services/route_proxy_service/stream_recovery_tests.rs`; `README.md`.
**Interfaces:** Add bounded completion-owned recovery notes; pass notes into existing `emit_live_log`/`RouteProxyLiveLogEntry.notes`. No wire/API field changes.

- [x] Add failing assertions for skipped, started, connected, exhausted, completed, HTTP/send/empty-stream failures, and downstream/gateway termination notes.
- [x] Instrument continuation exits and sends; keep details static or numeric and bound count/size.
- [x] Check success and cancellation paths; preserve original failure frames and accounting.
- [x] Run targeted tests, the broader native library suite, middleware docs tests, typecheck, and build; review the final diff.
- [x] Document diagnostics, actual verification results, and any pre-existing suite failures below.

## Execution ledger

- User approved the minimal repair proposed after read-only live-log diagnosis.
- Initial repository state: clean `main` at `3a925a2`.
- Ruling: execute locally without subagents or worktrees, following the user's workspace conventions; cost: no independent reviewer, so the final review is an explicitly recorded self-review.

- Task 1: the previous execution observed 9 failing regressions before implementation. Its next runs exposed the moderation-code safeguard and the false terminal marker inside an error message; both are covered by the final passing regressions.
- Task 2: resumed verification found inconsistent round labels on connection/empty-stream failures. Assertions observed `request_started` round 1 followed by failure round 0 (RED); `stop_recovery_attempt` now records the attempted round (GREEN).
- Environment: this machine's system HTTP proxy can turn a localhost connection refusal into HTTP 502. Tests use process-local empty proxy variables plus explicit loopback `NO_PROXY`; no host/network settings were changed. Merely setting `NO_PROXY=*` did not isolate the fixture here.
- Final review: self-review, as required by the no-subagents constraint. Reviewed exact/default matching, permanent error/custom-rule guards, bounded static/numeric notes, original error retention, accounting, and scoped diff. No additional release/install work was performed.
- Ruling: leave unrelated baseline test failures unchanged. The same three failures reproduce from an untouched `git archive 3a925a2` snapshot (not a branch or worktree). Cost: the full native suite is not green in this local environment; they remain a separate investigation rather than expanding this repair.

## Final verification evidence

All native commands used these process-local settings:

```sh
CARGO_PROFILE_TEST_STRIP=none CARGO_PROFILE_DEV_STRIP=none \
HTTP_PROXY='' http_proxy='' HTTPS_PROXY='' https_proxy='' ALL_PROXY='' all_proxy='' \
NO_PROXY='127.0.0.1,localhost' no_proxy='127.0.0.1,localhost'
```

- Targeted native regressions: `cargo test --manifest-path native/Cargo.toml --lib tests::stream_recovery::` — **16 passed, 0 failed**.
- Current native library, serial: `cargo test --manifest-path native/Cargo.toml --lib -- --test-threads=1` — **2334 passed, 3 failed, 7 ignored**.
- Unmodified baseline `3a925a2`, same serial command/environment — **2318 passed, the same 3 failed, 7 ignored**. The difference is exactly the 16 new passing regressions.
- Both serial runs failed only in:
  - `database::recovery_tests::open_migrated_pool_recovers_from_modified_migration_checksum` — SQLite disk I/O error.
  - `services::codex_oauth::providers::cli::terminal_login_tests::claude_terminal_capture_stages_access_token_then_cleans_up_without_real_auth` — synthetic CLI fixture failure.
  - `services::codex_oauth::providers::terminal::tests::child_observes_real_terminal_and_cleanup_releases_the_terminal_session` — synthetic PTY timeout.
- Initial parallel full run: **2334 passed, 3 failed, 7 ignored**; two plugin-state tests that failed there passed in both serial runs. Serial results above are used for the baseline comparison.
- `pnpm install --frozen-lockfile` — succeeded; lockfile unchanged. Required because this checkout initially had no `node_modules` / `tsc`.
- `npm run test:middleware-docs` — **7 passed**.
- `pnpm typecheck` — passed.
- `pnpm test:run` — **101 files / 1093 tests passed**.
- `pnpm build` — passed. Existing OCRAD browser externalization/eval and bundle-size warnings remain; no frontend source or dependency changes.
- `git diff --check` — passed. Rust formatting was scoped to changed spans and the new test module; unrelated existing formatting was left intact.

## Delivery boundary

Commit and push are authorized for `otools-ai-switch/main` only. No version bump, tag, release, marketplace publish, installed plugin replacement, live account/pipeline edit, or parent repository commit is part of this task. Source verification does not mean the running installed plugin already contains this repair.
