# OAuth Staged Import Implementation Plan

> **For agentic workers:** Use executing-plans inline. Steps use checkbox syntax.

**Goal:** optional import batch names and staged Codex/Claude/Gemini/Grok authorization with explicit unified save.
**Architecture:** extend the existing login runtime with provider-aware credential preparation, isolated provider processes, and a dedicated frontend panel; reuse official import saving.
**Tech Stack:** React/TypeScript, Vitest, Rust/Tokio/reqwest/sqlx.
**Spec:** docs/superpowers/specs/2026-11-29-oauth-staged-import-design.md

## Global Constraints
No new dependencies. Preserve unrelated dirty routing files and existing login directories. No automatic credential persistence. Empty name means no batch. Only loopback OAuth callbacks; validate state, use PKCE, redact protocol errors. Keep unified pool behavior.

## Review Focus
- Late authorization after cancel/unmount never silently saves or discards earlier collected entries.
- Invalid edited JSON must not be overwritten by an authorization result.
- Repeated polling yields one appended item per session.
- Missing CLI, provider denial, timeout and malformed callback surface safe errors.
- Blank batch names work for JSON and files; named batches and mixed vendors remain supported.

## Task 1: Optional batches
Files: native/src/services/route_credential_service.rs, tests/AccountsScreen.test.tsx, src/screens/AccountsScreen.tsx.
- [ ] Add/run failing tests: unnamed JSON/files import succeeds with no batch; named behavior remains.
- [ ] Return None for empty optional batch labels, remove UI required validation.
- [ ] Run focused Rust/frontend tests.

## Task 2: Staged provider authorization
Files: native/src/services/codex_oauth/{mod.rs,providers.rs,tests.rs}, native/src/core/subscription_login.rs, native/src/web/handlers/mod.rs, src/lib/api/{types.ts,client.ts}.
Produces: start_subscription_oauth(input) / get_subscription_oauth_status(session_id) / cancel_subscription_oauth(session_id), status with optional credential JSON; prepare_subscription_login(vendor,path) returns JSON entries.
- [ ] Add/run failing runtime tests proving prepared login with empty name creates no accounts/batches; parser/callback/CLI resolver tests.
- [ ] Add provider/default/prepare flags preserving old Codex API; prepare normalized CPA JSON only after cleanup.
- [ ] Implement official Claude setup-token capture and Gemini PKCE callback with bounded messages, cancellation, safe errors.
- [ ] Add typed frontend wrappers and command routing, local-file preparation without import.
- [ ] Run Rust tests/check.

## Task 3: OAuth tab and unified save
Files: src/components/accounts/OAuthImportPanel.tsx, src/lib/oauthImport.ts, src/screens/AccountsScreen.tsx, tests/OAuthImportPanel.test.tsx, tests/oauthImport.test.ts, tests/AccountsScreen.test.tsx.
- [x] Add/run failing tests: provider buttons, staged append, repeat authorizations, cancellation, malformed JSON, optional batch and explicit save.
- [x] Split tabs; preserve independent JSON drafts; local-file import clearly labeled; save through existing mutation with optional batch.
- [x] Remove obsolete dialog mounts from screen, preserving standalone compatibility.
- [ ] Run focused tests/typecheck, full Vitest suite, Rust suite, production build. See execution ledger for completed checks and unrelated blockers.

## Execution ledger
- Baseline CodexOAuthDialog suite: 11 passing tests.
- Ruling: execute locally on existing main branch, no unsolicited commits/pushes; user asked for implementation, not publishing.
- Ruling: Claude uses documented setup-token so no unsupported keychain scraping or undocumented OAuth client registration is needed; UI must identify its access-only long-lived credential.


## Resume ledger — 2026-11-30 continuation
- Claude PTY root cause: Windows child inherited parent std handles instead of attaching to ConPTY. Setting STARTF_USESTDHANDLES restored a real terminal; production `terminal.rs` + `cli.rs` harness: 6 passed, 1 intentionally ignored. macOS aarch64 cross-target harness check passed after adapting `openpty` mutable pointers. No real authorization was run.
- OAuth owner now lives in AccountsScreen parent memory: successful results survive tab/modal unmount, terminal cancellation and late-start completions; malformed drafts keep a retryable pending result. Added regressions for close/reopen recovery, late start, cancel-success after unmount, exactly-once append, no DB import, and local-read dedupe across remount. Panel suite: 16 passed.
- Grok CLI now removes inherited `GROK_AUTH` and `GROK_CODE_XAI_API_KEY`; isolated production CLI harness test passed. Unix executable resolver fixture now sets execute permission and has a non-executable rejection test; Unix runtime unavailable on this host.
- Frontend verification: AccountsScreen focused OAuth tests 4 passed; `pnpm exec tsc --noEmit` passed; `pnpm build` passed. Full Vitest: 94 suites passed, 2 suites failed (AccountsScreen direct-mode argument expectation and TrafficScreen invalid-interval disabled expectation), 1041 tests passed, 2 failed, 1 uncaught direct-mode mock error. These are outside OAuth changes.
- Native crate OAuth tests could not be compiled after concurrent direct-mode work introduced duplicate `is_codex_client`, private Gemini env export, invalid `?` on `Result` in an `Option` function, and `restore_auth` signature/test mismatches in `direct_mode_service.rs` and its tests. The full-crate run stopped at compile; production CLI/PTY coverage passed in the isolated harness. Do not overwrite those concurrent edits as part of this task.
- Remaining validation: rerun full native/frontend suites when concurrent blockers are resolved. Grok/Claude real-account E2E and exact Grok quota-window/reset discovery remain intentionally unverified; UI must report unavailable rather than infer limits.
