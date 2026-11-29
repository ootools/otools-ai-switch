# Gemini gateway and client setup design

Approved direction: implement the recommended complete Gemini integration; Cursor means the IDE (user confirmation, 2026-11-29).

## Intent
Expose the existing unified model pool through Gemini's generateContent/streamGenerateContent interface and make supported clients genuinely configurable, without changing pool identity or creating client-only pools.

## Approaches
- Chosen: canonical Chat conversion for Gemini inbound, composed with existing Responses/Anthropic bridges; native Gemini passthrough preserves vendor fields. Reuse existing retry, authentication, model-mapping, accounting and config snapshots.
- Rejected: Gemini-only passthrough, since it cannot serve Gemini CLI from OpenAI/Anthropic accounts.
- Rejected: rewriting the protocol framework or changing pool identities, which would risk unrelated behavior.

## Gateway
- Recognize versioned Gemini model paths. The model in the resource path is authoritative and participates in precise account routing and alias mapping.
- Support JSON generation, SSE generation (streaming is determined by the method suffix), system instructions, text/images, function declarations/calls/results, generation config, finish reasons and usage metadata.
- Native Gemini requests retain unknown fields and thought signatures; cross-protocol conversion rejects unsupported input rather than silently dropping it.
- Gemini model listing uses Gemini resource names/methods; countTokens uses the existing local estimator, marked as estimated. Both retain local authentication and do not spend upstream requests.
- Keep local API keys out of upstream queries/headers; do not forward Gemini-only query flags to non-Gemini upstreams.
- Streaming transformations follow the existing buffered bridge architecture; native passthrough remains streaming. No claim of token-by-token translation for composed bridges.

## Clients
- Dedicated Gemini CLI adapter: write official `.gemini/.env` variables and `.gemini/settings.json` API-key authentication/model settings. Preserve unrelated entries, safely quote env values, refuse malformed files, snapshot each file and make the two writes one rollback-on-failure group.
- Show Gemini CLI and existing OpenCode/OpenClaw/Hermes clients on the unified setup page, with each client's actual adapter family. Keep existing target IDs for snapshots and preserve existing selection/defaults.
- Cursor IDE: a manual BYOK connection panel with copyable gateway URL, client-tagged key and selectable advertised model. Explicitly describe Settings > Models and remote-reachability restrictions. Do not claim automatic Cursor configuration or modify unsupported settings/internal databases.
- Existing adapters and native configuration structures remain authoritative. No dependency additions, version bumps, live user configuration edits, branch creation, or worktrees.

## Verification
Tests for path/model precedence, protocol composition, JSON/SSE tool round trips, malformed/unsupported inputs, model listing, count-token auth, secret/query stripping, Gemini multi-file failures/snapshots, unified client visibility/selection, and Cursor copy behavior. Run native tests, frontend suite and typecheck/build; report unrelated existing failures explicitly.
