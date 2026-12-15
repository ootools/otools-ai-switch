import { QueryClientProvider } from "@tanstack/react-query";
import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { ClientSetupScreen } from "../src/screens/ClientSetupScreen";
import { createQueryClient } from "../src/lib/query/queryClient";
import { fetchRouteProxyModels } from "../src/lib/routeProxyModels";
import type {
  AppSettingsView,
  ClaudeSlotPlan,
  ConfigWriteClientStatus,
  ConfigWriteOutcome,
  PlatformCapability,
  PlatformId,
  RoutePoolState,
} from "../src/lib/api/types";

vi.mock("../src/lib/api/client", () => ({
  getClaudeSlotPlan: vi.fn(),
  getCodexLoginState: vi.fn(),
  getClientDirectModes: vi.fn(),
  getRoutePool: vi.fn(),
  getRouteProxyKey: vi.fn(),
  getRouteProxyStatus: vi.fn(),
  getSettings: vi.fn(),
  listConfigWriteClients: vi.fn(),
  listPlatformCapabilities: vi.fn(),
  listRouteProxyModels: vi.fn(),
  listRouteCredentials: vi.fn(),
  routeConfigWriteIsStale: vi.fn(),
  saveSettings: vi.fn(),
  setRoutePoolModelMode: vi.fn(),
  updateClaudeAccountSlotMappings: vi.fn(),
  writeRouteProxyConfigs: vi.fn(),
  rollbackConfigSnapshot: vi.fn(),
  restoreNativeConfig: vi.fn(),
}));

vi.mock("../src/lib/routeProxyModels", () => ({ fetchRouteProxyModels: vi.fn(async () => []) }));

vi.mock("../src/lib/transport", () => ({
  getTransport: () => ({ subscribe: vi.fn() }),
  isDesktop: vi.fn(() => true),
  isTauriRuntime: () => false,
}));

import {
  getClaudeSlotPlan,
  getCodexLoginState,
  getClientDirectModes,
  getRoutePool,
  getRouteProxyKey,
  getRouteProxyStatus,
  getSettings,
  listConfigWriteClients,
  listPlatformCapabilities,
  listRouteCredentials,
  listRouteProxyModels,
  routeConfigWriteIsStale,
  restoreNativeConfig,
  rollbackConfigSnapshot,
  saveSettings,
  setRoutePoolModelMode,
  updateClaudeAccountSlotMappings,
  writeRouteProxyConfigs,
} from "../src/lib/api/client";
import { settingsFixture } from "../src/test/fixtures";

/** Call after `userEvent.setup()`: it installs a clipboard stub of its own. */
function stubClipboard() {
  const writeText = vi.fn().mockResolvedValue(undefined);
  Object.defineProperty(navigator, "clipboard", { configurable: true, value: { writeText } });
  return writeText;
}

const codexClients: ConfigWriteClientStatus[] = [
  {
    client_key: "codex",
    display_name: "Codex CLI",
    native: true,
    restart_required: false,
    target_key: "codex",
    platform: "codex",
    config_path: "/home/u/.codex/config.toml",
    file_status: "managed",
    error_code: null,
  },
  {
    client_key: "zcode",
    display_name: "ZCode",
    native: false,
    restart_required: true,
    target_key: "zcode_codex",
    platform: "codex",
    config_path: "/home/u/.zcode/v2/config.json",
    file_status: "unmanaged",
    error_code: null,
  },
];

const geminiClients: ConfigWriteClientStatus[] = [
  {
    client_key: "gemini_cli",
    display_name: "Gemini CLI",
    native: true,
    restart_required: false,
    target_key: "gemini_cli",
    platform: "gemini",
    config_path: "/home/u/.gemini/settings.json",
    file_status: "managed",
    error_code: null,
  },
];

const openCodeClients: ConfigWriteClientStatus[] = [
  {
    client_key: "opencode",
    display_name: "OpenCode",
    native: true,
    restart_required: true,
    target_key: "opencode",
    platform: "opencode",
    config_path: "/home/u/.config/opencode/opencode.json",
    file_status: "missing",
    error_code: null,
  },
];

const openClawClients: ConfigWriteClientStatus[] = [
  {
    client_key: "openclaw",
    display_name: "OpenClaw",
    native: true,
    restart_required: true,
    target_key: "openclaw",
    platform: "openclaw",
    config_path: "/home/u/.openclaw/openclaw.json",
    file_status: "missing",
    error_code: null,
  },
];

const hermesClients: ConfigWriteClientStatus[] = [
  {
    client_key: "hermes",
    display_name: "Hermes Agent",
    native: true,
    restart_required: true,
    target_key: "hermes",
    platform: "hermes",
    config_path: "/home/u/.hermes/config.yaml",
    file_status: "missing",
    error_code: null,
  },
];

const claudeClients: ConfigWriteClientStatus[] = [
  {
    client_key: "claude_code",
    display_name: "Claude Code",
    native: true,
    restart_required: false,
    target_key: "claude_code",
    platform: "claude",
    config_path: "/home/u/.claude/settings.json",
    file_status: "managed",
    error_code: null,
  },
];

const slotPlan: ClaudeSlotPlan = {
  slots: [
    { alias: "claude-sonnet-alias", model_env_key: "ANTHROPIC_DEFAULT_SONNET_MODEL", model: "claude-sonnet-alias[1M]", display_name: "Sonnet" },
    { alias: "claude-opus-alias", model_env_key: "ANTHROPIC_DEFAULT_OPUS_MODEL", model: null, display_name: null },
    { alias: "claude-fable-alias", model_env_key: "ANTHROPIC_DEFAULT_FABLE_MODEL", model: null, display_name: null },
    { alias: "claude-haiku-alias", model_env_key: "ANTHROPIC_DEFAULT_HAIKU_MODEL", model: null, display_name: null },
  ],
  subagent_model: "claude-subagent",
  fallback_model: null,
  model_mode: "precise",
  available_models: ["AcctA/claude-sonnet-alias", "AcctA/claude-haiku-alias", "AcctB/claude-opus-alias"],
  accounts: [
    {
      id: "acct-a",
      display_name: "AcctA",
      model_prefixes: ["AcctA", "AcctA-acct"],
      upstream_models: ["claude-haiku-4-5", "claude-sonnet-4-5", "provider-general-a", "fetched-a"],
      mappings: [
        { alias: "claude-sonnet-alias", model: "claude-sonnet-4-5", label: "Sonnet", supports_1m: true },
        { alias: "claude-haiku-alias", model: "claude-haiku-4-5", label: null, supports_1m: false },
      ],
    },
    {
      id: "acct-b",
      display_name: "AcctB",
      model_prefixes: ["AcctB", "AcctB-acct"],
      upstream_models: ["claude-opus-4-5", "provider-b"],
      mappings: [
        { alias: "claude-opus-alias", model: "claude-opus-4-5", label: "Opus", supports_1m: true },
      ],
    },
  ],
  aggregate_rows: [],
};

function capabilityOf(platform: PlatformId, display_name: string): PlatformCapability {
  const rule = (availability: "supported" | "unavailable"): PlatformCapability["operations"]["config_write"] => ({
    availability,
    reason_code: null,
    credential_kinds: [],
    requires_base_url: false,
    requires_api_dialect: false,
  });
  return {
    platform,
    display_name,
    support_level: "supported",
    operations: {
      route_credentials: rule("supported"),
      generic_api_routing: rule("supported"),
      config_write: rule("supported"),
      official_import: rule("supported"),
      official_account_routing: rule("supported"),
      deeplink_import: rule("supported"),
      official_quota: rule("supported"),
      model_test: rule("supported"),
      terminal_launch: rule("supported"),
      session_resume: rule("supported"),
    },
  };
}

const writeOutcomes: ConfigWriteOutcome[] = [
  {
    operation_id: "op-1",
    snapshot_id: "snap-1",
    target_key: "zcode_codex",
    platform: "codex",
    path: "/home/u/.zcode/v2/config.json",
    status: "succeeded",
    before_hash: "aa",
    after_hash: "bb",
    error_code: null,
  },
];

function setup(
  overrides: {
    focus?: { platform?: string | null; clientKey?: string | null } | null;
    onOpenAccounts?: (provider: string) => void;
    onFocusConsumed?: () => void;
  } = {},
) {
  const queryClient = createQueryClient();
  const view = render(
    <QueryClientProvider client={queryClient}>
      <ClientSetupScreen
        focus={overrides.focus ?? null}
        onOpenAccounts={overrides.onOpenAccounts}
        onFocusConsumed={overrides.onFocusConsumed}
      />
    </QueryClientProvider>,
  );
  return { ...view, queryClient };
}

describe("ClientSetupScreen", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    vi.mocked(getRouteProxyStatus).mockResolvedValue({
      running: true,
      route_access_enabled: true,
      bind_host: "127.0.0.1",
      port: 43111,
      base_url: "http://127.0.0.1:43111",
      https_port: null,
      https_base_url: null,
      https_error: null,
      shared_listener: true,
    });
    vi.mocked(getRouteProxyKey).mockResolvedValue("sk-ai-switch-codex-key");
    vi.mocked(listConfigWriteClients).mockImplementation(async (platform: string) => {
      if (platform === "claude") return claudeClients;
      if (platform === "gemini") return geminiClients;
      if (platform === "opencode") return openCodeClients;
      if (platform === "openclaw") return openClawClients;
      if (platform === "hermes") return hermesClients;
      if (platform === "codex") return codexClients;
      return [];
    });
    vi.mocked(getSettings).mockResolvedValue(settingsFixture);
    vi.mocked(getCodexLoginState).mockResolvedValue({
      usable: true,
      state: "chatgpt",
      auth_mode: "chatgpt",
    });
    vi.mocked(saveSettings).mockImplementation(async (settings) => settings);
    vi.mocked(updateClaudeAccountSlotMappings).mockImplementation(async (_id, _json) => ({} as never));
    vi.mocked(getRoutePool).mockResolvedValue({ model_mode: "precise" } as RoutePoolState);
    vi.mocked(getClientDirectModes).mockResolvedValue([]);
    vi.mocked(listRouteCredentials).mockResolvedValue([]);
    vi.mocked(listRouteProxyModels).mockResolvedValue([]);
    vi.mocked(routeConfigWriteIsStale).mockResolvedValue(false);
    vi.mocked(writeRouteProxyConfigs).mockResolvedValue([]);
    vi.mocked(rollbackConfigSnapshot).mockResolvedValue({} as never);
    vi.mocked(restoreNativeConfig).mockResolvedValue({} as never);
    vi.mocked(getClaudeSlotPlan).mockResolvedValue(slotPlan);
    vi.mocked(listPlatformCapabilities).mockResolvedValue([
      capabilityOf("codex", "Codex"),
      capabilityOf("claude", "Claude"),
      capabilityOf("gemini", "Gemini"),
      capabilityOf("grok", "Grok"),
    ]);
  });

  it("groups Pi, Kimi Code, MiniMax and AGY by their actual adapter platform", async () => {
    const extraClients: ConfigWriteClientStatus[] = [
      ["pi", "Pi", "codex"],
      ["kimi_code", "Kimi Code", "codex"],
      ["minimax_agent", "MiniMax Agent", "codex"],
      ["agy", "Antigravity CLI (AGY)", "gemini"],
    ].map(([key, label, platform]) => ({
      client_key: key, display_name: label, platform,
      target_key: key, native: false, restart_required: true,
      config_path: `/home/u/${key}/config`, file_status: "missing", error_code: null,
    }));
    vi.mocked(listConfigWriteClients).mockImplementation(async (platform) => extraClients.filter((client) => client.platform === platform));
    const user = userEvent.setup();
    setup();
    for (const client of extraClients) {
      await user.click(await screen.findByRole("checkbox", { name: `写入 ${client.display_name}` }));
    }
    await user.click(screen.getByRole("button", { name: "一键写入" }));
    await waitFor(() => expect(writeRouteProxyConfigs).toHaveBeenCalledWith(
      "http://127.0.0.1:43111", "codex", ["pi", "kimi_code", "minimax_agent"],
    ));
    expect(writeRouteProxyConfigs).toHaveBeenCalledWith(
      "http://127.0.0.1:43111", "gemini", ["agy"],
    );
  });

  it("shows Trae as manual-only and never includes it in automatic writes", async () => {
    const user = userEvent.setup();
    setup();
    await screen.findByRole("checkbox", { name: "写入 Codex CLI" });

    const trae = screen.getByRole("checkbox", { name: "Trae IDE（手动配置）" });
    expect(trae).not.toBeChecked();
    await user.click(trae);

    const dialog = screen.getByRole("dialog", { name: "Trae IDE 需要手动配置" });
    expect(dialog).toHaveTextContent(/无法自动配置/);
    expect(dialog).toHaveTextContent(/添加模型 → 自定义模型/);
    expect(trae).not.toBeChecked();
    expect(screen.getByRole("group", { name: "配置写入操作" })).toHaveTextContent("已勾选 1 / 7");
    expect(screen.queryByRole("checkbox", { name: "写入 Trae IDE" })).not.toBeInTheDocument();

    await user.click(within(dialog).getByRole("button", { name: "查看 Trae 手动配置参数" }));
    expect(screen.queryByRole("dialog", { name: "Trae IDE 需要手动配置" })).not.toBeInTheDocument();
    const manual = screen.getByText("手动接入参数").closest("details");
    expect(manual).toHaveAttribute("open");
    expect(screen.getByLabelText("Trae Base URL")).toHaveValue("http://127.0.0.1:43111/v1");
    expect(screen.getByLabelText("Trae API Key")).toHaveValue("sk-ai-switch-codex-key");
    expect(screen.getByLabelText("Trae 模型（手动选择）")).toBeInTheDocument();
    expect(writeRouteProxyConfigs).not.toHaveBeenCalled();

    await user.click(trae);
    expect(screen.getByRole("dialog", { name: "Trae IDE 需要手动配置" })).toBeInTheDocument();
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("dialog", { name: "Trae IDE 需要手动配置" })).not.toBeInTheDocument();
  });

  it("keeps write actions outside the scrolling client list", async () => {
    const user = userEvent.setup();
    setup();
    const client = await screen.findByRole("checkbox", { name: "写入 ZCode" });
    const scrollRegion = screen.getByTestId("client-setup-scroll-region");
    const actions = screen.getByRole("group", { name: "配置写入操作" });
    const write = within(actions).getByRole("button", { name: "一键写入" });
    expect(scrollRegion).toHaveClass("min-h-0", "flex-1", "overflow-y-auto");
    expect(scrollRegion).toContainElement(client);
    expect(scrollRegion).not.toContainElement(actions);
    expect(actions).toHaveTextContent("已勾选 1 / 7");
    expect(actions).toHaveTextContent("其他客户端的配置文件不会被改动。");
    expect(actions).toHaveClass("shrink-0");
    expect(write.closest("form")).toBe(client.closest("form"));

    fireEvent.scroll(scrollRegion, { target: { scrollTop: 1000 } });
    await user.click(client);
    await user.click(write);
    await waitFor(() => expect(writeRouteProxyConfigs).toHaveBeenCalledWith(
      "http://127.0.0.1:43111", "codex", ["codex", "zcode"],
    ));
  });

  it("lists every client as a card with its file status and path", async () => {
    setup();

    expect(await screen.findByRole("checkbox", { name: "写入 Codex CLI" })).toBeInTheDocument();
    expect(screen.getByRole("checkbox", { name: "写入 ZCode" })).toBeInTheDocument();
    // Claude Code joins the former Codex list on the same page.
    expect(screen.getByRole("checkbox", { name: "写入 Claude Code" })).toBeInTheDocument();
    // Both first-party CLIs are "managed" in this fixture; third-party is not.
    expect(screen.getAllByText("已接管").length).toBeGreaterThan(0);
    expect(screen.getByText("未接管")).toBeInTheDocument();
    expect(screen.getByTitle("/home/u/.zcode/v2/config.json")).toBeInTheDocument();
    expect(
      screen.getByText("接口格式仅供参考；配置写入按客户端平台选择适配器与密钥"),
    ).toBeInTheDocument();
    // Every card names the wire format the gateway writes for it.
    expect(screen.getByLabelText("接口格式 Responses")).toBeInTheDocument();
    expect(screen.getAllByLabelText("接口格式 Chat").length).toBeGreaterThan(0);
    expect(screen.getByLabelText("接口格式 Messages")).toBeInTheDocument();
  });

  it("lists Gemini CLI and OpenCode from their actual descriptor platforms", async () => {
    const user = userEvent.setup();
    setup();

    expect(await screen.findByRole("checkbox", { name: "写入 Gemini CLI" })).toBeInTheDocument();
    expect(screen.getByRole("checkbox", { name: "写入 OpenCode" })).toBeInTheDocument();
    expect(screen.getByRole("checkbox", { name: "写入 OpenClaw" })).toBeInTheDocument();
    expect(screen.getByRole("checkbox", { name: "写入 Hermes Agent" })).toBeInTheDocument();
    expect(screen.getByLabelText("接口格式 Gemini")).toBeInTheDocument();

    await user.click(screen.getByRole("checkbox", { name: "写入 Gemini CLI" }));
    await user.click(screen.getByRole("checkbox", { name: "写入 OpenCode" }));
    await user.click(screen.getByRole("checkbox", { name: "写入 OpenClaw" }));
    await user.click(screen.getByRole("checkbox", { name: "写入 Hermes Agent" }));
    await user.click(screen.getByRole("button", { name: /一键写入/ }));

    await waitFor(() => {
      expect(writeRouteProxyConfigs).toHaveBeenCalledWith(
        "http://127.0.0.1:43111",
        "gemini",
        ["gemini_cli"],
      );
      expect(writeRouteProxyConfigs).toHaveBeenCalledWith(
        "http://127.0.0.1:43111",
        "opencode",
        ["opencode"],
      );
      expect(writeRouteProxyConfigs).toHaveBeenCalledWith(
        "http://127.0.0.1:43111",
        "openclaw",
        ["openclaw"],
      );
      expect(writeRouteProxyConfigs).toHaveBeenCalledWith(
        "http://127.0.0.1:43111",
        "hermes",
        ["hermes"],
      );
      expect(saveSettings).toHaveBeenCalledWith(
        expect.objectContaining({
          config_write_clients_json: JSON.stringify({
            codex: ["codex"],
            claude: [],
            gemini: ["gemini_cli"],
            grok: [],
            opencode: ["opencode"],
            openclaw: ["openclaw"],
            hermes: ["hermes"],
          }),
        }),
      );
    });
  });

  it("renders the Codex default-model picker and passes an explicit choice to stale-check and write", async () => {
    const user = userEvent.setup();
    vi.mocked(listRouteProxyModels).mockResolvedValue([
      { id: "gpt-codex-a" },
      { id: "gpt-codex-b" },
    ] as never);
    setup();

    const picker = await screen.findByRole("combobox", { name: "Codex 默认模型" });
    expect(picker).toHaveValue("");
    expect(within(picker).getByRole("option", { name: "不覆盖（沿用当前配置）" })).toBeInTheDocument();
    expect(within(picker).getByRole("option", { name: "gpt-codex-a" })).toBeInTheDocument();
    expect(within(picker).getByRole("option", { name: "gpt-codex-b" })).toBeInTheDocument();

    await user.selectOptions(picker, "gpt-codex-b");
    await waitFor(() =>
      expect(routeConfigWriteIsStale).toHaveBeenCalledWith(
        "http://127.0.0.1:43111",
        "codex",
        ["codex"],
        "gpt-codex-b",
      ),
    );
    await user.click(screen.getByRole("button", { name: /一键写入/ }));
    await waitFor(() =>
      expect(writeRouteProxyConfigs).toHaveBeenCalledWith(
        "http://127.0.0.1:43111",
        "codex",
        ["codex"],
        "gpt-codex-b",
      ),
    );
  });

  it("keeps a selected Codex model visible and selected after the catalog removes it", async () => {
    const user = userEvent.setup();
    let catalogVersion = 0;
    vi.mocked(listRouteProxyModels).mockImplementation(async () => {
      catalogVersion += 1;
      return (catalogVersion === 1
        ? [{ id: "gpt-codex-current" }, { id: "gpt-codex-removed" }]
        : [{ id: "gpt-codex-current" }]) as never;
    });
    const { queryClient } = setup();

    const picker = await screen.findByRole("combobox", { name: "Codex 默认模型" });
    await user.selectOptions(picker, "gpt-codex-removed");
    await queryClient.invalidateQueries({ queryKey: ["route-proxy-models", "codex"] });

    const unavailableOption = await within(picker).findByRole("option", {
      name: "gpt-codex-removed（已不可用，请重新选择）",
    });
    expect(unavailableOption).toBeDisabled();
    expect(picker).toHaveValue("gpt-codex-removed");
    await user.click(screen.getByRole("button", { name: /一键写入/ }));
    await waitFor(() =>
      expect(writeRouteProxyConfigs).toHaveBeenCalledWith(
        "http://127.0.0.1:43111",
        "codex",
        ["codex"],
        "gpt-codex-removed",
      ),
    );
  });

  it("does not pass the Codex default-model draft when writing a non-Codex group", async () => {
    const user = userEvent.setup();
    vi.mocked(listRouteProxyModels).mockResolvedValue([{ id: "gpt-codex-a" }] as never);
    setup();

    const picker = await screen.findByRole("combobox", { name: "Codex 默认模型" });
    await user.selectOptions(picker, "gpt-codex-a");
    await user.click(screen.getByRole("checkbox", { name: "写入 Codex CLI" }));
    await user.click(screen.getByRole("checkbox", { name: "写入 Claude Code" }));
    await user.click(screen.getByRole("button", { name: /一键写入/ }));

    await waitFor(() =>
      expect(writeRouteProxyConfigs).toHaveBeenCalledWith(
        "http://127.0.0.1:43111",
        "claude",
        ["claude_code"],
      ),
    );
    expect(writeRouteProxyConfigs).toHaveBeenCalledTimes(1);
  });

  it("offers Cursor as a manual IDE setup without treating it as configured", async () => {
    const user = userEvent.setup();
    const writeText = stubClipboard();
    vi.mocked(listRouteProxyModels).mockResolvedValueOnce([{ id: "config-only-model" }]);
    vi.mocked(fetchRouteProxyModels).mockResolvedValueOnce([{ id: "codex/cursor-model" }]);
    setup();

    expect(await screen.findByText("Cursor IDE（手动配置）")).toBeInTheDocument();
    expect(screen.queryByRole("checkbox", { name: "写入 Cursor" })).not.toBeInTheDocument();
    expect(screen.getByText(/不会写入 Cursor 的本地设置/)).toBeInTheDocument();
    expect(screen.getByText(/远程 Cursor/)).toBeInTheDocument();
    const cursorSection = screen.getByText("Cursor IDE（手动配置）").closest("section");
    expect(cursorSection).not.toBeNull();
    await within(cursorSection!).findByRole("option", { name: "codex/cursor-model" });
    expect(within(cursorSection!).queryByRole("option", { name: "config-only-model" })).not.toBeInTheDocument();
    const codexPicker = await screen.findByRole("combobox", { name: "Codex 默认模型" });
    expect(await within(codexPicker).findByRole("option", { name: "config-only-model" })).toBeInTheDocument();
    expect(within(cursorSection!).getByRole("combobox", { name: "Cursor 模型" })).toHaveValue(
      "codex/cursor-model",
    );
    await waitFor(() =>
      expect(screen.getByLabelText("Cursor API Key")).toHaveValue("sk-ai-switch-codex-key.cursor"),
    );

    await user.click(screen.getByRole("button", { name: "复制 Cursor Base URL" }));
    expect(writeText).toHaveBeenLastCalledWith("http://127.0.0.1:43111/v1");
    await user.click(screen.getByRole("button", { name: "复制 Cursor API Key" }));
    expect(writeText).toHaveBeenLastCalledWith("sk-ai-switch-codex-key.cursor");
    expect(writeRouteProxyConfigs).not.toHaveBeenCalled();
  });

  it("renders the agent list as one row per client", async () => {
    setup();

    const codex = await screen.findByTestId("client-card-codex");
    const zcode = screen.getByTestId("client-card-zcode");
    const claude = screen.getByTestId("client-card-claude_code");
    const list = codex.parentElement;
    expect(list?.tagName).toBe("UL");
    expect(list).not.toHaveClass("sm:grid-cols-2");
    expect(list).toHaveClass("divide-y");
    expect(codex).toHaveClass("border-b");
    expect(within(codex).getByRole("checkbox", { name: "写入 Codex CLI" })).toBeInTheDocument();
    expect(codex.compareDocumentPosition(zcode) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(zcode.compareDocumentPosition(claude) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  });

  it("expands Codex details by default and toggles each client's details independently", async () => {
    const user = userEvent.setup();
    setup();

    const codex = await screen.findByTestId("client-card-codex");
    const zcode = screen.getByTestId("client-card-zcode");
    expect(within(codex).getByRole("checkbox", { name: "保持 Codex 登录态" })).toBeInTheDocument();
    expect(within(zcode).queryByRole("checkbox", { name: "保持 Codex 登录态" })).not.toBeInTheDocument();

    await user.click(within(zcode).getByRole("button", { name: "展开 ZCode 详情" }));
    expect(within(zcode).getByRole("button", { name: "收起 ZCode 详情" })).toHaveAttribute(
      "aria-expanded",
      "true",
    );
    expect(within(zcode).getByText(/OpenAI 兼容 Chat Completions/)).toBeInTheDocument();

    await user.click(within(codex).getByRole("button", { name: "收起 Codex CLI 详情" }));
    expect(within(codex).queryByRole("checkbox", { name: "保持 Codex 登录态" })).not.toBeInTheDocument();
  });

  it("checks only the primary CLI by default and leaves Claude Code opt-in", async () => {
    setup();

    expect(await screen.findByRole("checkbox", { name: "写入 Codex CLI" })).toBeChecked();
    expect(screen.getByRole("checkbox", { name: "写入 ZCode" })).not.toBeChecked();
    expect(screen.getByRole("checkbox", { name: "写入 Claude Code" })).not.toBeChecked();
  });

  it("shows the Codex keep-login toggle off by default and persists it on the shared settings field", async () => {
    let persisted = { ...settingsFixture };
    vi.mocked(getSettings).mockImplementation(async () => ({ ...persisted }));
    vi.mocked(saveSettings).mockImplementation(async (next) => (persisted = { ...next }));
    const user = userEvent.setup();
    setup();

    const toggle = await screen.findByRole("checkbox", { name: "保持 Codex 登录态" });
    expect(toggle).not.toBeChecked();
    expect(screen.getByTestId("client-card-codex")).toContainElement(toggle);
    await user.click(toggle);
    await waitFor(() => expect(toggle).toBeChecked());
    expect(saveSettings).toHaveBeenCalledWith({ ...settingsFixture, codex_keep_login_state: true });

    await user.click(screen.getByRole("button", { name: "一键写入" }));
    await waitFor(() => expect(writeRouteProxyConfigs).toHaveBeenCalled());
    await waitFor(() => expect(saveSettings).toHaveBeenCalledTimes(2));
    expect(vi.mocked(saveSettings).mock.calls[1][0].codex_keep_login_state).toBe(true);
    await waitFor(() => expect(toggle).toBeEnabled());
    await user.click(toggle);
    await waitFor(() => expect(toggle).not.toBeChecked());
    expect(vi.mocked(saveSettings).mock.calls.at(-1)?.[0].codex_keep_login_state).toBe(false);
  });

  it("only shows one keep-login toggle, and reflects a stored setting", async () => {
    vi.mocked(getSettings).mockResolvedValue({
      ...settingsFixture,
      codex_keep_login_state: true,
    });
    setup();

    const toggles = await screen.findAllByRole("checkbox", { name: "保持 Codex 登录态" });
    expect(toggles).toHaveLength(1);
    expect(toggles[0]).toBeChecked();
    expect(within(screen.getByTestId("client-card-zcode")).queryByRole("checkbox", {
      name: "保持 Codex 登录态",
    })).not.toBeInTheDocument();
  });

  it.each([
    ["missing", "未找到 Codex 登录态"],
    ["not_chatgpt", "没有可保留的 ChatGPT 登录态"],
    ["unreadable", "Codex 登录文件无法读取"],
  ])("warns on the Codex card when the login state is %s", async (state, message) => {
    vi.mocked(getCodexLoginState).mockResolvedValue({ usable: false, state });
    setup();

    const card = await screen.findByTestId("client-card-codex");
    expect(await within(card).findByRole("status")).toHaveTextContent(message);
    expect(within(card).getByRole("checkbox", { name: "保持 Codex 登录态" })).not.toBeChecked();
  });

  it.each(["chatgpt", "query-error"])("keeps the Codex card usable without a warning for %s", async (state) => {
    if (state === "query-error") vi.mocked(getCodexLoginState).mockRejectedValue(new Error("unavailable"));
    setup();

    const card = await screen.findByTestId("client-card-codex");
    await waitFor(() => expect(getCodexLoginState).toHaveBeenCalled());
    expect(within(card).queryByRole("status")).not.toBeInTheDocument();
    expect(within(card).getByRole("checkbox", { name: "保持 Codex 登录态" })).toBeEnabled();
  });

  it("waits for settings to load before allowing the keep-login option", async () => {
    let resolveSettings!: (settings: AppSettingsView) => void;
    vi.mocked(getSettings).mockReturnValue(new Promise((resolve) => { resolveSettings = resolve; }));
    setup();

    const toggle = await screen.findByRole("checkbox", { name: "保持 Codex 登录态" });
    expect(toggle).toBeDisabled();
    resolveSettings({ ...settingsFixture, codex_keep_login_state: true });
    await waitFor(() => expect(toggle).toBeEnabled());
    expect(toggle).toBeChecked();
  });

  it("blocks writes while saving the keep-login option and refreshes config staleness afterwards", async () => {
    const user = userEvent.setup();
    let resolveSave!: (settings: AppSettingsView) => void;
    vi.mocked(saveSettings).mockImplementationOnce(() => new Promise((resolve) => { resolveSave = resolve; }));
    setup();

    const toggle = await screen.findByRole("checkbox", { name: "保持 Codex 登录态" });
    await waitFor(() => expect(routeConfigWriteIsStale).toHaveBeenCalled());
    const checksBeforeSave = vi.mocked(routeConfigWriteIsStale).mock.calls.length;
    await user.click(toggle);
    await waitFor(() => expect(toggle).toBeDisabled());
    expect(screen.getByRole("button", { name: "一键写入" })).toBeDisabled();
    fireEvent.submit(screen.getByRole("button", { name: "一键写入" }).closest("form")!);
    expect(writeRouteProxyConfigs).not.toHaveBeenCalled();

    resolveSave({ ...settingsFixture, codex_keep_login_state: true });
    await waitFor(() => expect(toggle).toBeEnabled());
    expect(toggle).toBeChecked();
    await waitFor(() => expect(vi.mocked(routeConfigWriteIsStale).mock.calls.length).toBeGreaterThan(checksBeforeSave));
    expect(screen.getByRole("button", { name: "一键写入" })).toBeEnabled();
  });

  it("keeps the stored login option when saving fails and shows an actionable error", async () => {
    const user = userEvent.setup();
    vi.mocked(saveSettings).mockRejectedValueOnce({ code: "settings.write_failed" });
    setup();

    const toggle = await screen.findByRole("checkbox", { name: "保持 Codex 登录态" });
    await user.click(toggle);
    expect(await screen.findByRole("alert")).toHaveTextContent("保存 Codex 登录态设置失败。");
    await waitFor(() => expect(toggle).toBeEnabled());
    expect(toggle).not.toBeChecked();
    expect(writeRouteProxyConfigs).not.toHaveBeenCalled();
  });

  it("disables the keep-login option during config writes", async () => {
    const user = userEvent.setup();
    let resolveWrite!: (outcomes: ConfigWriteOutcome[]) => void;
    vi.mocked(writeRouteProxyConfigs).mockReturnValueOnce(new Promise((resolve) => { resolveWrite = resolve; }));
    setup();

    const toggle = await screen.findByRole("checkbox", { name: "保持 Codex 登录态" });
    await user.click(screen.getByRole("button", { name: "一键写入" }));
    await waitFor(() => expect(toggle).toBeDisabled());
    resolveWrite([]);
    await waitFor(() => expect(toggle).toBeEnabled());
  });

  it("restores a stored selection", async () => {
    vi.mocked(getSettings).mockResolvedValue({
      ...settingsFixture,
      config_write_clients_json: JSON.stringify({ codex: ["zcode"] }),
    });
    setup();

    expect(await screen.findByRole("checkbox", { name: "写入 Codex CLI" })).not.toBeChecked();
    expect(screen.getByRole("checkbox", { name: "写入 ZCode" })).toBeChecked();
  });

  it("submits the checked client keys for the active platform", async () => {
    const user = userEvent.setup();
    setup();

    await user.click(await screen.findByRole("checkbox", { name: "写入 ZCode" }));
    await user.click(screen.getByRole("button", { name: "一键写入" }));

    await waitFor(() =>
      expect(writeRouteProxyConfigs).toHaveBeenCalledWith(
        "http://127.0.0.1:43111",
        "codex",
        ["codex", "zcode"],
      ),
    );
  });

  it("shows the write outcome panel with the client name and path", async () => {
    const user = userEvent.setup();
    vi.mocked(writeRouteProxyConfigs).mockResolvedValue(writeOutcomes);
    setup();

    await user.click(await screen.findByRole("checkbox", { name: "写入 ZCode" }));
    await user.click(screen.getByRole("button", { name: "一键写入" }));

    expect(await screen.findByText("配置写入结果")).toBeInTheDocument();
    expect(screen.getByText(/ZCode · codex/)).toBeInTheDocument();
  });

  it("offers snapshot rollback and pristine restore in the client setup page", async () => {
    const user = userEvent.setup();
    vi.mocked(writeRouteProxyConfigs).mockResolvedValue(writeOutcomes);
    setup();

    await user.click(await screen.findByRole("checkbox", { name: "写入 ZCode" }));
    await user.click(screen.getByRole("button", { name: "一键写入" }));
    expect(await screen.findByRole("button", { name: /回滚此次写入/ })).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: /回滚此次写入/ }));
    await waitFor(() => expect(vi.mocked(rollbackConfigSnapshot)).toHaveBeenCalled());

    await user.click(screen.getAllByRole("button", { name: /还原 .* 的原生配置/ })[0]);
    await waitFor(() => expect(vi.mocked(restoreNativeConfig)).toHaveBeenCalled());
  });

  it("marks direct-mode clients and scopes the restore warning to the checked ones", async () => {
    const user = userEvent.setup();
    vi.mocked(getClientDirectModes).mockResolvedValue([
      {
        platform: "codex",
        client_key: "codex",
        credential_id: "cred-1",
        credential_kind: "official",
        status: "active",
        updated_at: "2026-11-06T00:00:00Z",
        restart_required: false,
      },
    ]);
    setup();

    expect(await screen.findByText("直连中")).toBeInTheDocument();
    expect(screen.getByRole("note")).toHaveTextContent("Codex CLI");

    await user.click(screen.getByRole("checkbox", { name: "写入 Codex CLI" }));
    expect(screen.queryByRole("note")).not.toBeInTheDocument();
  });

  it("does not show restart labels for any client", async () => {
    setup();

    await screen.findByRole("checkbox", { name: "写入 Codex CLI" });
    expect(screen.queryByText(/需重启/)).not.toBeInTheDocument();
    await userEvent.click(screen.getByRole("checkbox", { name: "写入 ZCode" }));
    expect(screen.queryByText(/需重启/)).not.toBeInTheDocument();
  });

  it("saves a custom DeepSeek Harness config path before the write", async () => {
    const user = userEvent.setup();
    vi.mocked(listConfigWriteClients).mockImplementation(async (platform: string) =>
      platform === "claude"
        ? claudeClients
        : [
            {
              client_key: "deepseek_harness",
              display_name: "DeepSeek Harness",
              native: false,
              restart_required: true,
              target_key: "deepseek_harness_codex",
              platform: "codex",
              config_path: "/home/u/.dsh/settings.yaml",
              file_status: "missing",
              error_code: null,
            },
          ],
    );
    setup();

    await user.click(await screen.findByRole("checkbox", { name: "写入 DeepSeek Harness" }));
    await user.click(screen.getByText("高级：DeepSeek Harness 配置路径"));
    await user.type(screen.getByLabelText("DSH 配置文件路径"), "D:\\Portable\\settings.yaml");
    await user.click(screen.getByRole("button", { name: "一键写入" }));

    await waitFor(() =>
      expect(writeRouteProxyConfigs).toHaveBeenCalledWith(
        "http://127.0.0.1:43111",
        "codex",
        ["deepseek_harness"],
      ),
    );
    expect(saveSettings).toHaveBeenCalledWith(
      expect.objectContaining({ deepseek_harness_config_path: "D:\\Portable\\settings.yaml" }),
    );
    expect(vi.mocked(saveSettings).mock.invocationCallOrder[0]).toBeLessThan(
      vi.mocked(writeRouteProxyConfigs).mock.invocationCallOrder[0],
    );
  });

  it("refuses to submit with nothing checked", async () => {
    const user = userEvent.setup();
    setup();

    await user.click(await screen.findByRole("checkbox", { name: "写入 ZCode" }));
    await user.click(screen.getByRole("checkbox", { name: "写入 Codex CLI" }));
    await user.click(screen.getByRole("checkbox", { name: "写入 ZCode" }));
    expect(screen.getByRole("button", { name: "一键写入" })).toBeDisabled();
    expect(writeRouteProxyConfigs).not.toHaveBeenCalled();
  });

  it("disables the write and explains why when the platform cannot write config", async () => {
    const user = userEvent.setup();
    const disabled = capabilityOf("codex", "Codex");
    vi.mocked(listPlatformCapabilities).mockResolvedValue([
      {
        ...disabled,
        operations: {
          ...disabled.operations,
          config_write: {
            availability: "unavailable",
            reason_code: "capability.config_write_unavailable",
            credential_kinds: [],
            requires_base_url: false,
            requires_api_dialect: false,
          },
        },
      },
      capabilityOf("claude", "Claude"),
      capabilityOf("gemini", "Gemini"),
      capabilityOf("grok", "Grok"),
    ]);
    setup();

    await screen.findByRole("checkbox", { name: "写入 Codex CLI" });
    expect(screen.getByRole("alert")).toHaveTextContent("该接入方式暂不支持此功能。");
    expect(screen.getByRole("button", { name: "一键写入" })).toBeDisabled();
    await user.click(screen.getByRole("checkbox", { name: "写入 Codex CLI" }));
    expect(screen.getByRole("checkbox", { name: "写入 Codex CLI" })).toBeDisabled();
  });

  it("keeps the endpoint parameters one disclosure away and copies them", async () => {
    const user = userEvent.setup();
    const writeText = stubClipboard();
    setup();

    await screen.findByRole("checkbox", { name: "写入 Codex CLI" });
    // Codex reads the base URL as-is and appends /responses, so the endpoint the
    // user copies has to carry /v1 exactly like the written config does.
    const manual = screen.getByText("手动接入参数").closest("details");
    expect(manual).not.toHaveAttribute("open");
    await user.click(screen.getByText("手动接入参数"));
    expect(manual).toHaveAttribute("open");

    expect(screen.getByLabelText("Base URL")).toHaveValue("http://127.0.0.1:43111/v1");
    await user.click(screen.getByLabelText("复制 Base URL"));
    expect(writeText).toHaveBeenLastCalledWith("http://127.0.0.1:43111/v1");

    await user.click(screen.getByLabelText("复制 API Key"));
    expect(writeText).toHaveBeenLastCalledWith("sk-ai-switch-codex-key");
  });

  it("keeps the key masked until revealed, and names the client family it belongs to", async () => {
    const user = userEvent.setup();
    setup();

    await screen.findByRole("checkbox", { name: "写入 Codex CLI" });
    await user.click(screen.getByText("手动接入参数"));

    expect(screen.getByText(/主 Key 覆盖 Codex \/ Chat 协议族/)).toBeInTheDocument();
    expect(screen.getByText(/内置支持之外的 Agent 可手动填写这些参数/)).toBeInTheDocument();
    const key = screen.getByLabelText("API Key");
    expect(key).toHaveAttribute("type", "password");
    await user.click(screen.getByLabelText("显示 API Key"));
    expect(key).toHaveAttribute("type", "text");
    await user.click(screen.getByLabelText("隐藏 API Key"));
    expect(key).toHaveAttribute("type", "password");
  });

  it("renders one unified agent list instead of platform tabs", async () => {
    setup();

    await screen.findByRole("checkbox", { name: "写入 Codex CLI" });
    expect(screen.queryByRole("tablist")).not.toBeInTheDocument();
    expect(screen.queryByRole("tab")).not.toBeInTheDocument();
    expect(screen.getByText("接入目标")).toBeInTheDocument();
    expect(screen.getByText("选择需要接入算力池的客户端")).toBeInTheDocument();
    // Both halves of the old, wrong copy must be gone with the tabs.
    expect(screen.queryByText(/每个平台的算力池/)).not.toBeInTheDocument();
    expect(screen.queryByText(/切换平台后要各自复制/)).not.toBeInTheDocument();
  });

  it("shows the Codex /v1 endpoint and the Claude Code card in the same list", async () => {
    const user = userEvent.setup();
    setup();

    await screen.findByRole("checkbox", { name: "写入 Codex CLI" });
    expect(screen.getByRole("checkbox", { name: "写入 Claude Code" })).toBeInTheDocument();
    await user.click(screen.getByText("手动接入参数"));
    expect(screen.getByLabelText("Base URL")).toHaveValue("http://127.0.0.1:43111/v1");
  });

  it("writes Messages clients through the Claude adapters in the same action", async () => {
    const user = userEvent.setup();
    setup();

    await screen.findByRole("checkbox", { name: "写入 Codex CLI" });
    await user.click(screen.getByRole("checkbox", { name: "写入 Claude Code" }));
    await user.click(screen.getByRole("button", { name: "一键写入" }));

    await waitFor(() => expect(writeRouteProxyConfigs).toHaveBeenCalledTimes(2));
    expect(writeRouteProxyConfigs).toHaveBeenCalledWith("http://127.0.0.1:43111", "codex", [
      "codex",
    ]);
    expect(writeRouteProxyConfigs).toHaveBeenCalledWith("http://127.0.0.1:43111", "claude", [
      "claude_code",
    ]);
  });

  it("opens the Claude Code slot dialog and links to the account mappings", async () => {
    const user = userEvent.setup();
    const onOpenAccounts = vi.fn();
    setup({ onOpenAccounts });

    await screen.findByRole("checkbox", { name: "写入 Codex CLI" });
    await user.click(screen.getByRole("button", { name: "设置 Claude Code 槽位映射" }));

    const dialog = await screen.findByRole("dialog", {
      name: "设置 Claude Code 模型槽位映射",
    });
    expect(dialog).toHaveTextContent("路由模式");
    expect(dialog).toHaveTextContent("自动把统一池的可用模型加入 /model 列表");
    expect(dialog).not.toHaveTextContent("不能像其他 Agent 那样自由扩展模型清单");
    // Precise mode gives every slot its own account picker, pre-seeded from the
    // account that already declares that role.
    expect(screen.getByTestId("claude-slot-editor")).toBeInTheDocument();
    expect(screen.getByRole("combobox", { name: "Sonnet 路由账号" })).toHaveValue("acct-a");
    expect(screen.getByRole("combobox", { name: "Opus 路由账号" })).toHaveValue("acct-b");
    expect(screen.getByRole("combobox", { name: "Fable 路由账号" })).toHaveValue("");
    expect(dialog).toHaveTextContent("Sonnet");
    expect(dialog).toHaveTextContent("Subagent");
    expect(dialog).toHaveTextContent("默认兜底模型");
    expect(screen.getByText(/池内账号 2 个/)).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "去调整账号映射" }));
    expect(onOpenAccounts).toHaveBeenCalledWith("claude");
  });

  it("saves Claude slot overrides under the active model mode only", async () => {
    const user = userEvent.setup();
    setup();

    await screen.findByRole("checkbox", { name: "写入 Codex CLI" });
    await user.click(screen.getByRole("button", { name: "设置 Claude Code 槽位映射" }));
    await screen.findByRole("dialog");

    // Each slot is pinned to its own account, pre-filled from that account's
    // configured roles. Edit two slots on two different accounts.
    expect(screen.getByRole("combobox", { name: "Sonnet 路由账号" })).toHaveValue("acct-a");
    expect(screen.getByRole("combobox", { name: "Opus 路由账号" })).toHaveValue("acct-b");
    fireEvent.change(screen.getByLabelText("Sonnet 上游模型"), {
      target: { value: "provider-sonnet-new" },
    });
    fireEvent.change(screen.getByLabelText("Opus 上游模型"), {
      target: { value: "provider-opus-new" },
    });
    await user.click(screen.getByRole("button", { name: "保存槽位设置" }));

    await waitFor(() => expect(saveSettings).toHaveBeenCalled());
    // The slot env value is the precise id `<account>/<alias>`, not the upstream model.
    const payload = vi.mocked(saveSettings).mock.calls[0][0];
    const saved = JSON.parse(payload.claude_slot_overrides_json ?? "{}");
    expect(saved.precise.slots["claude-sonnet-alias"].model).toBe("AcctA/claude-sonnet-alias");
    expect(saved.precise.slots["claude-opus-alias"].model).toBe("AcctB/claude-opus-alias");
    expect(saved.aggregate).toBeUndefined();
    // Both accounts get their own role mapping written back.
    expect(updateClaudeAccountSlotMappings).toHaveBeenCalledWith(
      "acct-a",
      expect.stringContaining('"to":"provider-sonnet-new"'),
    );
    expect(updateClaudeAccountSlotMappings).toHaveBeenCalledWith(
      "acct-b",
      expect.stringContaining('"to":"provider-opus-new"'),
    );
    // Writing one account must not drop its other configured Claude roles.
    const acctAWrite = vi
      .mocked(updateClaudeAccountSlotMappings)
      .mock.calls.find((call) => call[0] === "acct-a");
    expect(acctAWrite?.[1]).toContain('"from":"claude-haiku-alias"');
  });

  it("keeps other slots untouched when one slot switches accounts", async () => {
    const user = userEvent.setup();
    setup();

    await screen.findByRole("checkbox", { name: "写入 Codex CLI" });
    await user.click(screen.getByRole("button", { name: "设置 Claude Code 槽位映射" }));
    await screen.findByRole("dialog");

    fireEvent.change(screen.getByLabelText("Sonnet 上游模型"), {
      target: { value: "edited-sonnet" },
    });
    const opusPicker = screen.getByRole("combobox", { name: "Opus 路由账号" });
    await user.selectOptions(opusPicker, "acct-a");
    // AcctA has no Opus mapping, so only Opus is cleared; Sonnet survives.
    expect(screen.getByLabelText("Sonnet 上游模型")).toHaveValue("edited-sonnet");
    expect(screen.getByLabelText("Opus 上游模型")).toHaveValue("");

    await user.selectOptions(opusPicker, "acct-b");
    expect(screen.getByLabelText("Opus 上游模型")).toHaveValue("claude-opus-4-5");
    expect(screen.getByLabelText("Sonnet 上游模型")).toHaveValue("edited-sonnet");
  });

  it("filters Claude slot upstream suggestions by the selected account and saves the raw model", async () => {
    const user = userEvent.setup();
    setup();
    await user.click(await screen.findByRole("button", { name: "设置 Claude Code 槽位映射" }));
    await screen.findByRole("dialog");
    const choicesFor = (label: string) => {
      const input = screen.getByLabelText(label);
      const list = document.getElementById(input.getAttribute("list") ?? "");
      return Array.from(list?.querySelectorAll("option") ?? [], (option) => option.value);
    };

    expect(choicesFor("Sonnet 上游模型")).toEqual([
      "claude-haiku-4-5", "claude-sonnet-4-5", "provider-general-a", "fetched-a",
    ]);
    expect(choicesFor("Opus 上游模型")).toEqual(["claude-opus-4-5", "provider-b"]);
    await user.selectOptions(screen.getByLabelText("Sonnet 路由账号"), "acct-b");
    expect(choicesFor("Sonnet 上游模型")).toEqual(["claude-opus-4-5", "provider-b"]);
    expect(screen.getByLabelText("Sonnet 上游模型")).toHaveValue("");
    fireEvent.change(screen.getByLabelText("Sonnet 上游模型"), { target: { value: "provider-b" } });
    await user.click(screen.getByRole("button", { name: "保存槽位设置" }));
    await waitFor(() => expect(saveSettings).toHaveBeenCalled());
    const saved = JSON.parse(vi.mocked(saveSettings).mock.calls[0][0].claude_slot_overrides_json ?? "{}");
    expect(saved.precise.slots["claude-sonnet-alias"].model).toBe("AcctB/claude-sonnet-alias");
    const accountWrite = vi.mocked(updateClaudeAccountSlotMappings).mock.calls.find(([id]) => id === "acct-b");
    expect(JSON.parse(accountWrite?.[1] ?? "[]")).toContainEqual(expect.objectContaining({
      from: "claude-sonnet-alias", to: "provider-b",
    }));
  });

  it("clears upstream suggestions and disables the input when no routing account is selected", async () => {
    const user = userEvent.setup();
    setup();
    await user.click(await screen.findByRole("button", { name: "设置 Claude Code 槽位映射" }));
    await screen.findByRole("dialog");
    await user.selectOptions(screen.getByLabelText("Sonnet 路由账号"), "");
    const input = screen.getByLabelText("Sonnet 上游模型");
    expect(input).toBeDisabled();
    expect(input).toHaveValue("");
    const list = document.getElementById(input.getAttribute("list") ?? "");
    expect(list?.querySelectorAll("option")).toHaveLength(0);
  });

  it("uses only the selected account's configured targets with an older slot plan", async () => {
    vi.mocked(getClaudeSlotPlan).mockResolvedValue({
      ...slotPlan,
      accounts: slotPlan.accounts.map((account) => ({ ...account, upstream_models: undefined })),
    });
    const user = userEvent.setup();
    setup();
    await user.click(await screen.findByRole("button", { name: "设置 Claude Code 槽位映射" }));
    await screen.findByRole("dialog");
    const input = screen.getByLabelText("Sonnet 上游模型");
    const list = document.getElementById(input.getAttribute("list") ?? "");
    expect(Array.from(list?.querySelectorAll("option") ?? [], (option) => option.value)).toEqual([
      "claude-sonnet-4-5", "claude-haiku-4-5",
    ]);
  });

  it("pins a slot to the selected account's accepted prefix, never another account's", async () => {
    vi.mocked(getClaudeSlotPlan).mockResolvedValue({
      ...slotPlan,
      accounts: [
        {
          id: "acct-space",
          display_name: "My Relay",
          model_prefixes: ["My-Relay"],
          mappings: [
            { alias: "claude-opus-alias", model: "upstream-opus", label: null, supports_1m: false },
          ],
        },
        slotPlan.accounts[1],
      ],
      available_models: ["OtherAccount/claude-opus-alias", "My-Relay/claude-opus-alias"],
    });
    const user = userEvent.setup();
    setup();

    await screen.findByRole("checkbox", { name: "写入 Codex CLI" });
    await user.click(screen.getByRole("button", { name: "设置 Claude Code 槽位映射" }));
    await screen.findByRole("dialog");

    await user.selectOptions(screen.getByRole("combobox", { name: "Opus 路由账号" }), "acct-space");
    await user.click(screen.getByRole("button", { name: "保存槽位设置" }));

    await waitFor(() => expect(saveSettings).toHaveBeenCalled());
    const saved = JSON.parse(
      vi.mocked(saveSettings).mock.calls[0][0].claude_slot_overrides_json ?? "{}",
    );
    expect(saved.precise.slots["claude-opus-alias"].model).toBe("My-Relay/claude-opus-alias");
  });

  it("validates and saves the global client config JSON from the dialog", async () => {
    const user = userEvent.setup();
    setup();

    await screen.findByRole("checkbox", { name: "写入 Codex CLI" });
    await user.click(screen.getByRole("button", { name: "设置 Claude Code 槽位映射" }));
    await screen.findByRole("dialog");

    const editor = screen.getByLabelText("全局客户端配置 JSON");
    fireEvent.change(editor, { target: { value: "not-json" } });
    await user.click(screen.getByRole("button", { name: "保存槽位设置" }));
    expect(screen.getByRole("alert")).toHaveTextContent("不是合法的 JSON。");
    expect(saveSettings).not.toHaveBeenCalled();

    fireEvent.change(editor, { target: { value: "[1,2]" } });
    await user.click(screen.getByRole("button", { name: "保存槽位设置" }));
    expect(screen.getByRole("alert")).toHaveTextContent("需要一个 JSON 对象");
    expect(saveSettings).not.toHaveBeenCalled();

    fireEvent.change(editor, { target: { value: '{"includeCoAuthoredBy": false}' } });
    await user.click(screen.getByRole("button", { name: "保存槽位设置" }));
    await waitFor(() =>
      expect(saveSettings).toHaveBeenCalledWith(
        expect.objectContaining({
          claude_client_config_json: '{"includeCoAuthoredBy": false}',
        }),
      ),
    );
  });

  it("shows the staleness banner when a rewrite is pending", async () => {
    vi.mocked(routeConfigWriteIsStale).mockResolvedValue(true);
    setup();

    expect(await screen.findByRole("status")).toHaveTextContent("配置已变更，需重新写入");
  });

  it("defaults to routing mode, puts it first, and reports a switch to aggregate", async () => {
    const user = userEvent.setup();
    vi.mocked(setRoutePoolModelMode).mockImplementation(async () => ({
      model_mode: "aggregate",
    } as never));
    setup();

    expect(await screen.findByRole("radio", { name: "路由模式" })).toHaveAttribute(
      "aria-checked",
      "true",
    );
    expect(screen.getAllByRole("radio")[0]).toHaveTextContent("路由模式");
    expect(screen.queryByRole("radio", { name: "精确模式" })).not.toBeInTheDocument();
    await user.click(screen.getByRole("radio", { name: "聚合模式" }));
    await waitFor(() =>
      expect(setRoutePoolModelMode).toHaveBeenCalledWith({ platform: "codex", mode: "aggregate" }),
    );
  });

  it("explains the routing and aggregate modes from the header help button", async () => {
    const user = userEvent.setup();
    setup();

    await screen.findByRole("checkbox", { name: "写入 Codex CLI" });
    await user.click(screen.getByRole("button", { name: "查看模式区别" }));

    const dialog = screen.getByRole("dialog", { name: "路由模式 / 聚合模式有什么区别？" });
    expect(dialog).toHaveTextContent("一个入口 → 按模型分成多条路由");
    expect(dialog).toHaveTextContent("多个模型 → 合并为一个统一入口");
    expect(within(dialog).getByRole("img", { name: "一个入口按模型分成多条路由" })).toBeInTheDocument();
    expect(within(dialog).getByRole("img", { name: "多个模型合并为一个统一入口" })).toBeInTheDocument();
    expect(within(dialog).getAllByText("当前")).toHaveLength(1);

    await user.keyboard("{Escape}");
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });

  it("preselects the deep-linked client on the unified list", async () => {
    const onFocusConsumed = vi.fn();
    setup({ focus: { platform: "claude", clientKey: "claude_code" }, onFocusConsumed });

    expect(await screen.findByRole("checkbox", { name: "写入 Claude Code" })).toBeChecked();
    expect(screen.getByRole("checkbox", { name: "写入 Codex CLI" })).not.toBeChecked();
    await waitFor(() => expect(onFocusConsumed).toHaveBeenCalled());
  });

  it("lists the HTTPS endpoint beside the HTTP one and reads the platform key", async () => {
    const user = userEvent.setup();
    const writeText = stubClipboard();
    vi.mocked(getRouteProxyStatus).mockResolvedValue({
      running: true,
      route_access_enabled: true,
      bind_host: "127.0.0.1",
      port: 19527,
      base_url: "http://127.0.0.1:19527",
      https_port: 19528,
      https_base_url: "https://127.0.0.1:19528",
      https_error: null,
      shared_listener: true,
    });
    setup();

    await screen.findByRole("checkbox", { name: "写入 Codex CLI" });
    await user.click(screen.getByText("手动接入参数"));

    expect(screen.getByLabelText("Base URL")).toHaveValue("http://127.0.0.1:19527/v1");
    expect(screen.getByLabelText("HTTPS Base URL")).toHaveValue("https://127.0.0.1:19528/v1");
    await user.click(screen.getByLabelText("复制 HTTPS Base URL"));
    expect(writeText).toHaveBeenLastCalledWith("https://127.0.0.1:19528/v1");

    // The key is per platform, so the page reads the active tab's own key.
    await waitFor(() => expect(screen.getByLabelText("API Key")).toHaveValue("sk-ai-switch-codex-key"));
    expect(getRouteProxyKey).toHaveBeenCalledWith("codex");
    expect(screen.getByText(/必须信任本地根证书/)).toBeInTheDocument();
  });

  it("hands out the image endpoint when the pool declares image models", async () => {
    const user = userEvent.setup();
    const writeText = stubClipboard();
    vi.mocked(listRouteCredentials).mockResolvedValue([
      {
        id: "cred-image-1",
        platform: "codex",
        kind: "api",
        provider: "custom",
        display_name: "Image Account",
        email: null,
        status: "ok",
        sort_order: 0,
        batch_id: null,
        batch_name: null,
        secret_payload_json: "{}",
        config_json: JSON.stringify({
          base_url: "https://api.example.com/v1",
          interface_format: "openai",
          model_mappings: [
            { from: "gpt-5", to: "gpt-5" },
            { from: "gpt-image-1", to: "gpt-image-1", capabilities: ["image.generate"] },
          ],
        }),
        preview_json: "{}",
        created_at: "2026-07-13T00:00:00Z",
        updated_at: "2026-07-13T00:00:00Z",
      },
    ] as never);
    setup();

    await screen.findByRole("checkbox", { name: "写入 Codex CLI" });
    await user.click(screen.getByText("手动接入参数"));

    // codex 的 Base URL 已经带 /v1，所以图片端点接在它后面
    expect(screen.getByLabelText("图片端点")).toHaveValue(
      "http://127.0.0.1:43111/v1/images/generations",
    );
    await user.click(screen.getByLabelText("复制 图片端点"));
    expect(writeText).toHaveBeenLastCalledWith(
      "http://127.0.0.1:43111/v1/images/generations",
    );
    // 声明了 image.generate 的模型名要列出来，否则用户不知道能用哪个。
    expect(screen.getByText(/可用的生图模型/)).toHaveTextContent("gpt-image-1");
  });

  it("keeps the write outcome panel until the user dismisses it", async () => {
    const user = userEvent.setup();
    vi.mocked(writeRouteProxyConfigs).mockResolvedValue(writeOutcomes);
    setup();

    await user.click(await screen.findByRole("checkbox", { name: "写入 ZCode" }));
    await user.click(screen.getByRole("button", { name: "一键写入" }));
    expect(await screen.findByText("配置写入结果")).toBeInTheDocument();

    await user.click(screen.getByLabelText("关闭配置写入结果"));
    expect(screen.queryByText("配置写入结果")).not.toBeInTheDocument();
  });

  it("labels write results by client name rather than target key", async () => {
    const user = userEvent.setup();
    vi.mocked(writeRouteProxyConfigs).mockResolvedValue([
      {
        operation_id: "operation-1",
        snapshot_id: "snapshot-1",
        target_app_id: "target-zcode",
        target_key: "zcode_codex",
        platform: "codex",
        path: "/home/u/.zcode/v2/config.json",
        status: "succeeded",
        before_hash: null,
        after_hash: "after-hash",
        error_code: null,
      },
    ]);
    setup();

    await user.click(await screen.findByRole("checkbox", { name: "写入 ZCode" }));
    await user.click(screen.getByRole("button", { name: "一键写入" }));

    expect(await screen.findByText("配置写入结果")).toBeInTheDocument();
    // `zcode_codex` is an internal key and means nothing to the user.
    expect(screen.queryByText(/zcode_codex/)).not.toBeInTheDocument();
    expect(screen.getByText(/ZCode · codex/)).toBeInTheDocument();
    // Same guarantee the outcome panel always made: no credential in it.
    expect(screen.queryByText(/sk-ai-switch/)).not.toBeInTheDocument();
  });

  it("flags a client that failed while another one succeeded", async () => {
    const user = userEvent.setup();
    // The backend resolves a group as long as one client got written, so a
    // partial failure never reaches onError — the banner is the only trace.
    vi.mocked(writeRouteProxyConfigs).mockResolvedValue([
      {
        operation_id: "operation-1",
        snapshot_id: "snapshot-1",
        target_app_id: "target-codex",
        target_key: "codex",
        platform: "codex",
        path: "/home/u/.codex/config.toml",
        status: "succeeded",
        before_hash: null,
        after_hash: "after-hash",
        error_code: null,
      },
      {
        operation_id: "operation-2",
        snapshot_id: null,
        target_app_id: "target-zcode",
        target_key: "zcode_codex",
        platform: "codex",
        path: "/home/u/.zcode/v2/config.json",
        status: "failed",
        before_hash: null,
        after_hash: null,
        error_code: "config.pool_models_empty",
      },
    ]);
    setup();

    await user.click(await screen.findByRole("checkbox", { name: "写入 ZCode" }));
    await user.click(screen.getByRole("button", { name: "一键写入" }));

    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent("没有写入成功");
    // Named by client, with the code to look up, not by internal target key.
    expect(alert).toHaveTextContent("ZCode");
    expect(alert).toHaveTextContent("config.pool_models_empty");
  });

  it("explains that a corrupt ZCode config was refused rather than overwritten", async () => {
    const user = userEvent.setup();
    vi.mocked(writeRouteProxyConfigs).mockRejectedValue({
      code: "validation.route_config_existing_invalid",
      message: "Existing CLI configuration is invalid; refusing to overwrite it",
      details: "/home/u/.zcode/v2/config.json (JSON): syntax is invalid",
      recoverable: true,
    });
    setup();

    await user.click(await screen.findByRole("checkbox", { name: "写入 ZCode" }));
    await user.click(screen.getByRole("button", { name: "一键写入" }));

    // The stakes are specific here: a bad parse makes ZCode fall back and lose
    // every provider, so the message has to say we did not touch the file.
    expect(
      await screen.findByText(/现有配置文件无法解析，已拒绝覆盖以免丢失你的 provider 配置/),
    ).toBeInTheDocument();
  });

  it("surfaces the code a grouped write nested instead of the generic failure", async () => {
    const user = userEvent.setup();
    // A grouped write reports one wrapper code for the whole batch and parks the
    // real reason in `details.cause_code`. Reading only the outer code would show
    // "配置写入失败。" and hide the actionable part.
    vi.mocked(writeRouteProxyConfigs).mockRejectedValue({
      code: "filesystem.route_config_write",
      message: "Could not complete grouped configuration writes",
      details: JSON.stringify({
        operation_id: "operation-1",
        cause_code: "config.codex_login_not_chatgpt",
        targets: [
          {
            target_key: "codex",
            status: "failed",
            error_code: "config.codex_login_not_chatgpt",
          },
        ],
      }),
      recoverable: true,
    });
    setup();

    // Codex CLI 是原生默认勾选，直接写入即可。
    await user.click(await screen.findByRole("button", { name: "一键写入" }));

    expect(
      await screen.findByText(/当前 Codex 只有 API Key 登录、没有 ChatGPT 登录态/),
    ).toBeInTheDocument();
  });

  it("persists the checked clients so the next write does not re-ask", async () => {
    const user = userEvent.setup();
    setup();

    await user.click(await screen.findByRole("checkbox", { name: "写入 ZCode" }));
    await user.click(screen.getByRole("button", { name: "一键写入" }));

    await waitFor(() =>
      expect(vi.mocked(saveSettings)).toHaveBeenCalledWith(
        expect.objectContaining({
          config_write_clients_json: JSON.stringify({
            codex: ["codex", "zcode"],
            claude: [],
            gemini: [],
            grok: [],
            opencode: [],
            openclaw: [],
            hermes: [],
          }),
        }),
      ),
    );
  });

  it("clears the global client config when emptied", async () => {
    const user = userEvent.setup();
    vi.mocked(getSettings).mockResolvedValue({
      ...settingsFixture,
      claude_client_config_json: '{"includeCoAuthoredBy":false}',
    });
    setup();

    await screen.findByRole("checkbox", { name: "写入 Codex CLI" });
    await user.click(screen.getByRole("button", { name: "设置 Claude Code 槽位映射" }));
    await screen.findByRole("dialog");

    const editor = screen.getByLabelText("全局客户端配置 JSON");
    expect(editor).toHaveValue('{"includeCoAuthoredBy":false}');
    await user.clear(editor);
    await user.click(screen.getByRole("button", { name: "保存槽位设置" }));

    // null, not "" — the writer treats absent and empty the same, but null is
    // the honest representation of "manage nothing".
    await waitFor(() =>
      expect(vi.mocked(saveSettings)).toHaveBeenCalledWith(
        expect.objectContaining({ claude_client_config_json: null }),
      ),
    );
  });

  it("restores stored selections from every supported client platform", async () => {
    vi.mocked(getSettings).mockResolvedValue({
      ...settingsFixture,
      config_write_clients_json: JSON.stringify({
        codex: ["codex"],
        gemini: ["gemini_cli"],
        opencode: ["opencode"],
        openclaw: ["openclaw"],
        hermes: ["hermes"],
      }),
    });
    setup();

    expect(await screen.findByRole("checkbox", { name: "写入 Gemini CLI" })).toBeChecked();
    expect(screen.getByRole("checkbox", { name: "写入 OpenCode" })).toBeChecked();
    expect(screen.getByRole("checkbox", { name: "写入 OpenClaw" })).toBeChecked();
    expect(screen.getByRole("checkbox", { name: "写入 Hermes Agent" })).toBeChecked();
  });

  it("prefers the deep-link client over the stored selection", async () => {
    vi.mocked(getSettings).mockResolvedValue({
      ...settingsFixture,
      config_write_clients_json: JSON.stringify({ codex: ["zcode"] }),
    });
    setup({ focus: { platform: "codex", clientKey: "codex" } });

    expect(await screen.findByRole("checkbox", { name: "写入 Codex CLI" })).toBeChecked();
    expect(screen.getByRole("checkbox", { name: "写入 ZCode" })).not.toBeChecked();
  });

  it("renders a brand monogram for third-party agents instead of a generic icon", async () => {
    setup();

    const zcode = await screen.findByTestId("client-card-zcode");
    expect(zcode.querySelector('[title="ZCode"]')).not.toBeNull();
    // The two first-party CLIs keep their real brand SVG.
    expect(screen.getByTestId("client-card-codex").querySelector("svg")).not.toBeNull();
    expect(screen.getByTestId("client-card-claude_code").querySelector("svg")).not.toBeNull();
  });

  it("keeps aggregate-mode slot overrides separate from routing mode", async () => {
    vi.mocked(getClaudeSlotPlan).mockResolvedValue({
      ...slotPlan,
      model_mode: "aggregate",
      available_models: ["claude-sonnet-alias", "claude-haiku-alias"],
    });
    vi.mocked(getSettings).mockResolvedValue({
      ...settingsFixture,
      claude_slot_overrides_json: JSON.stringify({
        precise: { slots: { "claude-sonnet-alias": { model: "AcctA/x" } } },
      }),
    });
    const user = userEvent.setup();
    setup();

    await screen.findByRole("checkbox", { name: "写入 Codex CLI" });
    await user.click(screen.getByRole("button", { name: "设置 Claude Code 槽位映射" }));
    const dialog = await screen.findByRole("dialog");
    expect(dialog).toHaveTextContent("聚合模式");
    // Aggregate mode is read-only: no per-slot account pickers, no slot editor.
    expect(screen.queryByRole("combobox", { name: "Sonnet 路由账号" })).not.toBeInTheDocument();
    expect(screen.getByTestId("claude-aggregate-view")).toBeInTheDocument();
    expect(dialog).toHaveTextContent("无需在这里设置");

    await user.click(screen.getByRole("button", { name: "保存槽位设置" }));
    await waitFor(() => expect(saveSettings).toHaveBeenCalled());
    const saved = JSON.parse(
      vi.mocked(saveSettings).mock.calls[0][0].claude_slot_overrides_json ?? "{}",
    );
    // A precise-mode override must not leak into the aggregate branch, and
    // saving from aggregate mode must not touch the precise branch either.
    expect(saved.precise.slots["claude-sonnet-alias"].model).toBe("AcctA/x");
    expect(saved.aggregate).toBeUndefined();
    expect(updateClaudeAccountSlotMappings).not.toHaveBeenCalled();
  });
});
