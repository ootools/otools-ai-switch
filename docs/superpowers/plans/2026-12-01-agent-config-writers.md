# Additional agent configuration writers — 2026-12-01

## Design
Reuse TargetAdapter, existing config inspection/snapshots/rollback and per-client gateway key suffixes. Do not add pool platforms: Pi, Kimi Code and MiniMax Agent are third-party clients of the unified Codex pool using Chat Completions. Keep unrelated configuration and reject malformed input. Grok remains a separate existing target; inspect its actual config contract before changing legacy behavior.

Targets:
- Pi: ~/.pi/agent/models.json, providers.ai-switch, openai-completions, explicit API key/authHeader and per-model limits. Honor absolute PI_CODING_AGENT_DIR.
- Kimi Code: ~/.kimi/config.toml, providers.ai-switch type openai_legacy, models managed under an ai-switch-prefixed ID, default_model. Preserve TOML comments. When only legacy config.json exists, update JSON rather than shadowing it with a new TOML document.
- MiniMax Mini-Agent: ~/.mini-agent/config/config.yaml, api_base / api_key / provider=openai / model. Preserve unrelated settings.
- AGY / Kiro / Trae: do not invent configuration writers or edit opaque application databases. Document support boundaries and provide explicit manual-setup guidance where supported.

References checked: upstream badlogic/pi-mono packages/coding-agent/docs/models-configuration.md; MoonshotAI/kimi-cli docs/en/configuration/{config-files,providers}.md; MiniMax-AI/Mini-Agent mini_agent/config/config-example.yaml; superagent-ai/grok-cli README and src/utils/settings.ts; Antigravity settings documentation. Sources fetched during implementation; avoid assuming vendor internal state is stable.

## Implementation plan (inline)
1. RED registry test for the three new clients. Add adapter tests covering schema, metadata, preserving existing sections, invalid inputs, idempotency, paths and managed inspection. Observe failures before implementing.
2. Implement and register Pi, Kimi Code and MiniMax writers. Use the existing gateway model catalog and key suffix machinery. Test direct-mode compatibility and route config service snapshots.
3. Add client labels, display protocol and setup integration tests, plus user-facing supported-client documentation. Record limitations for AGY, Kiro and Trae without claiming writes.
4. Run all native and frontend tests and typecheck/build; record pre-existing or environment-related failures separately. Review diff; do not commit, publish, or modify live user configs.

## Execution ledger
- Registry RED: new expected client list failed as expected (3 missing clients), 2026-12-01.
- Existing workspace change: untracked .workbuddy/; leave untouched.

- Scope correction: Antigravity CLI official settings/schema and install docs now explicitly support Gemini API-key mode and custom endpoints. Added AGY settings + a grouped child-process launcher; the CLI ignores .env and its settings schema does not accept keys. UI/README explicitly require this launcher; no global environment mutation.
- Grok's current repository entry is retained, not replaced with the incompatible community grok-dev config schema.
- RED/GREEN: provider-config tests, native service test (missing target rows exposed by RED, added targets), UI accessible labels and explicit unsupported-client guidance. Added semantic YAML patch verification to preserve unrelated comments.

- 2026-12-01 continuation, direct-mode RED: both new Chat-only regression tests failed because Responses accounts were accepted by Pi. Root cause: target selection treated pool identity as the API dialect.
- Ruling: give adapters an explicit direct API dialect, with the existing platform mapping as the default; override only the three new Chat clients. Preserve established target ordering and official-login restrictions; filter before any writes. This avoids service-level lists of client names.

- Direct-mode GREEN: 36/36 focused direct-mode tests passed; the two new Chat-only regressions independently pass and verify rejection happens before file writes.
- Final verification: `pnpm test:run` — 101 files / 1092 tests passed after removing the temporary baseline archive so test discovery was clean. `pnpm build` passed (existing bundle-size warning). `cargo test --manifest-path native/Cargo.toml --lib -- --test-threads=1` — 2322 passed, 7 ignored. Parallel native test execution showed fixture/global-state interference; every additionally failing test passed individually and the serialized complete suite passed. Baseline parallel HEAD also failed the same two route-proxy tests; no release claim is made from that run.
- Final scope: Pi, Kimi Code, MiniMax Mini-Agent, and AGY gained config writers; Grok remains on its existing writer. Trae IDE and Kiro remain documented manual/not-automatically-written targets because no stable, verified file writer was established. No live client config was modified; no commit or publish was requested.
