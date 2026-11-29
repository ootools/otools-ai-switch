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
- [ ] Use isolated preview to compare trigger geometry and inspect open panels in light/dark themes and narrow viewports.
- [ ] Review the scoped diff and record verification. Leave changes uncommitted/unpublished.

## Execution record
- Design approved by user: expanded option panels only.
- RED: original native picker failed 7/9 panel regression tests as expected; selected-option focus and type-ahead regressions each separately observed failing before fixes.
- GREEN: 11 component tests passed; supplier/Codex integration suites passed; final full suite 93 files / 982 tests passed. Production build/typecheck passed.
- Visual QA: compared with the actual v0.6.1 released bundle, not a recreated baseline. Exact type/provider/batch x/y/width/height unchanged at 390, 640, 1024 and 1440 px after responsive animations settled.
- Light/dark panels checked at 390/1024 px; no horizontal overflow or page errors. At 250px viewport height the provider list stayed within the viewport and keyboard End scrolled the final item into view.
- Evidence: temporary supplier-panels-qa-Lni7z4/report.json and its screenshots. One read-only independent review is in progress; no version bump, commit or release.
