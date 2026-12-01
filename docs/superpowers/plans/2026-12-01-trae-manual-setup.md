# Trae manual setup entry — implementation plan

> Inline implementation; one frontend task.

**Goal:** Add Trae IDE to the agent list as a manual-only option; selecting it opens a clear warning and a path to copyable gateway parameters, without invoking automatic config writes.

**Architecture:** Keep the automatic client list sourced from native adapters. Render Trae as a separate manual-only row in that list; its checkbox is an entry point to an accessible dialog, not a writable selection. Reuse the existing endpoint/key rows and model-list query for a dedicated Trae guide. No backend adapter, private Trae API, or local database edits.

**Tech Stack:** React, TypeScript, Tailwind, Vitest, Testing Library.

**Spec:** User request, 2026-12-01: “智能体页面加TRAE，同时勾选的话弹窗提示用户无法自动配置需要手动”.

## Constraints and review focus

- Trae never enters the bulk-write request, selected count, or configured status.
- The checkbox interaction always explains that the user must save a custom model in Trae.
- The dialog's guide action opens the manual parameter section and shows a selectable gateway model alongside copyable URL/key values.
- Escape/backdrop/close dismiss the dialog; interactive elements remain keyboard accessible.

## Task 1: Manual-only Trae setup entry

**Files:** `src/screens/ClientSetupScreen.tsx`, `src/lib/agentClients.ts`, `src/components/brand/AgentBrandMark.tsx`, `tests/ClientSetupScreen.test.tsx`, `tests/AgentLogo.test.tsx`.

- [x] Add a failing UI test for the visible Trae checkbox, warning dialog, unchecked/manual-only state, opening manual parameters, and zero write calls. Add an offline monogram accessibility assertion.
- [x] Run only those tests and confirm they fail for the missing Trae row/mark.
- [x] Implement the standalone manual row, modal, and copyable endpoint/key/model guidance without changing backend client registration.
- [x] Run targeted UI tests (93 passed), full frontend suite (101 files / 1093 tests passed), production build, and `git diff --check`.
