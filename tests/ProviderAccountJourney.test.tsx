import { QueryClientProvider } from "@tanstack/react-query";
import { invoke } from "@tauri-apps/api/core";
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import * as api from "../src/lib/api/client";
import type { PipelineConfig, RouteCredential } from "../src/lib/api/types";
import { createQueryClient } from "../src/lib/query/queryClient";
import { AccountsScreen } from "../src/screens/AccountsScreen";
import { startProviderHost } from "./support/providerJourneyHost";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: async () => () => {} }));

const owner = "relay-demo:main";
const baseUrl = "https://relay.example.test/v1";
const mode = "推理历史格式兼容 模式";
let host: Awaited<ReturnType<typeof startProviderHost>>;
const calls = (method: string) => vi.mocked(invoke).mock.calls.filter(([command]) => command === method).map(([, args]) => args);
const accounts = () => api.listRouteCredentials("codex");
const config = (row: RouteCredential) => JSON.parse(row.config_json);
const button = (name: string) => screen.getByRole("button", { name });
const fill = (label: string, value: string) => fireEvent.change(screen.getByLabelText(label), { target: { value } });

async function install(folder: "relay" | "upgrade" | "other" | "xingchi") {
  const pack = await api.pluginPackInstallFolder(host.folders[folder]);
  expect(pack.enabled).toBe(false);
  await api.pluginPackSetEnabled(pack.id, true);
}

beforeEach(async () => {
  localStorage.clear();
  host = await startProviderHost();
  vi.mocked(invoke).mockReset().mockImplementation((cmd, args) => host.call(cmd, args));
  await install("relay");
}, 900_000); // A cold checkout may have to compile the Rust test host.

afterEach(async () => {
  cleanup();
  await host?.close();
});

async function showAccounts() {
  const client = createQueryClient();
  const view = render(<QueryClientProvider client={client}><AccountsScreen /></QueryClientProvider>);
  await waitFor(() => expect(client.isFetching()).toBe(0));
  return () => { view.unmount(); client.clear(); };
}

function startCreate(name: string) {
  fireEvent.click(button("新增账号"));
  fill("API 账号名称", name);
  fill("API Key", `fixture-${name}`);
  fill("Base URL", baseUrl);
}

it("account_journey_upgrade_disable_restore", async () => {
  const user = userEvent.setup();
  await api.pluginPackInstallFolder(host.folders.v1);
  let close = await showAccounts();
  startCreate("Relay A");
  expect(await screen.findByText("已根据接口域名识别为 Relay Demo")).toBeVisible();
  expect(screen.getByLabelText("启用 明文推理兼容")).toBeChecked();
  fireEvent.click(button("保存账号"));
  await user.click(await screen.findByRole("button", { name: "编辑 Relay A" }));
  expect(screen.getByLabelText("编辑 API 账号来源")).toHaveValue(owner);
  fireEvent.click(screen.getByRole("tab", { name: "请求处理" }));
  expect(screen.getByRole("switch", { name: /明文推理兼容/ })).toBeChecked();
  await user.selectOptions(screen.getByLabelText(mode), "on");
  fireEvent.click(button("高级模式"));
  fireEvent.click(screen.getByRole("button", { name: /配置 推理历史格式兼容/ }));
  expect(screen.getByLabelText(mode)).toHaveValue("on");
  await user.selectOptions(screen.getByLabelText(mode), "off");
  fireEvent.click(button("普通模式"));
  expect(screen.getByLabelText(mode)).toHaveValue("off");
  fireEvent.click(button("保存修改"));
  await waitFor(() => expect(screen.queryByLabelText("关闭编辑账号")).not.toBeInTheDocument());
  close();
  const [a] = await accounts();
  expect(calls("set_route_credential_recovery")).toMatchObject([{ id: a.id, rule: { mode: "off" } }]);
  const pipeline: PipelineConfig = config(a).pipeline;
  expect(pipeline.request.chain.filter(p => p.id === "builtin.request.plaintextReasoning"))
    .toMatchObject([{ config: { mode: "off" } }]);
  const b = await api.createApiRouteCredential({ platform: "codex", display_name: "Relay B", api_key: "fixture-B",
    provider: owner, base_url: baseUrl, interface_format: "openai", model_mappings_json: "[]", relay_balance_provider: "sub2api" });
  await api.moveRoutePoolGroupMembers({ platform: "codex", group_id: "codex-default", account_ids: [b.id] });
  expect(await invoke("__otools_shutdown__")).toMatchObject({ ok: true });
  expect(await invoke("__otools_initialize__")).toMatchObject({ ok: true });
  await install("upgrade");
  const savedA = async () => (await accounts()).find(row => row.id === a.id)!;
  expect((await savedA()).config_json).toBe(a.config_json);
  expect(config(a).provider_options.template_version).toBe(1);
  vi.mocked(invoke).mockClear();
  close = await showAccounts();
  await user.click(await screen.findByLabelText("选择 Relay A"));
  expect(screen.getByLabelText("选择 Relay B")).not.toBeChecked();
  const review = button("预览供应商配置");
  const open = async () => {
    await user.click(review);
    const dialog = within(await screen.findByRole("dialog", { name: "预览供应商配置" }));
    const target = await dialog.findByLabelText("应用到 Relay A");
    expect(target).not.toBeChecked();
    expect(dialog.queryByLabelText("应用到 Relay B")).toBeNull();
    expect(dialog.getByText(/Relay Demo v1 → Relay Demo v2/)).toBeVisible();
    await user.click(target);
  };
  await open();
  button("应用到 1 个账号").focus();
  await user.tab();
  expect(button("关闭预览供应商配置")).toHaveFocus();
  await user.keyboard("{Escape}");
  expect(review).toHaveFocus();
  expect(calls("account_provider_apply")).toEqual([]);
  expect((await savedA()).config_json).toBe(a.config_json);
  await open();
  await user.click(button("应用到 1 个账号"));
  expect(await screen.findByText("已应用")).toBeVisible();
  expect(calls("account_provider_preview")).toEqual([1, 2].map(() => ({ input: {
    credential_id: a.id, provider: owner, base_url: baseUrl, selection: "auto", template_version: 2, changes: [],
  } })));
  expect(calls("account_provider_apply")).toMatchObject([{ providerDraft: { credential_id: a.id, changes: [] } }]);
  close();
  expect(config(await savedA())).toMatchObject({ provider_options: { template_version: 2 }, pipeline });
  for (const state of ["disabled", "absent", "restored"]) {
    if (state === "disabled") await api.pluginPackSetEnabled("relay-demo", false);
    else if (state === "absent") await api.pluginPackUninstall("relay-demo");
    else await install("relay");
    close = await showAccounts();
    await user.click(await screen.findByRole("button", { name: "编辑 Relay A" }));
    const source = screen.getByLabelText("编辑 API 账号来源") as HTMLSelectElement;
    expect(source).toHaveValue(owner);
    expect(source.selectedOptions[0].disabled).toBe(state !== "restored");
    if (state === "absent") expect(source.selectedOptions[0]).toHaveTextContent("relay-demo:main（不可用）");
    source.focus();
    await user.keyboard("{Escape}");
    expect(screen.queryByLabelText("关闭编辑账号")).toBeNull();
    expect(button("编辑 Relay A")).toHaveFocus();
    close();
    expect(config(await savedA()).pipeline).toEqual(pipeline);
    expect((await accounts()).find(row => row.id === b.id)?.config_json).toBe(b.config_json);
  }
  expect(calls("update_route_credential")).toEqual([]);
  expect(calls("account_provider_run")).toEqual([]);
}, 45_000);

it("does not create an ambiguous account while the first provider catalog is still loading", async () => {
  await install("other");
  let release!: () => void;
  const pending = new Promise<void>(resolve => { release = resolve; });
  vi.mocked(invoke).mockImplementation(async (cmd, args) => {
    if (cmd === "account_provider_catalog") await pending;
    return host.call(cmd, args);
  });
  const client = createQueryClient();
  const view = render(<QueryClientProvider client={client}><AccountsScreen /></QueryClientProvider>);
  try {
    await screen.findByRole("button", { name: "新增账号" });
    startCreate("Pending catalog");
    expect(client.getQueryState(["account-provider-catalog"])?.status).toBe("pending");
    fireEvent.click(button("保存账号"));
    await waitFor(() => expect(screen.queryByRole("alert") || calls("create_api_route_credential").length).toBeTruthy());
    expect(calls("create_api_route_credential")).toEqual([]);
    expect(screen.getByRole("alert")).toHaveTextContent(/目录|手动选择/);
    release();
    await screen.findByText(/多个供应商匹配此域名/);
    fireEvent.click(button("保存账号"));
    await waitFor(() => expect(screen.getByRole("alert")).toHaveTextContent(/多个供应商/));
    expect(await accounts()).toHaveLength(0);
    await userEvent.selectOptions(screen.getByLabelText("API 账号来源"), "custom");
    fireEvent.click(button("保存账号"));
    await screen.findByRole("button", { name: "编辑 Pending catalog" });
    expect((await accounts())[0].provider).toBe("custom");
  } finally {
    release();
    view.unmount();
    client.clear();
  }
});

it.each([true, false])("requires manual resolution of a conflicting host and keeps a proxy URL (immediate: %s)", async immediate => {
  await install("other");
  const close = await showAccounts();
  startCreate("Conflict");
  if (!immediate) await screen.findByText(/多个供应商匹配此域名/);
  fireEvent.click(button("保存账号"));
  expect(await screen.findByRole("alert")).toHaveTextContent(/手动选择/);
  expect(await accounts()).toHaveLength(0);
  expect(calls("create_api_route_credential")).toEqual([]);
  await userEvent.selectOptions(screen.getByLabelText("API 账号来源"), owner);
  const proxy = "https://proxy.example.test/custom/v1";
  fill("Base URL", proxy);
  expect(screen.getByLabelText("API 账号来源")).toHaveValue(owner);
  fireEvent.click(button("保存账号"));
  await screen.findByRole("button", { name: "编辑 Conflict" });
  close();
  const [row] = await accounts();
  expect(row.provider).toBe(owner);
  expect(config(row)).toMatchObject({ base_url: proxy, provider_options: { selection: "manual" } });
});

it("returns focus and clears the failed account draft on keyboard cancellation", async () => {
  const user = userEvent.setup();
  const close = await showAccounts();
  const add = button("新增账号");
  await user.click(add);
  expect(button("关闭新增账号")).toHaveFocus();
  await user.tab({ shift: true });
  expect(button("保存账号")).toHaveFocus();
  await user.tab();
  expect(button("关闭新增账号")).toHaveFocus();
  fill("API Key", "fixture-cancel");
  await user.click(button("保存账号"));
  expect(await screen.findByRole("alert")).toHaveTextContent(/账号名称/);
  await user.keyboard("{Escape}");
  expect(screen.queryByRole("dialog", { name: "新增账号" })).toBeNull();
  expect(add).toHaveFocus();
  await user.keyboard("{Enter}");
  expect(screen.getByLabelText("API Key")).toHaveValue("");
  expect(screen.queryByRole("alert")).toBeNull();
  close();
  expect(await accounts()).toEqual([]);
});

it("Xingchi preset saves one opt-in Responses transform without authorizing an account request", async () => {
  const user = userEvent.setup();
  await install("xingchi");
  const close = await showAccounts();
  await user.click(button("新增账号"));
  await user.selectOptions(screen.getByLabelText("创建 账号预设"), "xingchi:responses");
  expect(screen.getByLabelText("Base URL")).toHaveValue("https://api.xingchiapi.com/v1");
  expect(screen.getByLabelText("接口格式")).toHaveValue("openai-responses");
  expect(await screen.findByText("已根据接口域名识别为 星驰 API")).toBeVisible();
  const toggle = screen.getByLabelText("启用 星驰 Responses 兼容");
  expect(toggle).not.toBeChecked();
  await user.click(toggle);
  fill("API 账号名称", "Xingchi A");
  fill("API Key", "fixture-A");
  await user.click(screen.getByRole("tab", { name: "高级" }));
  expect(button("创建 余额查询 关闭")).toHaveAttribute("aria-pressed", "true");
  await user.click(button("创建 余额查询 星驰余额与用量"));
  await user.click(button("保存账号"));
  await user.click(await screen.findByRole("button", { name: "编辑 Xingchi A" }));
  expect(await screen.findByText(/GET https:\/\/api\.xingchiapi\.com\/v1\/usage/)).toBeVisible();
  expect(screen.getByRole("switch", { name: "启用 星驰模型列表" })).not.toBeChecked();
  await user.click(screen.getByRole("tab", { name: "请求处理" }));
  expect(screen.getByRole("switch", { name: /星驰 Responses 兼容/ })).toBeChecked();
  const summary = screen.getByLabelText(/自动请求推理摘要/);
  expect(summary).toBeChecked();
  await user.click(summary);
  await user.click(button("保存修改"));
  await waitFor(() => expect(screen.queryByLabelText("关闭编辑账号")).toBeNull());
  close();
  const [account] = await accounts();
  expect(account.provider).toBe("xingchi:main");
  expect(config(account)).toMatchObject({ interface_format: "openai-responses",
    relay_balance: { driver_id: "xingchi:main:wallet" } });
  const pipeline: PipelineConfig = config(account).pipeline;
  expect(pipeline.request.chain.filter(item => item.id === "pack:xingchi"))
    .toMatchObject([{ enabled: true, config: { auto_summary: false } }]);
  expect(calls("account_provider_grant")).toEqual([]);
  expect(calls("account_provider_run")).toEqual([]);
}, 30_000);
