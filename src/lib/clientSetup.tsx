import { AgentLogo } from "../components/brand/AgentLogo";

/**
 * 客户端接入页现在是**一张统一列表**，没有平台 tab。
 *
 * 账号池只有一个（后端池身份恒为 codex），左侧导航也早就没有平台入口。
 * 客户端读各自的配置文件，接口也并不相同：Codex 使用 Responses、Claude Code
 * 使用 Anthropic Messages、Gemini CLI 使用 Gemini generateContent，OpenCode 等
 * 使用 OpenAI 兼容 Chat Completions。徽标仅说明配置目标使用的线格式；写入适配器
 * 和密钥按客户端描述符的真实 platform 选择，不能从徽标反推。
 */
export type AgentInterfaceFormat = "responses" | "chat" | "messages" | "gemini";

export const interfaceFormatLabels: Record<AgentInterfaceFormat, string> = {
  responses: "Responses",
  chat: "Chat",
  messages: "Messages",
  gemini: "Gemini",
};

export const interfaceFormatHints: Record<AgentInterfaceFormat, string> = {
  responses: "OpenAI Responses 协议，写入 Codex 系配置文件",
  chat: "OpenAI 兼容 Chat Completions，第三方 Agent 默认",
  messages: "Anthropic Messages 协议，Claude Code 专用",
  gemini: "Gemini generateContent 协议，Gemini CLI 专用",
};

/**
 * 默认写入格式：Codex CLI 用 Responses，Claude Code 用 Messages，其余一律 Chat。
 * 个别第三方客户端（如 ZCode）自己的配置文件里会声明 Responses；卡片上的
 * 徽标表示网关按哪个协议族为它写配置，具体线格式仍由各自的适配器决定。
 */
export function defaultAgentInterfaceFormat(clientKey: string): AgentInterfaceFormat {
  if (clientKey === "codex") return "responses";
  if (clientKey === "claude_code" || clientKey === "claude") return "messages";
  return "chat";
}

/** The descriptor platform is authoritative; protocol labels are display-only. */
export function interfaceFormatForClient(
  clientKey: string,
  platform: string,
): AgentInterfaceFormat {
  if (platform === "gemini") return "gemini";
  return defaultAgentInterfaceFormat(clientKey);
}

export const DEFAULT_AGENT_PLATFORM = "codex";
export const MESSAGES_AGENT_PLATFORM = "claude";

/**
 * Legacy protocol-family mapping for callers that still need a default platform.
 * It is not suitable for grouping config writes; use each client's descriptor platform.
 */
export function platformForInterfaceFormat(format: AgentInterfaceFormat): string {
  if (format === "gemini") return "gemini";
  return format === "messages" ? MESSAGES_AGENT_PLATFORM : DEFAULT_AGENT_PLATFORM;
}

/** One unified list containing every supported client, with Claude Code shown once. */
export const CLAUDE_CODE_CLIENT_KEY = "claude_code";

/** 兼容旧深链参数；现在页面只有一张列表，平台参数不再影响展示。 */
export const clientSetupPlatforms = [
  "codex",
  "claude",
  "gemini",
  "grok",
  "opencode",
  "openclaw",
  "hermes",
] as const;
export type ClientSetupPlatform = (typeof clientSetupPlatforms)[number];

export const clientSetupPlatformLabels: Record<ClientSetupPlatform, string> = {
  codex: "Codex",
  claude: "Claude",
  gemini: "Gemini",
  grok: "Grok",
  opencode: "OpenCode",
  openclaw: "OpenClaw",
  hermes: "Hermes",
};

export function clientSetupPlatformOf(value: string | null | undefined): ClientSetupPlatform {
  return clientSetupPlatforms.includes((value ?? "") as ClientSetupPlatform)
    ? (value as ClientSetupPlatform)
    : "codex";
}

type ClientIconProps = {
  clientKey: string;
  className?: string;
};

/** Shared offline client artwork for setup cards and the live routing view. */
export function ClientIcon({ clientKey, className = "h-5 w-5" }: ClientIconProps) {
  return <AgentLogo clientKey={clientKey} className={className} />;
}
