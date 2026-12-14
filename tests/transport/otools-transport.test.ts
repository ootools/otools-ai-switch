import { beforeEach, describe, expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getTransport } from "../../src/lib/transport";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

describe("OTools management transport", () => {
  beforeEach(() => vi.resetAllMocks());

  it("invokes the host without requiring Tauri globals at module load", async () => {
    vi.mocked(invoke).mockResolvedValue({ running: true, port: 29527 });
    await expect(getTransport().call("start_route_proxy", { port: 29527 })).resolves.toEqual({ running: true, port: 29527 });
    expect(invoke).toHaveBeenCalledWith("start_route_proxy", { port: 29527 });
  });

  it("requests the provider catalog including stored IDs", async () => {
    const { accountProviderCatalog } = await import("../../src/lib/api/client");
    const catalog = { revision: "v1", providers: [], warnings: [], stored_ids: ["missing:main"] };
    vi.mocked(invoke).mockResolvedValue({ ok: true, data: catalog });
    await expect(accountProviderCatalog()).resolves.toEqual(catalog);
    expect(vi.mocked(invoke).mock.calls[0][0]).toBe("account_provider_catalog");
  });

  it("binds provider review, run and cancellation to explicit host arguments", async () => {
    const api = await import("../../src/lib/api/client");
    const input = { credential_id: "one", feature_id: "wallet", request_id: "r1" };
    vi.mocked(invoke).mockResolvedValue({ ok: true, data: true });
    await api.accountProviderConsent("one", "wallet");
    await api.grantAccountProviderFeature("one", "wallet", "rev");
    await api.runAccountProviderFeature(input);
    await api.cancelAccountProviderFeature("r1");
    await api.revokeAccountProviderFeature("one", "wallet");
    const args = { credentialId: "one", featureId: "wallet" };
    expect(vi.mocked(invoke).mock.calls).toEqual([
      ["account_provider_consent", args], ["account_provider_grant", { ...args, revision: "rev" }],
      ["account_provider_run", { input }], ["account_provider_cancel", { requestId: "r1" }],
      ["account_provider_revoke", args],
    ]);
  });

  it("matches only the account address and explicit selection", async () => {
    const { matchAccountProvider } = await import("../../src/lib/api/client");
    const input = { base_url: "https://relay.test/v1", manual: "custom" };
    vi.mocked(invoke).mockResolvedValue({ status: "manual", selected: "custom" });
    await expect(matchAccountProvider(input)).resolves.toMatchObject({ selected: "custom" });
    expect(invoke).toHaveBeenCalledWith("account_provider_match", { input });
  });

  it("sends only the reviewed provider draft alongside the credential input", async () => {
    const { previewAccountProvider, updateRouteCredential } = await import("../../src/lib/api/client");
    const draft = { provider: "demo:main", template_version: 1, credential_id: "one",
      selection: "manual" as const, base_url: "https://relay.test", changes: [] };
    vi.mocked(invoke).mockResolvedValue({ revision: "cat", base_revision: "row" });
    const preview = await previewAccountProvider(draft);
    expect(invoke).toHaveBeenCalledWith("account_provider_preview", { input: draft });
    const providerDraft = { ...draft, revision: preview.revision, base_revision: preview.base_revision };
    const input = { display_name: "New", email: null, status: "ok" as const, route_priority: 1, max_concurrency: 1,
      secret_payload_json: "{}", config_json: "{}", preview_json: "{}" };
    await updateRouteCredential("one", input, providerDraft);
    expect(invoke).toHaveBeenLastCalledWith("update_route_credential", { id: "one", input, providerDraft });
  });

  it("applies exactly one reviewed credential without its secret payload", async () => {
    const { applyAccountProvider } = await import("../../src/lib/api/client");
    const providerDraft = { provider: "demo:main", template_version: 1, credential_id: "one",
      selection: "auto" as const, base_url: "https://relay.test", changes: [], revision: "catalog", base_revision: "row" };
    vi.mocked(invoke).mockResolvedValue("one");
    await expect(applyAccountProvider(providerDraft)).resolves.toBe("one");
    expect(invoke).toHaveBeenCalledWith("account_provider_apply", { providerDraft });
  });

  it("routes plugin center reads and single-account toggles through the host", async () => {
    const { pluginAccountUsage, setBuiltinAccountPlugin, readPluginRegistry } = await import("../../src/lib/api/client");
    vi.mocked(invoke).mockResolvedValue([]);
    await pluginAccountUsage();
    expect(vi.mocked(invoke).mock.calls[0][0]).toBe("plugin_account_usage");
    const input = { id: "A", plugin_id: "builtin.request.compression", enabled: true, revision: "a1" };
    await setBuiltinAccountPlugin(input);
    expect(invoke).toHaveBeenLastCalledWith("set_builtin_account_plugin", { input });
    await readPluginRegistry("org/community");
    expect(invoke).toHaveBeenLastCalledWith("plugin_registry_read", { repository: "org/community" });
  });

  it("unwraps the native envelope when the host forwards it", async () => {
    vi.mocked(invoke).mockResolvedValue({ ok: true, data: [{ id: "account-1" }] });
    await expect(getTransport().call("list_route_credentials")).resolves.toEqual([{ id: "account-1" }]);
  });

  it("preserves an ordinary business result with an ok field", async () => {
    const result = { ok: true, count: 4 };
    vi.mocked(invoke).mockResolvedValue(result);
    await expect(getTransport().call("test_route_pool_model")).resolves.toEqual(result);
  });

  it.each([false, true])("preserves structured native errors (envelope=%s)", async (envelope) => {
    const error = { code: "proxy.port_in_use", message: "Port 29527 is in use", recoverable: true, details: "29527", operation_id: "op-1" };
    if (envelope) vi.mocked(invoke).mockResolvedValue({ ok: false, error });
    else vi.mocked(invoke).mockRejectedValue(error);
    await expect(getTransport().call("start_route_proxy")).rejects.toMatchObject({
      name: "ApiClientError", message: error.message, code: error.code, details: "29527", operationId: "op-1",
    });
  });

  it.each([
    ["mcp_scan_local", "mcp.config_invalid"],
    ["skills_list", "skills.read_only"],
    ["write_route_proxy_configs", "config.invalid_json"],
  ])("preserves serialized native errors wrapped by the host for %s", async (command, code) => {
    vi.mocked(invoke).mockImplementation(async () => {
      throw new Error(JSON.stringify({
        code,
        message: "The host configuration is invalid",
        details: "D:/host/config.json: expected an object",
        recoverable: false,
        operation_id: "op-host-42",
      }));
    });

    await expect(getTransport().call(command)).rejects.toMatchObject({
      name: "ApiClientError",
      message: "The host configuration is invalid",
      code,
      details: "D:/host/config.json: expected an object",
      recoverable: false,
      operationId: "op-host-42",
    });
  });

  it.each(["Host bridge disconnected", "{invalid JSON", "null", "42", "[]"])(
    "preserves the ordinary Error message %s",
    async (message) => {
      vi.mocked(invoke).mockImplementation(async () => {
        throw new Error(message);
      });

      await expect(getTransport().call("get_settings")).rejects.toMatchObject({
        name: "ApiClientError",
        message,
        code: "transport.error",
        details: null,
        recoverable: true,
        operationId: null,
      });
    },
  );

  it("delivers event payloads and releases the host subscription", async () => {
    let deliver: ((event: { event: string; id: number; payload: unknown }) => void) | undefined;
    const unlisten = vi.fn();
    vi.mocked(listen).mockImplementation(async (_topic, handler) => {
      deliver = handler;
      return unlisten;
    });
    const received: unknown[] = [];
    const dispose = await getTransport().subscribe("route-proxy-log", (payload) => received.push(payload));
    deliver?.({ event: "route-proxy-log", id: 1, payload: { status: 200 } });
    expect(received).toEqual([{ status: 200 }]);
    await dispose();
    expect(unlisten).toHaveBeenCalledOnce();
  });
});
