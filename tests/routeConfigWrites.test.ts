import { beforeEach, describe, expect, it, vi } from "vitest";

const { call } = vi.hoisted(() => ({ call: vi.fn() }));
vi.mock("../src/lib/transport", () => ({
  getTransport: () => ({ call }),
}));

import { routeConfigWriteIsStale, writeRouteProxyConfigs } from "../src/lib/api/client";

describe("Codex default-model route-config command arguments", () => {
  beforeEach(() => call.mockReset().mockResolvedValue(false));

  it("serializes the optional default model in a config write command", async () => {
    await writeRouteProxyConfigs(
      "http://127.0.0.1:43111",
      "codex",
      ["codex"],
      "gpt-codex-b",
    );

    expect(call).toHaveBeenCalledWith("write_route_proxy_configs", {
      baseUrl: "http://127.0.0.1:43111",
      platform: "codex",
      clientKeys: ["codex"],
      codexDefaultModel: "gpt-codex-b",
    });
  });

  it("serializes the same default model in stale-check commands", async () => {
    await routeConfigWriteIsStale(
      "http://127.0.0.1:43111",
      "codex",
      ["codex"],
      "gpt-codex-b",
    );

    expect(call).toHaveBeenCalledWith("route_config_write_is_stale", {
      baseUrl: "http://127.0.0.1:43111",
      platform: "codex",
      clientKeys: ["codex"],
      codexDefaultModel: "gpt-codex-b",
    });
  });
});
