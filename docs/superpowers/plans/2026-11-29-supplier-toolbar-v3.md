# Supplier header v3 implementation recovery

## Approved design and gap
The approved compact v3 design is recorded in `.workbuddy/memory/2026-11-28.md`; this file records the implementation contract without including local session data. Version 0.6.0 shipped keyword search and floating notices but retained the old nested toolbar and separate source/batch filter row. The installed bundle matches the release, so this is an omitted implementation, not an installation/cache diagnosis.

## Scope
- One compact header: conditions on the left, actions on the right.
- Conditions: mutually exclusive type (general/image/video/audio/vector; no All), provider (All allowed), batch/account (All allowed; existing multi-selection semantics retained).
- Actions: animated search, refresh, More; separator; a single dark primary Add button with visible text.
- Provider and batch controls use the same quiet surface and sizing as type. Remove nested rounded toolbar shells and the redundant sticky filter row.
- Preserve provider queries, batch/account filtering, paging resets, modality persistence, list/card preferences, quota/balance commands, floating notifications, and vector/media behavior. Narrow windows may wrap rather than clip.

## Execution and verification
1. Add regression assertions against real supplier UI for consolidated groups, filters outside the list scroller, action order, and filter query semantics. Update modality tests to the approved dropdown contract. Observe failures before implementation.
2. Add a small shared filter-select component; replace modality tabs with the type dropdown. Consolidate existing account controls in the compact header, retaining handlers and menus.
3. Run focused suites and typecheck; fix only regressions caused by this change. Run all frontend tests and production build.
4. Render the actual application in an isolated local preview at desktop, compact, and narrow widths. Verify dropdowns, expanded search, menus, dark theme, and scrolling. Do not modify or restart the user's installed apps.
5. Review the final diff and report implementation and release status separately. Do not claim the existing 0.6.0 assets contain this missing redesign.
