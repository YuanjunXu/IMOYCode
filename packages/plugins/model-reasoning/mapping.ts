import type { Model } from "@opencode/plugin"
import { isDeepStrictEqual } from "node:util"
import { separateChatLevels, type Protocol } from "./rules"

const efforts = new Set(["none", "minimal", "low", "medium", "high", "xhigh", "max"])

function budget(tokens: unknown, ceiling: number) {
  if (typeof tokens !== "number" || !Number.isSafeInteger(tokens) || tokens < -1) return
  if (tokens <= 0) return tokens
  if (ceiling > 0) return Math.min(tokens, ceiling)
}

function responseSettings(reasoningEffort: string) {
  return { reasoningEffort, reasoningSummary: "auto", include: ["reasoning.encrypted_content"] }
}

// 只修正网关把档位 ID 直接当作参数的情况，不替换已有的供应商选项。
function generated(api: Protocol, { id, settings, headers, body }: Model.Variant) {
  if (headers || body) return false
  switch (api) {
    case "responses":
      return isDeepStrictEqual(settings, responseSettings(id))
    case "chat":
      return isDeepStrictEqual(settings, { reasoningEffort: id })
    case "gemini":
      return isDeepStrictEqual(settings, { thinkingConfig: { includeThoughts: true, thinkingLevel: id } })
    case "alibaba":
      return isDeepStrictEqual(
        settings,
        id === "none" ? { enableThinking: false } : { enableThinking: true, reasoningEffort: id },
      )
    case "openrouter":
      return isDeepStrictEqual(settings, { reasoning: { effort: id } })
    default:
      return false
  }
}

// 只提取思考参数，保留目标模型自己的连接、路由和请求头。
function nativeVariant(api: Protocol, variant: Model.Variant, ceiling: number): Model.Variant | undefined {
  const { id, settings, body } = variant
  const effort = efforts.has(id) && settings?.reasoningEffort === id
  if (api === "responses" || api === "xai") {
    if (!effort) return
    return { id, settings: responseSettings(id) }
  }
  if (api === "openrouter") {
    const reasoning = settings?.reasoning
    if (efforts.has(id) && reasoning?.effort === id) return { id, settings: { reasoning: { effort: id } } }
    if (typeof reasoning?.enabled === "boolean") return { id, settings: { reasoning: { enabled: reasoning.enabled } } }
    const tokens = budget(reasoning?.max_tokens, ceiling)
    if (tokens !== undefined && tokens > 0) return { id, settings: { reasoning: { max_tokens: tokens } } }
    return
  }
  if (api === "deepseek") {
    const type = body?.thinking?.type
    if (type === "disabled" && id === "none") return { id, body: { thinking: { type } } }
    if (type === "enabled" && effort) return { id, settings: { reasoningEffort: id }, body: { thinking: { type } } }
    return
  }
  if (api === "gemini" || api === "interactions") {
    const config = settings?.thinkingConfig
    const level = config?.thinkingLevel ?? settings?.thinkingLevel
    if (typeof level === "string" && ["minimal", "low", "medium", "high"].includes(level)) {
      if (api === "interactions")
        return { id, settings: { thinkingLevel: level, ...(id !== "none" && { thinkingSummaries: "auto" }) } }
      return { id, settings: { thinkingConfig: { includeThoughts: true, thinkingLevel: level } } }
    }
    const tokens = budget(config?.thinkingBudget, ceiling)
    if (api === "gemini" && tokens !== undefined)
      return { id, settings: { thinkingConfig: { includeThoughts: tokens !== 0, thinkingBudget: tokens } } }
    return
  }
  if (api === "alibaba") {
    const enabled = settings?.enableThinking
    if (typeof enabled !== "boolean") return
    const tokens = budget(settings?.thinkingBudget, ceiling)
    if (settings?.thinkingBudget !== undefined && tokens === undefined) return
    return {
      id,
      settings: {
        enableThinking: enabled,
        ...(tokens !== undefined && { thinkingBudget: tokens }),
        ...(effort && { reasoningEffort: id }),
      },
    }
  }
  const thinking = settings?.thinking
  if (thinking && (api === "messages" || api === "minimax" || api === "zai" || api === "moonshotai")) {
    const type = thinking.type
    if (type !== "enabled" && type !== "disabled" && type !== "adaptive") return
    const tokens = budget(thinking.budgetTokens, ceiling)
    if (thinking.budgetTokens !== undefined && (tokens === undefined || tokens < 1024)) return
    return {
      id,
      settings: {
        thinking: {
          type,
          ...(tokens !== undefined && { budgetTokens: tokens }),
          ...(thinking.display === "summarized" && { display: "summarized" }),
          ...(thinking.clear_thinking === false && { clear_thinking: false }),
        },
        ...(settings?.effort === id && efforts.has(id) && { effort: id }),
        ...(effort && { reasoningEffort: id }),
      },
    }
  }
  if (effort) return { id, settings: { reasoningEffort: id } }
}

export function mappedVariants(
  api: Protocol,
  model: Model.Info,
  from: Protocol | undefined,
  source: Model.Info,
): Model.Variant[] | undefined {
  const current = model.variants
  // 部分网关只公布目录的子集。保留这些限制，以及已经定制的请求参数。
  if (current.length) {
    if (current.length !== source.variants.length || current.some((v, i) => v.id !== source.variants[i]?.id)) return
    if (!current.every((v) => generated(api, v))) return
  } else if (model.family || model.time.released) {
    return
  }

  if (api === "chat" && from === "openrouter" && source.modelID === "xiaomi/mimo-v2.6-pro") {
    const off = source.variants.find((v) => v.id === "none" && v.settings?.reasoning?.enabled === false)
    const on = source.variants.find((v) => v.id === "thinking" && v.settings?.reasoning?.enabled === true)
    if (!off || !on) return
    return [
      { id: off.id, body: { thinking: { type: "disabled" } } },
      { id: on.id, body: { thinking: { type: "enabled" } } },
    ]
  }
  const chat = api === "chat" && (from === "responses" || from === "deepseek" || from === "moonshotai")
  const google = api === "gemini" && from === "interactions"
  if (!from || (api !== from && !chat && !google)) return
  const target = chat && from === "deepseek" ? "deepseek" : api
  const result: Model.Variant[] = []
  const limit = model.limit.output
  const paired = source.variants.some((v) => v.id === "max")
  for (const variant of source.variants) {
    // 特殊运行模式需要网关明确支持，可由后置的用户配置开启。
    if (variant.id === "persistent" || variant.id === "ultra") continue
    if (chat && from === "responses" && variant.id === "max" && separateChatLevels.test(source.modelID)) continue
    // 与引擎的预算档位一致，输出上限变小时 High 仍为 Max 的约一半。
    const ceiling = paired && variant.id === "high" ? Math.floor(limit / 2) : limit - 1
    const mapped = nativeVariant(target, variant, ceiling)
    if (!mapped) return
    result.push(mapped)
  }
  return result.length ? result : undefined
}
