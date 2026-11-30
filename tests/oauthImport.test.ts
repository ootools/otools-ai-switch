import { describe, expect, it } from "vitest";
import { appendOAuthCredentials } from "../src/lib/oauthImport";

describe("appendOAuthCredentials", () => {
  it("starts an array and preserves every prior entry", () => {
    const first = appendOAuthCredentials("", [{ type: "codex", access_token: "a" }]);
    const next = appendOAuthCredentials(first, [{ type: "claude", access_token: "b" }]);
    expect(JSON.parse(next)).toEqual([{ type: "codex", access_token: "a" }, { type: "claude", access_token: "b" }]);
  });
  it("accepts an existing object without replacing it", () => {
    expect(JSON.parse(appendOAuthCredentials('{"type":"gemini"}', [{ type: "codex" }]))).toHaveLength(2);
  });
  it.each(['broken', 'null', '1', '["not an object"]'])("rejects invalid draft %s without overwriting it", (text) => {
    expect(() => appendOAuthCredentials(text, [{ type: "claude" }])).toThrow();
  });
});
