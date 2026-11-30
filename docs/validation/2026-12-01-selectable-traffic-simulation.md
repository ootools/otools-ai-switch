# Selectable local traffic simulation validation

## Implemented
- Simulation settings dialog with account checkboxes, select/clear all, starting USD balance, request amount and fractional global request rate.
- Local immutable integer-micro accounting with in-flight reservations and concurrency limits; arrival deducts the matching amount and shows a minus-amount popup.
- Moving amount packets traverse client -> gateway -> account; gateway segment changes do not reverse-interpolate.
- Final partial request spends only the remaining balance. Exhausted accounts become red and stop receiving requests; selected rows remain visible/stably ordered.
- Inline rate changes preserve balances. Reset restarts the selected run; stop restores the newest real data. Hidden documents pause, and mode changes/unmount release local timers.
- No native/API/account/history/usage writes or simulation persistence.

## Automated
- Engine + TrafficScreen + packet regression: 46/46.
- Complete frontend suite: 1062/1062 tests, 98 files.
- `npm run build`: passed, including TypeScript checking.
- `git diff --check`: passed. Existing OCR dependency/asm.js and large bundle warnings remain; unrelated existing suites also print act warnings.

## Browser QA
Local-only fake host fixture: artifacts/traffic-gui/index.html. No real accounts or upstream requests used.
- One selected account starts at 999 USD; 99 USD/request, 10 requests/s. Verified animated amounts, matching deductions, final -9 USD and red 0 USD.
- Actual popup bounding boxes remain inside the board, including the final partial charge.
- Verified reset, stop cleanup, dark theme and reduced-motion behavior.
- 900x600, 900x480 and 703x600: no document, toolbar, simulation controls or topology horizontal overflow. Smaller boards expose native overflow dialogs rather than clipping node lists.
- Local screenshots and machine-readable report: artifacts/traffic-simulation-*.png and artifacts/traffic-simulation-visual.json (ignored test artifacts).

No branch, commit, push, publication or installation performed. Pre-existing .workbuddy/ left untouched.


## Follow-up: per-request random amount range
- Replaced the single fixed amount with minimum/maximum inputs, default USD 10–99. Inclusive cent sampling, minimum <= maximum validation; equal endpoints are valid for repeatable fixed-range demos.
- Sample only on dispatch and carry the same amount through motion, popup and settlement. Seeded local PRNG state prevents resampling on React updater re-evaluation; final partial requests can be below the configured minimum to reach zero exactly.
- New regressions cover both cent endpoints, varied samples within bounds, deterministic updates, exact in-flight/charge/balance agreement, invalid ranges and final clipping.
- Focused 52/52; full frontend 1068/1068 in 98 files; production build passed. Existing dependency/test warnings unchanged.
- Browser inspection confirmed the new dialog layout and distinct packet amounts (e.g. 35.70 / 90.26 / 31.67 USD), eventual red zero, and no horizontal overflow at the previously checked compact sizes.

## Follow-up: optional amount-driven funny sounds
- Added page-local sound enable, style, volume and preview controls to both simulation settings and the running toolbar. Default off, motorcycle style, 20% volume. Four styles: motorcycle rev, rubber duck, jingling coins and spring boing.
- Actual arrived charge (converted from micros) is normalized against the configured amount range, controlling pitch/timbre/pulse count. Equal endpoints use midpoint intensity; a final clipped charge clamps to low intensity.
- Audio is synthesized locally using native Web Audio nodes. Context activation is gesture-bound; no audio files, requests, dependencies, persisted settings or real traffic changes.
- At most four simultaneous voices and one trigger per 90ms; excess effects are dropped rather than queued. Mute/stop/reset/replay/background/unmount stop active voices. Async preview completion cannot restart cancelled audio.
- Unit/component coverage: 18 added tests; focused 70/70. Covers default-off allocation, normalization, distinct profiles, burst/polyphony limits, explicit unlock, unsupported/blocked context, async cancellation, StrictMode, retained-effect deduplication, reused run IDs, volume/style/preview and screen lifecycle integration.
- Real Chromium: all four styles preview after trusted user gestures using one running AudioContext; selected simulation drains 999 to red zero, and stop produces no further oscillator starts. Dark dialog and 900x600 / 900x480 / 703x600 layouts checked without horizontal overflow. Original reduced-motion/packet/popup lifecycle browser regression also passes.
- Native OfflineAudioContext rendered both low/high intensity for all four styles: finite, nonzero, unclipped samples (default-volume peaks 0.0098–0.0545). Motorcycle high-intensity render measured 104 versus 15 low-intensity zero crossings, consistent with the higher-rev setting.
- Visual regression assertions caught and fixed a hidden inline volume percentage, invisible slider track and truncated narrow-dialog style selector. Screenshots inspected after correction; objective browser checks passed again.
- Artifacts: artifacts/traffic-simulation-audio-visual.py, artifacts/traffic-simulation-audio-visual.json, artifacts/traffic-simulation-audio-*.png (ignored local QA assets).
- Limitation: headless-browser scheduling/rendering verified, not subjective speaker listening or every native host WebView. Unsupported audio is localized and nonfatal, with preview available to retry.
- Final verification after visual fixes: complete frontend suite **1086/1086, 101 files**, `npm run build` (including TypeScript) and `git diff --check` passed. Existing OCR/asm.js, unrelated act and bundle-size warnings remain. Owned preview server stopped; no commits, pushes, dependency installation or publication.
