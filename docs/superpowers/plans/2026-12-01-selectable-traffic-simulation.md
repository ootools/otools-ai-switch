# Selectable Traffic Simulation Implementation Plan

> **For agentic workers:** Execute inline using superpowers:executing-plans. Steps use checkbox syntax.

**Goal:** Select local simulation accounts and visually drain configurable balances at a configurable request rate.
**Architecture:** Deterministic integer-micro engine plus a dedicated React simulation hook and settings component; targeted integration into TrafficScreen.
**Tech Stack:** Existing React, TypeScript, Vitest, native SVG/CSS.
**Spec:** docs/superpowers/specs/2026-12-01-selectable-traffic-simulation-design.md

## Global Constraints
Local-only, no persistence or gateway/account writes. Keep live/replay intact. Follow existing styling. No dependencies, branch, commit or publishing.

## Review Focus
- In-flight reservations must prevent concurrent overdrafts and produce the exact final partial charge.
- Empty selections and invalid inputs cannot start a run.
- Stop/restart/replay/unmount must not leak stale charges or intervals.
- Hidden tabs pause without catch-up; changing rate must not reset balances.
- Exhausted or overflow-selected accounts remain discoverable, with reduced-motion and dark-mode support.

### Task 1: Deterministic engine
Files: src/lib/trafficSimulation.ts; tests/lib/trafficSimulation.test.ts.
- [x] Write failing tests for selected routing, arrival charges, precision, reservations, concurrency, input validation, rates and bounded effects.
- [x] Verify RED; implement engine with immutable integer-micro state; verify GREEN.

### Task 2: Controls and integration
Files: src/lib/useTrafficSimulation.ts; src/components/traffic/TrafficSimulationSettings.tsx; src/screens/TrafficScreen.tsx; src/screens/TrafficScreen.css; src/lib/i18n.tsx; tests/TrafficScreen.test.tsx.
- [x] Write failing component tests and update frame-only assumptions to request lifecycle behavior.
- [x] Verify RED; integrate controls, request amount movement, balance changes and zero-state styling.
- [x] Verify focused tests, hidden-tab pause, rate changes, reset and mode cleanup.

### Task 3: Final verification
- [x] Full frontend suite, typecheck/build, diff review and compact/desktop visual validation.
- [x] Independent final review; fix important findings with regression tests.
- [x] Record results and report remaining limitations without committing or publishing.

## Execution ledger
- Initial inspection: existing simulator only changes anonymous routes every 1800ms; live charge popups and balance badges can be reused. Only pre-existing untracked directory is .workbuddy/; leave it untouched.

- Task 1: engine tests RED (missing implementation) → GREEN, 8/8. Arrival cost is reserved before settlement; independent test accounts for concurrency limits.
- Task 2: six new UI lifecycle tests verified RED before implementation; existing frame-only assertions updated to discrete request arrivals.

- Final independent review: one Important (fractional-rate HTML step mismatch), two findings initially labeled Minor (cross-path reverse interpolation; high-rate popup truncation). Re-graded both motion findings as Important: request/charge animation is the central requested deliverable, so backward motion and disappearing charge feedback compromise the feature rather than optional polish. All three regression tests reproduced RED before the single fix pass.
- Visual regression: actual rendered final partial-charge popup exceeded the board top. Browser geometry assertion reproduced RED; moving simulation-only popups to bounded lanes beside the account produced GREEN without changing live/replay effects.

- Task 2: complete, final focused regression tests 46/46 across engine, screen and packet motion.
- Task 3: complete, `npm run test:run` passed 1062/1062 in 98 files; `npm run build` passed (includes TypeScript checking). Existing OCR/asm.js, test act warnings and large-chunk warnings remain outside this change.
- Final browser QA passed: actual 999 -> 0 depletion, matching final partial charge, popup bounds, stop cleanup, dark theme, 900x600 / 900x480 / 703x600 without horizontal overflow, reduced-motion hides moving packets.
- Final review fix pass: fractional-rate native validation, packet segment lifecycle, and all charge-effect lifetimes each RED -> GREEN; complete suite remains green. No deferred findings. No commits, pushes, package installation or publishing performed.


## Follow-up: randomized request amount range
- User correction: replace the fixed amount with minimum/maximum settings; independently sample whole cents per dispatched request, preserving the sampled value through flight, charge and settlement. Clamp only the final request to available funds.
- Default range: USD 10–99. Both endpoints are inclusive, individually use existing monetary limits, and require minimum <= maximum. Equal endpoints remain valid for a degenerate range.
- Use a per-run random seed and deterministic PRNG state so React state updates cannot resample an existing request. No new dependencies or real-data writes.
- [x] Add engine/UI failing tests for range, cent endpoints, validation, stable amounts and final clipping.
- [x] Implement settings/hook/engine/localized labels and scoped dialog layout.
- [x] Run focused/full frontend tests, build and inspect the changed dialog.

- Range follow-up completed: watched new tests fail before implementation; focused 52/52 and full suite 1068/1068 (98 files); production build passed. Inspected the new two-endpoint dialog and observed distinct random packet amounts with zero/red depletion, dark/reduced-motion behavior and compact layouts passing. No real-data writes, commits or publication.

## Follow-up: optional amount-driven simulation audio
Approved by user: implement the proposed four-style local synthesis design.
Architecture: standalone Web Audio controller + arrival-observing React hook; hook owned by existing simulation hook for explicit start/reset/stop lifecycle. Shared controls reused in settings and inline toolbar. Engine/reducers remain pure.
Files: new src/lib/trafficSimulationAudio.ts, src/lib/useTrafficSimulationAudio.ts, src/components/traffic/TrafficSimulationSoundControls.tsx; scoped modifications to simulation hook/settings/screen/CSS/i18n. Tests in tests/lib/trafficSimulationAudio.test.ts, tests/useTrafficSimulationAudio.test.tsx, tests/TrafficSimulationSoundControls.test.tsx and existing screen tests.
Constraints: work on current branch; no commits, package installation, agents, real data writes or publication.
Review focus: async resume after mute/unmount; StrictMode reactivation; reused request IDs on reset; enabling during retained effects; burst voices; zero-width ranges and clipped final amounts; narrow/dark dialog.
- [x] Task A: controller tests RED, implement normalization/four synth styles/gesture resume/throttle/voice cleanup, tests GREEN.
- [x] Task B: arrival hook and UI tests RED, implement lifecycle/configuration/localized controls and integration, tests GREEN.
- [x] Task C: focused/full tests, build, diff review and browser visual/audio-render verification; record results.
Expected A/B: added tests reproduce missing feature first, then all focused tests pass. Expected C: full suite/build pass; browser shows working controls, bounded layout, audible nonzero distinct synthesized samples (not subjective listening claims).
Execution ledger:
- Pre-flight A->B: controller consumes style and normalized actual USD amount; hook converts charge micros to USD. B->screen: one shared page-local controller, stable settings identity distinguishes runs; explicit lifecycle methods stop immediately.
- Ruling: execute locally without skill helper commits/worktrees/subagents, preserving existing uncommitted feature work and user restrictions.

- Audio Task A: 6 controller tests verified RED -> GREEN; profiles normalize actual charges, default allocation stays lazy, four-voice/90ms caps, stop/dispose and deferred resume tested.
- Audio Task B: 11 hook/control tests plus screen integration verified RED -> GREEN; focused suite 70/70 and typecheck passed. Start/reset explicitly preserve gesture-bound unlock while invalidating pending previews; run settings identity safely distinguishes reused request IDs.
- Debugging: HTML output introduced a second implicit status region; replaced visual volume text with an aria-hidden span (the native slider exposes its numeric value). Compatible Vitest matcher used; no production behavior loosened to satisfy tests.
- Visual review: browser regression assertions reproduced an invisible range track, accidentally clipped inline percentage, and a narrow dark-dialog select (49px vs 81px text requirement). Scoped CSS fixes restored visible track/value and let the preview wrap rather than truncate the selected style; all assertions now pass.
- Browser verification: actual trusted enable/preview gestures produced a running native AudioContext for all four styles; 8 real OfflineAudioContext renders were finite, nonzero and unclipped (peak <= 0.055 at default volume). Large motorcycle had 104 vs 15 measured zero crossings over the render window. These are objective signal checks, not subjective listening.
- Local review: async cancellation on mute/stop/background/unmount, StrictMode, retained-charge deduplication, run reset identity, disabled allocation, zero-width range and clipped last payments covered. No new dependencies or real data writes.
- Audio Task C complete: after the final visual fixes, full frontend suite passed 1086/1086 in 101 files (142.52s); production build passed including TypeScript. git diff --check passed. Existing OCR/asm.js, React act and large-chunk warnings remain unchanged. Original and audio browser regression scripts both passed; preview server stopped. No commits/pushes/installs/publication.
