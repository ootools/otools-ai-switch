# Stream interruption recovery and diagnostics

User-approved scope: repair the observed missed stream error and make recovery decisions visible; no release or live installation changes.

## Design

- Add an exact-code default rule for `upstream_stream_read_error`, and narrowly match the two known stream-disconnect message variants. Keep explicit account/request verdicts (quota, permissions, moderation, context) terminal. Honor custom rules and existing stream recovery toggles and budgets.
- Reuse the existing `RouteProxyLiveLogEntry.notes` field and its UI display. Keep metadata-only recovery notes on the streamed completion, independently of truncated payload previews. Record why continuation is skipped, whether a continuation request starts/connects/fails, and whether continuation completes or exhausts its budget.
- Distinguish downstream abandonment / gateway cancellation from upstream interruption in notes. Do not infer which occurred from the generic missing-terminal error. Do not change accounting or invent successful completion events.
- Bound diagnostics; never include prompts, response content, keys, URLs, or arbitrary upstream errors in the new notes.

## Verification

Replay a sanitized shape of the observed HTTP 200 `response.failed` / `upstream_stream_read_error` through a local scripted upstream. Assert it recovers into the original response, hides the failed event only on success, and preserves the original error on failed recovery. Check disabled recovery, quota/permissions/moderation/context, prelude-only EOF, budgets, HTTP/send/empty-stream failure, and client/gateway interruption diagnostics. Existing middleware and continuation tests must still pass.
