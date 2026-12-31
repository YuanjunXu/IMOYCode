const packages = {
  openai: "responses",
  "openai/responses": "responses",
  "openai-compatible/responses": "responses",
  azure: "responses",
  "azure/responses": "responses",
  "openai/chat": "chat",
  "openai-compatible": "chat",
  "azure/chat": "chat",
  openrouter: "openrouter",
  anthropic: "messages",
  "anthropic-compatible": "messages",
  "azure/messages": "messages",
  "google-vertex/messages": "messages",
  "google-vertex-messages": "messages",
  google: "gemini",
  "google-vertex": "gemini",
  "google-vertex/gemini": "gemini",
  "google/interactions": "interactions",
  "google-vertex/interactions": "interactions",
  deepseek: "deepseek",
  moonshot: "moonshotai",
  "moonshot/chat": "moonshotai",
  alibaba: "alibaba",
  "alibaba/chat": "alibaba",
  minimax: "minimax",
  "minimax/messages": "minimax",
  zai: "zai",
  "zai/chat": "zai",
  xai: "xai",
  mistral: "mistral",
} as const

export type Protocol = (typeof packages)[keyof typeof packages]
const protocols = new Map<string, Protocol>(Object.entries(packages))

export function protocol(specifier: string) {
  const prefix = "@opencode/ai/providers/"
  if (!specifier.startsWith(prefix)) return
  return protocols.get(specifier.slice(prefix.length))
}

export function catalog(api: Protocol, id: string) {
  const bare = id.slice(id.lastIndexOf("/") + 1)
  switch (api) {
    case "chat":
      if (/^deepseek-v4-/.test(bare)) return { maker: "deepseek", name: bare }
      if (/^kimi-k3(?:[.-]|$)/.test(bare)) return { maker: "moonshotai", name: bare }
      // 小米的通用 Chat 模板未暴露开关，使用目录中同型号的显式开关定义。
      if (bare === "mimo-v2.6-pro") return { maker: "openrouter", name: "xiaomi/" + bare }
      return { maker: "openai", name: bare }
    case "responses":
      return { maker: "openai", name: bare }
    case "openrouter":
      return { maker: api, name: id }
    case "messages":
      return {
        maker: "anthropic",
        name: bare.replace(/^(claude-(?:opus|sonnet|haiku|fable)-\d+)\.(\d+)(?=-|$)/, "$1-$2"),
      }
    case "gemini":
    case "interactions":
      return { maker: "google", name: bare }
    default:
      return { maker: api, name: bare }
  }
}

// 这些系列的 Chat 接口不支持目录首选 Responses 的 Max。
export const separateChatLevels = /^gpt-(?:5\.6|6(?:\.\d+)?)(?:-|$)/
