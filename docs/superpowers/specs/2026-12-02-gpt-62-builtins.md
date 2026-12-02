# GPT-6.2 Built-in Model Defaults

## Approved design
Add `gpt-6.2-astra` and `gpt-6.2-sol` to the built-in Codex baseline model list. For both IDs, advertise exactly `low`, `medium`, `high`, `xhigh`, and `max` reasoning levels (no `ultra`), select the highest advertised level (`max`) by the existing catalog behavior, and default the Codex context window to decimal 1,000,000 tokens. Keep all existing model defaults unchanged.

## Architecture
The built-in model list is represented by both the Rust route-pool defaults and a Rust model-catalog fallback. Account summaries also mirror these defaults in the frontend. Reasoning levels and context windows are held in Rust catalog capability tables and mirrored in the TypeScript editor capability module. The shared JSON fixture and Rust/TypeScript tests verify these definitions remain aligned. The editable persisted baseline remains Codex-only; Gemini and Grok retain their existing per-platform catalog defaults and are not missing from subscription aggregation.

## Acceptance criteria
- The default Codex baseline list includes the two approved IDs.
- Rust and TypeScript both return the exact five-level ladder for each ID, and the catalog's selected default reasoning level is `max`.
- Rust and TypeScript both return context window `1_000_000` for each ID.
- The shared fixture contains both models' reasoning profiles and context windows.
- Existing baseline model values remain unchanged.
