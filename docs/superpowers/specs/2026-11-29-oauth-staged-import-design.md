# OAuth staged import design

## Intent and approved scope
Batch names are optional. Separate OAuth import from bulk JSON/file import. Support real in-app Codex, Claude and Gemini authorization; each successful authorization appends a credential to an editable JSON array, without saving or closing. Save all collected entries through the existing official import pipeline.

## Approaches
Chosen: reuse the isolated official Codex CLI protocol, use the official Claude `setup-token` browser flow (long-lived access token, no refresh token), and implement Google's installed-app Gemini flow with PKCE and an ephemeral loopback callback. This avoids undocumented Anthropic client constants and changing existing CLI logins. Merely relocating the old file-reader is rejected because it is not OAuth. Immediate database import is rejected because it prevents review and unified saving.

## Boundaries and safety
Keep React/Rust architecture, unified account pool and existing file import formats. No new dependencies, no modifications to unrelated dirty Gemini routing files. Credentials stay in process/component memory until explicit save; no logs or persistent browser storage. Cancellation/unmount stops authorization and cleans temporary files/listeners. Failures leave previously collected entries intact. Only supported providers get OAuth buttons. Existing local login import is labeled separately and stages credentials rather than silently saving.

## UI
API account | OAuth import | Bulk import | Other clients. OAuth shows Codex browser/device, Claude browser (official CLI required), Gemini browser, optional batch label and editable credential JSON array. Bulk retains JSON/file selection with optional batch label. Disable save during authorization and prevent tab switching from losing a successful result. Empty label means no batch creation.

## Primary references inspected
- https://code.claude.com/docs/en/authentication.md (setup-token, does not save token)
- https://code.claude.com/docs/en/cli-reference.md
- https://github.com/google-gemini/gemini-cli/blob/main/packages/core/src/code_assist/oauth2.ts

User approved the proposed split/staging design and explicitly requested Claude/Gemini in-app authorization on 2026-11-29. CLI availability and lack of real signed-in authorization in automated tests must be reported honestly.
