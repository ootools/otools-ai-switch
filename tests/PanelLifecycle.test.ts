import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { waitFor } from "@testing-library/react";

vi.mock("@tauri-apps/api/core", async () => ({
  invoke: (...args: Parameters<typeof import("../vendor/otools-plugin-sdk/src/runtime").invoke>) => import("../vendor/otools-plugin-sdk/src/runtime").then((runtime) => runtime.invoke(...args)),
}));
vi.mock("@tauri-apps/api/event", async () => ({
  listen: (...args: Parameters<typeof import("../vendor/otools-plugin-sdk/src/runtime").listen>) => import("../vendor/otools-plugin-sdk/src/runtime").then((runtime) => runtime.listen(...args)),
}));

function deferred<T>() {
  let resolve!: (value: T) => void;
  const promise = new Promise<T>((done) => { resolve = done; });
  return { promise, resolve };
}

function hostFixture() {
  const hostInvoke = vi.fn(async (_command: string, _args?: unknown) => undefined);
  const nativeInvoke = vi.fn(async (_command: string) => undefined as unknown);
  const nativeUnlisten = vi.fn(async () => {});
  const listenNative = vi.fn(async () => nativeUnlisten);
  window.__OToolsEnv = { pluginUuid: "otools-ai-switch" };
  window.__TAURI_INTERNALS__ = { invoke: hostInvoke } as unknown as typeof window.__TAURI_INTERNALS__;
  window.otools = {
    getPluginUuid: () => "otools-ai-switch",
    invokeNative: nativeInvoke,
    invokeNativePlugin: (_uuid: string, command: string) => nativeInvoke(command),
    listenNative,
  } as unknown as typeof window.otools;
  return { hostInvoke, nativeInvoke, nativeUnlisten, listenNative };
}

function requestClose(token: string) {
  window.dispatchEvent(new CustomEvent("otools-tauri:otools:tab-before-close", {
    detail: { payload: { token } },
  }));
}

const testListeners: Array<[string, EventListenerOrEventListenerObject]> = [];
beforeEach(() => {
  vi.resetModules();
  const add = window.addEventListener.bind(window);
  vi.spyOn(window, "addEventListener").mockImplementation((type, listener, options) => {
    testListeners.push([type, listener]);
    add(type, listener, options);
  });
});
afterEach(() => {
  for (const [type, listener] of testListeners.splice(0)) window.removeEventListener(type, listener);
  vi.restoreAllMocks();
  delete window.otools;
  delete window.__OToolsEnv;
  delete window.__TAURI_INTERNALS__;
  Reflect.deleteProperty(window, "__TAURI_EVENT_PLUGIN_INTERNALS__");
});

describe("panel close lifecycle", () => {
  it("unmounts and waits for native event and live-log releases before acknowledging the host", async () => {
    const { hostInvoke, nativeInvoke, nativeUnlisten } = hostFixture();
    const eventReleased = deferred<void>();
    const logSubscribed = deferred<unknown>();
    const logReleased = deferred<unknown>();
    nativeUnlisten.mockImplementation(() => eventReleased.promise);
    nativeInvoke.mockImplementation(async (command) => {
      if (command === "subscribe_route_proxy_live_log") return logSubscribed.promise;
      if (command === "unsubscribe_route_proxy_live_log") return logReleased.promise;
      throw new Error(`Unexpected native command: ${command}`);
    });
    const lifecycle = await import("../src/lib/transport");
    const transport = lifecycle.getTransport();
    const releaseActivity = await transport.subscribe("route-credential-activity", () => {});
    void transport.call("subscribe_route_proxy_live_log", { platform: "codex" });
    const unmount = vi.fn(() => {
      void releaseActivity();
      void transport.call("unsubscribe_route_proxy_live_log");
    });
    await lifecycle.registerPanelCloseHook({ unmount });
    expect(hostInvoke).toHaveBeenCalledWith("register_tools_tab_close_hook", { enabled: true });

    requestClose("close-1");
    requestClose("close-1");
    await waitFor(() => expect(unmount).toHaveBeenCalledOnce());
    expect(nativeInvoke).not.toHaveBeenCalledWith("unsubscribe_route_proxy_live_log");
    expect(hostInvoke).not.toHaveBeenCalledWith("resolve_tools_tab_close_ack", { token: "close-1" });

    logSubscribed.resolve([]);
    await waitFor(() => expect(nativeInvoke).toHaveBeenCalledWith("unsubscribe_route_proxy_live_log"));
    eventReleased.resolve();
    expect(hostInvoke).not.toHaveBeenCalledWith("resolve_tools_tab_close_ack", { token: "close-1" });
    logReleased.resolve(undefined);
    await waitFor(() => expect(hostInvoke).toHaveBeenCalledWith("resolve_tools_tab_close_ack", { token: "close-1" }));
    expect(hostInvoke.mock.calls.filter(([command]) => command === "resolve_tools_tab_close_ack")).toHaveLength(1);
    expect(nativeUnlisten).toHaveBeenCalledOnce();
    expect(nativeInvoke.mock.calls.map(([command]) => command)).not.toContain("__otools_shutdown__");
    expect(nativeInvoke.mock.calls.map(([command]) => command)).toEqual([
      "subscribe_route_proxy_live_log", "unsubscribe_route_proxy_live_log",
    ]);
  });

  it("releases a native subscription that completes after panel cleanup starts", async () => {
    const { listenNative, nativeUnlisten, nativeInvoke } = hostFixture();
    const subscribed = deferred<typeof nativeUnlisten>();
    listenNative.mockImplementation(() => subscribed.promise);
    const lifecycle = await import("../src/lib/transport");
    const subscription = lifecycle.getTransport().subscribe("route-proxy-live-log", () => {});
    let closed = false;
    const cleanup = lifecycle.closeTransport().then(() => { closed = true; });
    await Promise.resolve();
    expect(closed).toBe(false);
    subscribed.resolve(nativeUnlisten);
    await cleanup;
    const release = await subscription;
    await release();
    expect(nativeUnlisten).toHaveBeenCalledOnce();
    expect(nativeInvoke.mock.calls.map(([command]) => command)).not.toContain("__otools_shutdown__");
    await expect(lifecycle.getTransport().subscribe("another-topic", () => {})).rejects.toThrow(/closed/i);
  });

  it("does not register a host close hook if its event subscription fails", async () => {
    const { hostInvoke, listenNative } = hostFixture();
    listenNative.mockRejectedValue(new Error("native events unavailable"));
    const lifecycle = await import("../src/lib/transport");
    await expect(lifecycle.registerPanelCloseHook({ unmount: vi.fn() })).rejects.toThrow("native events unavailable");
    expect(hostInvoke).not.toHaveBeenCalled();
  });
});

it("acknowledges a closed panel after a failed unlisten without stopping native service", async () => {
  const {hostInvoke,nativeInvoke,nativeUnlisten}=hostFixture();
  nativeUnlisten.mockRejectedValue(new Error("event bridge already closed"));
  const lifecycle=await import("../src/lib/transport");
  await lifecycle.getTransport().subscribe("activity",()=>{});
  const unmount=vi.fn();await lifecycle.registerPanelCloseHook({unmount});
  requestClose("failed-release");requestClose("failed-release");
  await waitFor(()=>expect(hostInvoke).toHaveBeenCalledWith("resolve_tools_tab_close_ack",{token:"failed-release"}));
  expect(unmount).toHaveBeenCalledOnce();
  expect(hostInvoke.mock.calls.filter(([name])=>name==="resolve_tools_tab_close_ack")).toHaveLength(1);
  expect(nativeInvoke.mock.calls.map(([name])=>name)).not.toContain("__otools_shutdown__");
});
