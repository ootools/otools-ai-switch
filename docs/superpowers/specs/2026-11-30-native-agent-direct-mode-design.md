# Native agent direct-mode design

## Intent
Make direct mode follow the credential instead of assuming only Codex and Claude. Official credentials are written only to their matching native agent; API credentials may be written to every registered client adapter that natively speaks the account's upstream API dialect. Direct mode remains an explicit, reversible, one-account-per-client setting and bypasses the local gateway.

## Credential and client matching
- Detect credential kind from `RouteCredential.kind`; never infer official identity from its endpoint or model name.
- Official provider mapping is explicit: `openai → Codex CLI`, `claude → Claude Code`, `gemini → Gemini CLI`, `grok → Grok`. An unknown or unsupported provider yields no target and writes nothing.
- API targets come from `TargetAdapterRegistry`, filtered by the account's `interface_format` and the adapter's request dialect: `openai-responses → Codex-family adapters`, `anthropic → Claude-family adapters`, `gemini → Gemini CLI`, and `openai → OpenAI Chat-compatible Grok/OpenCode/OpenClaw/Hermes adapters`. Deduplicate multiple target rows for one app and exclude companion-file adapters from selection.
- A selected target is revalidated on the backend against the current credential before any write. Incompatible dialects and unsupported auth shapes fail before touching files.

## Direct configuration
- API targets receive only the account's upstream URL and API key through their native config adapter; model catalogs use concrete upstream model IDs, not gateway aliases. Existing adapter rendering is reused so unrelated user settings remain intact.
- Claude API direct mode writes the same per-account manually configured Claude role-slot mappings used by Claude route setup, resolving each alias to its upstream `to` model. It also uses the account's mapped subagent/fallback values where configured. It must not write proxy aliases as upstream IDs. Official Claude keeps the native OAuth path and does not synthesize API model slots.
- Official accounts inject their imported native credentials into the corresponding client's auth store. Gemini's settings plus `.env` companion and other multi-file clients are written as a single rollback-capable group.
- Client direct-mode status stores only account/client metadata and hashes. Credentials and auth-file contents never appear in public status.

## Preservation and recovery
- Preserve existing auth/config backups, conflict checks, restart messaging, and one direct account per app. Route-mode writes for the selected app restore the native auth baseline and then render the latest gateway config through the same adapter group.
- Unsupported accounts, missing keys/models, malformed configs, environment conflicts, and filesystem/database failures leave all client files and direct-mode bindings unchanged.
- Keep existing user edits and concurrent Gemini/OAuth work untouched. No new dependency and no commit/publish as part of this task.

## Verification
Cover official-provider mapping, API-dialect target lists, target revalidation, API-key/base-URL writes, Claude upstream slot mappings, Gemini companion rollback, official auth preservation, route restoration, no-secret status, and frontend target selection. Run feature-focused native tests where the current unrelated OAuth worktree compile failure permits, the AccountsScreen tests, then frontend typecheck/build.
