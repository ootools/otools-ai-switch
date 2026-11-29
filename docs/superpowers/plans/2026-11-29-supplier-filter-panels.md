# Supplier Filter Panels Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [x]`) syntax for tracking.

**Goal:** Unify only the expanded supplier filter panels while preserving the existing toolbar and filter semantics.
**Architecture:** A scoped SupplierFilterMenu owns floating-panel position, dismissal and keyboard movement. SupplierFilterSelect preserves its display-only trigger rendering and supplies single-select options; AccountsScreen reuses the panel for its existing multi-select batch menu.
**Tech Stack:** React, TypeScript, existing MotionMenu/Lucide/UnoCSS, Vitest and Playwright.
**Spec:** docs/superpowers/specs/2026-11-29-supplier-filter-panels-design.md

## Global Constraints
- No change to trigger appearance/dimensions/position, filter semantics or other dropdowns.
- No dependencies, version bump, commit or release without a new request.
- Preserve unrelated working-tree content and the local .workbuddy directory.

## Review Focus
- Keyboard-only activation and cancellation: test arrows, Enter and Escape.
- Outside clicks or switching filters: test dismissal without stealing focus.
- Small viewport/low trigger placement: test horizontal clamping and upward flipping.
- Batch selection in a portal: integration-test persistent multi-selection.
- Static native trigger display: visually compare exact trigger geometry before and after.

## Task 1: Shared expanded panels
- [x] Add tests in tests/SupplierFilterSelect.test.tsx for custom listbox, selection, focus/dismissal, keyboard navigation and viewport clamping; observe failures against the native picker.
- [x] Create src/components/accounts/SupplierFilterMenu.tsx with shared surface/option classes and portal positioning/dismissal/keyboard navigation.
- [x] Modify SupplierFilterSelect.tsx to use the shared panel without changing visible trigger markup/styles.
- [x] Modify only the batch panel in AccountsScreen.tsx; remove its superseded outside-click listener and preserve existing filter callbacks.
- [x] Adapt CodexChannelsScreen/AccountsScreen tests from native selectOptions to user-visible listbox actions and add a batch portal regression.
- [x] Run focused suites, then all tests and production build.
- [x] Use isolated preview to compare trigger geometry and inspect open panels in light/dark themes and narrow viewports.
- [x] Review the scoped diff and record verification. Commit only on explicit request; the user subsequently requested a commit. No version bump or publication.

## Execution record
- Design approved by user: expanded option panels only.
- RED: original native picker failed 7/9 panel regression tests as expected; selected-option focus and type-ahead regressions each separately observed failing before fixes.
- GREEN: 11 component tests passed; supplier/Codex integration suites passed; final full suite 93 files / 982 tests passed. Production build/typecheck passed.
- Visual QA: compared with the actual v0.6.1 released bundle, not a recreated baseline. Exact type/provider/batch x/y/width/height unchanged at 390, 640, 1024 and 1440 px after responsive animations settled.
- Light/dark panels checked at 390/1024 px; no horizontal overflow or page errors. At 250px viewport height the provider list stayed within the viewport and keyboard End scrolled the final item into view.
- Evidence: temporary supplier-panels-qa-Lni7z4/report.json and its screenshots. Read-only independent review completed; its three important interaction findings are covered by the follow-up below. The initial implementation was already committed in 4111619 before this continuation.

## Final review follow-up (2026-11-29)
- Scope: keep the approved trigger styling/layout and all unrelated Gemini/install-advisory work unchanged. The user's subsequent “提交 / 继续” request authorizes a local follow-up commit, not a push or release.
- Final: fixed repeated single-select activation emitting an unnecessary change — `does not emit a change when the current option is activated` RED→GREEN; full suite 988/988.
- Final: fixed simultaneous panels on click-only activation — `closes the previous filter for click-only activation without pointer events` RED→GREEN; full suite 988/988.
- Final: fixed stale position after batch label/content changes without resetting keyboard focus — `repositions after anchor and content changes without resetting keyboard focus` RED→GREEN; full suite 988/988. Positioning and open-only initial focus now have separate lifecycles; equal coordinates do not queue another state change.
- Verification: all three new regressions first failed for the reviewed behavior; component suite 14/14, full frontend suite 93 files / 988 tests, and `pnpm build` passed. Existing ocrad.js externalization/eval and bundle-size build warnings remain unrelated to this change.
- Isolated production-preview QA rerun: exact trigger geometry still matches the v0.6.1 released bundle at 390/640/1024/1440 px; light/dark panels, narrow/short viewport clipping and scroll checks passed with zero page errors. Click-only switching and batch selection focus/position also passed in the real built UI at 390/600/620/640 px.
- Evidence: temporary `supplier-panels-qa-dfMDU6/report.json`, screenshots, `supplier-panels-review-interactions.log`, and `supplier-panels-review-tests.log`.
- Final: minor (deferred): the pre-existing keyboard-only “clear batch filters” action removes its focused button, so focus may leave the still-open menu. This is not introduced by the panel styling; it remains outside this final important-finding fix pass.
