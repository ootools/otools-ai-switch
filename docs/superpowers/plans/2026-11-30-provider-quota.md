# Provider-aware official quota in the unified pool

## Approved design
Keep the single account pool (`platform=codex`) intact. Use each saved account's immutable `provider` for official quota endpoint selection and provider-specific credential preparation. Never reinterpret the pool name as the vendor. Show actual quota windows and units, their individual reset timestamps, and a distinct last-refreshed timestamp. Unknown or unavailable data is not zero. Gemini uses the official Code Assist quota protocol rather than fictitious five-hour/weekly windows. Preserve unrelated dirty work and do not commit or publish.

## Implementation plan
- [x] Add regression tests for provider dispatch, unsupported providers, Gemini quota responses, and independent reset/refresh labels; run RED.
- [x] Implement provider-aware quota fetching with explicit unsupported outcomes; adapt Gemini subscription and model buckets without onboarding side effects.
- [x] Update list rendering for provider-specific quota windows and separate reset/update times, preserving the unified pool and existing display preferences.
- [x] Run focused Rust/frontend tests, typecheck, production build, and review the bounded diff (attempts complete; unrelated full-project blockers remain).

## Execution ledger
- User approved the unified-pool/provider correction and implementation on 2026-11-30.
- Existing interrupted OAuth work includes an incomplete `codex_oauth/providers.rs` module; do not hide this baseline build blocker or replace it with a fake successful flow.
- Existing unrelated dirty routing/direct-mode/client-setup changes must be preserved.

- RED observed: display helper module absent; two account-list assertions failed (separate resets and Gemini buckets); provider harness missing dispatch/parser functions. Main native RED also exposed existing incomplete OAuth and parallel direct-mode test blockers.
- GREEN: account-list + display suites: 259 passed; provider module from production source in standalone harness: 6 passed (dispatch identity, true windows/units/low percentages, Gemini buckets, HTTP POST protocol, missing-project partial subscription).
- Implemented OpenAI-only agent identity/credits, mixed-provider refresh summaries, separate per-window resets vs last refresh, canonical quota windows with actual duration/units, Gemini tier/project discovery and per-model quotas without onboarding.
- Ruling: full native testing remains blocked by the previously incomplete `codex_oauth/providers.rs`; test the new production module in an isolated harness instead of fabricating provider login or touching unfinished OAuth work. This does not count as a successful whole-native build.
- Full build/typecheck attempts currently fail in unrelated concurrently modified `src/lib/clientSetup.tsx` and `src/screens/ClientSetupScreen.tsx`. Preserve those files; do not repair unrelated changes in this task.

- Full Vitest attempt: 93 suites passed, 2 failed; 965 tests passed, 1 failed. Failures are the unrelated ClientSetupScreen duplicate declarations and TrafficScreen invalid-interval assertion. Account-list/display suites passed within the full run.
- Main `cargo check --lib`: exactly one compilation error remains, missing `providers::login_process` in the previously incomplete OAuth module; no diagnostics in this change's production files. Independent production-provider tests remain 6/6 green.

## Fresh review and one fix pass
- Review found four Important issues: stale canonical windows after response-derived summaries; unrefreshed expired Gemini CLI credentials; synthesized reset/update timestamps; metadata not following nested/additional selected quota groups.
- RED reproduced: canonical cached 250 survived a real zero; future reset was shown as fetch time; nested two-hour percentage metadata disappeared. Gemini refresh tests failed before implementation.
- Fixed: extracted the existing pure snapshot model/mapper into `services/official_quota.rs` with compatibility re-exports, synchronized proxy response updates into canonical windows, and stopped repository timestamp cross-filling.
- Fixed: added provider-based Google installed-app refresh in `services/gemini_oauth.rs`; the shared authentication path dispatches by the saved DB provider under its existing refresh guard and after direct-mode ownership checks. CLI expiry_date is honored, rotated tokens are saved, and errors/Debug output redact credentials. Pool identity remains unchanged.
- Fixed: metadata and precise percent extraction now follow nested rate_limits, preferred windows, the selected additional Codex feature and spend-control groups; exhausted spend controls cannot be overridden by a positive individual percentage.
- Ruling: these extra pure modules are extracted to test actual production code independently of the pre-existing OAuth build blocker, not to fabricate a successful whole-project build. Repository timestamp assertions were updated to require true, independent provenance.
- GREEN after fixes: independent production-source native harness 15/15; quota display helper 7/7. Final frontend regression run and integration compile diagnostics recorded below when complete.
- Minor retained verification risk: no real signed-in OAuth/quota calls; Gemini quota oversized-body and quota-error partial-result branches have not each received a dedicated regression (token-exchange errors are covered).

- Final native production-source harness: 15/15 passed, covering all four Important review corrections plus exhausted-spend-control protection. Integrated `cargo check --lib` still reports exactly the earlier missing OAuth login_process error, with no new errors in the changed production code.
- Timestamp projection no longer invents a fetch time from a reset, or a reset from a fetch; explicit equal timestamps are preserved. Old repository assertions expecting fabricated times were corrected.

## Final verification
- Final full frontend attempt: 93 suites passed / 2 failed; 968 tests passed / 1 failed. The changed account-list suite (255 tests) and quota display suite (7 tests) both passed: 262 related frontend regressions. The two failing suites remain ClientSetupScreen (duplicate declarations) and TrafficScreen (invalid-interval assertion, independently reproduced).
- Native production-source harness: 15 tests passed, 0 failed. Main cargo integration check still fails solely on the earlier missing OAuth providers::login_process implementation; this is not a full native test pass.
- Typecheck/build remain blocked by existing ClientSetup missing Gemini label and duplicate declarations. No commits, pushes, releases, or real-account OAuth/quota calls performed.
- All four Important review findings have RED-to-GREEN regressions and fixes; no knowingly unresolved Important issue in this bounded provider-quota change. Whole-project release readiness remains blocked as documented.
