# Supplier filter option panels

## Approved scope
The user chose **only change expanded option panels** on 2026-11-29. Keep the existing type/provider/batch trigger appearance, dimensions, labels and toolbar placement. Keep filtering, persistence, paging, single-selection type/provider semantics and batch/account multi-selection unchanged. Do not publish or bump versions as part of this styling change.

## Approaches
- Chosen: replace OS-native option pickers with a shared in-app floating panel and use the same surface for the existing batch menu. This makes expanded states consistent without redesigning the toolbar.
- Rejected for this task: restyle both triggers and panels; the user explicitly excluded trigger changes.
- Rejected: styling native `option` elements; OS menus cannot reliably share the app theme.

## Design and behavior
- White/themed dark surface, subtle stone border/shadow, 12px corner radius and 4px inner inset. Options use 12px text, 32px minimum row height, quiet hover/focus state and an emerald selected check.
- Preserve trigger rendering with a display-only native select and an accessible transparent combobox hit target; the native select is hidden from assistive technology and keyboard input. This retains the original intrinsic sizing, typography and control treatment exactly.
- Share the panel surface and row treatment across type, provider and batch. No new dependencies, icon system, fonts or global styles.
- Render panels in a body portal above the toolbar/list. Anchor them to the trigger, constrain to viewport margins, flip upward when needed and scroll long lists internally.
- Click outside/Escape closes; Escape restores the trigger. Arrow keys and Home/End navigate; Enter/Space activate. Single-select commits and closes; batch selections stay open. Opening a different filter closes the previous one. Tab leaves the panel without trapping focus.

## Verification
Component regression tests, unchanged supplier query tests adapted to the custom listbox, batch multi-select coverage, full frontend tests/typecheck/build, and actual isolated-preview screenshots at desktop/narrow widths in both themes. Compare trigger geometry with the pre-change production build.