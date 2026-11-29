# Middleware author docs and examples plan

> **For agentic workers:** Continue inline using the existing reviewed middleware contract. Do not expand into queued product work.

**Goal:** Finish the Chinese author-facing guide and four self-contained middleware examples from the interrupted task.

**Architecture:** Keep Markdown under `docs/plugins/` and runnable package fixtures under `examples/middleware/`; use Node's built-in test runner to check manifest/script compatibility and local documentation links. Do not add a documentation framework or runtime dependency.

**Tech Stack:** Markdown, JSON, JavaScript, Node.js `node:test` and `vm`.

**Spec:** `docs/superpowers/specs/2026-11-28-uniform-plugin-host-contract.md`; current public behavior also follows `docs/plugins/middleware-api.md` and `native/src/services/builtin_plugins/sdk.js`.

## Global Constraints

- Keep examples compatible with manifest `schema_version: 1` and middleware `api_version: 1`.
- Declare only hook/capability pairs that the host supports; request/response/recovery lanes remain distinct.
- Be precise about the trust boundary: host operations are capability-checked, but hook inputs may contain sensitive data; `onRequestHeaders` after auth can see credential header values. Treat installed code as trusted and warn authors not to log or exfiltrate values.
- Avoid adding a docs-site toolchain or production dependency.
- Preserve existing user changes; do not reset or rewrite the existing composition work.

## Review Focus

- Broken relative links between the index, guides, and example folders — test every local Markdown link.
- Manifest/script drift or undeclared hook capability — parse every example manifest and smoke its declared hooks.
- Stale host API names — verify examples against the checked-in SDK implementation and native action contract.
- Misleading recovery claims — document first-decision precedence and host terminal/budget limits.
- Sensitive-data exposure — accurately describe hook inputs and distinguish metadata-only host diagnostics from script-authored logs.

### Task 1: Fixture checks first

**Files:** Create `scripts/middleware-docs.test.mjs`; modify `package.json` to expose `test:middleware-docs`.

- [x] Add checks for six guide-page links, example directories/manifests, manifest identity, declared hook/capability pairs, JavaScript syntax, and runnable hook fixtures using the checked-in SDK.
- [x] Run `npm run test:middleware-docs` and confirm it fails because the remaining guides/examples are absent.

### Task 2: Complete example packages

**Files:** Create `examples/middleware/README.md` and packages `request-header/`, `response-transform/`, `retry-on-custom-error/`; update account-health README/package docs if needed.

- [x] Each package contains `plugin.json`, `middleware.js`, and a concise README with install and validation steps.
- [x] Keep `account-health` as the fourth existing example, and test all four.
- [x] Run example fixture checks and observe green.

### Task 3: Finish guide navigation and pages

**Files:** Create `docs/plugins/README.md`, `quickstart.md`, `package-format.md`, `hooks-and-stages.md`, `host-api.md`, `troubleshooting.md`; update `middleware-api.md` and stale middleware model comments as appropriate.

- [x] Link all six guide pages and four examples from the index.
- [x] Describe install, manifest, hooks, supported `host.*` methods/capabilities, diagnostics, conflict rules, and common failures from the actual implementation.
- [x] Verify all relative Markdown links with the fixture test.

### Task 4: Final verification

- [x] Run `npm run test:middleware-docs` and `npm run test:package`.
- [x] Inspect `git diff --check` and the final diff; report that no docs-site build exists instead of claiming one ran.
