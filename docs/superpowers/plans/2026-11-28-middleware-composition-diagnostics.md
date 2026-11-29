# Middleware composition, diagnostics and response grouping

User direction: continue maturity work; failure handling belongs under a response-oriented user entry.

## Design
- Two UI tabs: request processing; responses and exceptions. The latter contains response-content transforms and failure recovery as sections, with independent existing processing controls. Stored request/response/recovery lanes remain compatible. Connection failure still uses onFailure without a fake response.
- Deterministic composition: transforms and field patches in order; last field write wins. Recovery control takes first eligible action; later proposals are logged ignored. Health settlement takes one first account.failure plan, avoiding field-by-field hybrid plans. Policy patches remain ordered, later fields override, with overwrite diagnostics.
- Recovery list can be reordered and shows this precedence rule. Phase/terminal/host-budget restrictions remain final authority.
- Bounded diagnostics show hook/phase, duration, outcome, action names, selected/ignored/conflicting proposals, errors without raw request bodies/headers/secrets. Runtime-wide ring (256) is labeled clearly; user may filter by currently installed plugin IDs.
- Local reproducible stress checks for concurrent state increments + duplicate delivery and conflicting hooks. No claim of hours-long production soak testing or arbitrary untrusted-plugin ecosystem certification.

## Plan (inline executing-plans/TDD)
- [x] A. Two-tab UI and independent response/recovery sections; keyboard, persistence and reordering tests.
- [x] B. Composition tests first; deterministic recovery/health plans and policy conflict diagnostics.
- [x] C. Native structured diagnostics and generic panel with filters/manual refresh; verify real backend shape and privacy.
- [x] D. Bounded concurrent fault tests, SDK compatibility documentation, full suites/typecheck/build and final review.


## Verification and delivery

- Native full suite: 2181 passed, 0 failed, 6 ignored (`artifacts/composition-final-native.log`). A subsequent fixed diagnostic error-category clarification passed its isolated-script regression (`artifacts/composition-rejection.log`).
- Frontend full suite: 91 files / 947 passed (`artifacts/composition-final-frontend.log`). TypeScript and Vite build passed (`artifacts/composition-types.log`, `artifacts/composition-build.log`); existing OCR/eval and bundle warnings remain.
- Five composition regression tests: first complete health plan; recovery reorder priority; 128 concurrent deliveries of 64 unique events yield exactly 64 increments/receipts; 16 duplicate multi-plugin account sequences preserve conflict attribution; 300 header no-ops aggregate without erasing prior error or including a secret header value.
- Independent review found empty header patches misclassified, account.success/null writes missing or inaccurate in conflict tracking, and duplicate delivery splitting ownership. Each was corrected and covered before final native run.
- Browser fixture with real React editor: exactly two tabs; response/recovery sections and defaults visible; 341px editor width equals scrollWidth, no visible overflow.
- Existing serialized lanes and their independent bypass controls retained. UI grouping does not pretend connection errors have an HTTP response.
- Diagnostics ring is global runtime scope, clearly labeled; auto-refresh disabled, script-authored logs hidden by default; high-frequency stream/no-op entries aggregated.
- No live upstream load or hours-long soak performed. No commit, release, or change to the published v0.5.0 package in this task.
