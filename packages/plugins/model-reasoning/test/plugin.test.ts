import { expect, test } from "bun:test"
import { copyFile, mkdir, mkdtemp, rm, writeFile } from "node:fs/promises"
import { tmpdir } from "node:os"
import { join } from "node:path"
import manifest from "../package.json"

const astra = "gpt-6.3-astra"
const levels = ["low", "medium", "high", "xhigh"]
const full = [...levels, "max"]

function provider(api: string, models: Record<string, object>, format?: string) {
  return {
    package: "@opencode/ai/providers/" + api,
    settings: { baseURL: "https://" + api.replaceAll("/", "-") + ".invalid/v1", apiKey: "fixture" },
    models,
    ...(format && { discovery: { format } }),
  }
}

test("目录插件按协议修正发现结果，保留配置、隔离项目并使用正确的请求参数", async () => {
  const root = await mkdtemp(join(tmpdir(), "imoy-reasoning-"))
  const directory = join(root, ".imoy", "config")
  const saved = { ...process.env }
  try {
    for (const key of Object.keys(process.env)) {
      if (/^(IMOY_|XDG_(DATA|CONFIG|STATE|CACHE)_HOME$)|_API_KEY$/.test(key)) delete process.env[key]
    }
    process.env.IMOY_TEST_HOME = root
    process.env.IMOY_DISABLE_MODELS_FETCH = "1"
    const { openEngine } = await import("@imoycode/engine")
    const installed = join(directory, "plugins", "model-reasoning")
    await mkdir(installed, { recursive: true })
    for (const file of ["package.json", ...manifest.files]) {
      await copyFile(join(import.meta.dir, "..", file), join(installed, file))
    }
    const providers = {
      relay: provider("openai", { [astra]: { settings: { reasoningEffort: "medium" } } }, "openai"),
      completions: provider("openai/chat", {}, "openai"),
      limited: provider("openai-compatible", {}, "openrouter"),
      balanced: provider("openai/responses", {}, "litellm"),
      manual: provider("openai-compatible/responses", { ["openai/" + astra]: {} }),
      router: provider("openrouter", { ["openai/" + astra]: {} }),
      compatible: provider("openai-compatible", { "deepseek-v4-pro": {}, "mimo-v2.6-pro": {}, "kimi-k3": {} }),
      pinned: provider("openai", {
        [astra]: { capabilities: { reasoning: { supported: true, effort: ["low", "disabled"] } } },
        "gpt-5.6-sol": { capabilities: { reasoning: { supported: false } } },
        "gpt-6.2-astra": { variants: [{ id: "high", settings: { reasoningSummary: "detailed" } }] },
      }),
      claude: provider("anthropic-compatible", { "claude-opus-5.6": {}, "claude-haiku-4-5": {} }),
      gemini: provider("google", { "gemini-3.1-pro-preview": {}, "gemini-2.5-flash-lite": {} }),
      ds: provider("deepseek", { "deepseek-v4-pro": {} }),
      qwen: provider("alibaba/chat", { "qwen3.6-plus": { limit: { output: 8192 } } }),
      kimi: provider("moonshot/chat", { "kimi-k3": {} }),
      glm: provider("zai/chat", { "glm-5.2": {} }),
      mini: provider("minimax", { "MiniMax-M3": {} }),
    }
    await writeFile(join(directory, "imoy.json"), JSON.stringify({ providers }))
    const requests: unknown[] = []
    const lists: string[] = []
    await using sdk = await openEngine({
      config: { directory, project: true, claude: false },
      models: { fetch: false },
      fs: { filewatcher: false },
      fetch: async (input, init) => {
        const request = new Request(input, init)
        const url = new URL(request.url)
        if (!url.hostname.endsWith(".invalid")) return new Response(null, { status: 403 })
        if (url.pathname === "/v1/model/info") {
          lists.push(url.hostname)
          return Response.json({
            data: [
              ["low", "medium", "high"],
              ["medium", "high", "max"],
            ].map((efforts) => ({
              model_name: astra,
              model_info: { supports_reasoning: true, reasoning_effort_levels: efforts },
            })),
          })
        }
        if (url.pathname === "/v1/models") {
          lists.push(url.hostname)
          if (url.hostname === "openai-compatible.invalid")
            return Response.json({
              data: [
                { id: astra, reasoning: { supported_efforts: ["low", "high"] } },
                { id: "gpt-5.6-sol", supported_parameters: ["tools"] },
              ],
            })
          return Response.json({ data: [{ id: astra }, { id: "unknown-model" }] })
        }
        requests.push(await request.json())
        return Response.json({ error: { message: "fixture captured" } }, { status: 400 })
      },
    })

    const load = async (path: string) => {
      const location = { directory: path }
      for await (const event of sdk.events.subscribe({ signal: AbortSignal.timeout(10_000) })) {
        if (!["server.connected", "model.updated", "plugin.updated", "provider.updated"].includes(event.type)) continue
        const models = (await sdk.model.list({ location })).data
        const find = (providerID: keyof typeof providers, id = astra) =>
          models.find((m) => m.providerID === providerID && m.id === id)
        if (!find("relay", "unknown-model") || !find("completions") || !find("limited") || !find("balanced")) continue
        return find
      }
      throw new Error("模型发现未完成")
    }
    const find = await load(directory)
    expect(lists.sort()).toEqual([
      "openai-chat.invalid",
      "openai-compatible.invalid",
      "openai-responses.invalid",
      "openai.invalid",
    ])
    expect(find("relay")?.variants.map((v) => v.id)).toEqual(full)
    expect(find("relay")?.settings?.reasoningEffort).toBe("medium")
    expect(find("relay", "unknown-model")?.variants).toEqual([])
    expect(find("completions")?.variants.map((v) => v.id)).toEqual(levels)
    expect(find("limited")?.variants.map((v) => v.id)).toEqual(["low", "high"])
    expect(find("limited", "gpt-5.6-sol")?.variants).toEqual([])
    expect(find("balanced")?.variants.map((v) => v.id)).toEqual(["medium", "high"])
    expect(find("manual", "openai/" + astra)?.variants.map((v) => v.id)).toEqual(full)
    expect(find("pinned")?.variants.map((v) => v.id)).toEqual(["low", "persistent"])
    expect(find("pinned")?.variants[1]?.settings?.reasoningEffort).toBe("disabled")
    expect(find("pinned", "gpt-5.6-sol")?.variants).toEqual([])
    expect(find("pinned", "gpt-6.2-astra")?.variants.find((v) => v.id === "high")?.settings).toMatchObject({
      reasoningEffort: "high",
      reasoningSummary: "detailed",
    })
    expect(find("ds", "deepseek-v4-pro")?.variants.map((v) => v.id)).toEqual(["none", "low", "high", "max"])
    expect(find("compatible", "kimi-k3")?.variants.map((v) => v.id)).toEqual(["low", "high", "max"])
    expect(find("qwen", "qwen3.6-plus")?.variants.map((v) => v.settings?.thinkingBudget)).toEqual([
      undefined,
      4096,
      8191,
    ])

    const send = async (providerID: keyof typeof providers, id: string, variant: string) => {
      await expect(
        sdk.experimental.generate.text({ model: { providerID, id, variant }, prompt: "test" }),
      ).rejects.toMatchObject({ _tag: "ProviderRequestError", status: 400 })
      expect(requests).toHaveLength(1)
      return requests.pop()
    }
    expect(await send("relay", astra, "max")).toMatchObject({ reasoning: { effort: "max" } })
    const chat = await send("completions", astra, "xhigh")
    expect(chat).toMatchObject({ reasoning_effort: "xhigh" })
    expect(chat).not.toHaveProperty("reasoning")
    expect(await send("router", "openai/" + astra, "max")).toMatchObject({ reasoning: { effort: "max" } })
    expect(await send("compatible", "deepseek-v4-pro", "low")).toMatchObject({
      thinking: { type: "enabled" },
      reasoning_effort: "low",
    })
    expect(await send("compatible", "mimo-v2.6-pro", "none")).toMatchObject({ thinking: { type: "disabled" } })
    expect(await send("claude", "claude-opus-5.6", "max")).toMatchObject({
      thinking: { type: "adaptive" },
      output_config: { effort: "max" },
    })
    expect(await send("claude", "claude-haiku-4-5", "high")).toMatchObject({
      thinking: { type: "enabled", budget_tokens: expect.any(Number) },
    })
    expect(await send("gemini", "gemini-3.1-pro-preview", "medium")).toMatchObject({
      generationConfig: { thinkingConfig: { thinkingLevel: "medium" } },
    })
    expect(await send("gemini", "gemini-2.5-flash-lite", "high")).toMatchObject({
      generationConfig: { thinkingConfig: { thinkingBudget: expect.any(Number) } },
    })
    expect(await send("ds", "deepseek-v4-pro", "none")).toMatchObject({ thinking: { type: "disabled" } })
    expect(await send("ds", "deepseek-v4-pro", "high")).toMatchObject({
      thinking: { type: "enabled" },
      reasoning_effort: "high",
    })
    expect(await send("qwen", "qwen3.6-plus", "high")).toMatchObject({
      enable_thinking: true,
      thinking_budget: expect.any(Number),
    })
    expect(await send("kimi", "kimi-k3", "max")).toMatchObject({ reasoning_effort: "max" })
    expect(await send("glm", "glm-5.2", "high")).toMatchObject({
      thinking: { type: "enabled" },
      reasoning_effort: "high",
    })
    expect(await send("mini", "MiniMax-M3", "thinking")).toMatchObject({ thinking: { type: "adaptive" } })

    const project = join(root, "project")
    await mkdir(project)
    const override = { capabilities: { reasoning: { supported: true, effort: ["high"] } } }
    await writeFile(
      join(project, "imoy.json"),
      JSON.stringify({ providers: { relay: { models: { [astra]: override } } } }),
    )
    expect((await load(project))("relay")?.variants.map((v) => v.id)).toEqual(["high"])
    expect((await load(directory))("relay")?.variants.map((v) => v.id)).toEqual(full)
    await writeFile(join(project, "imoy.json"), "{}")
    await sdk.location.reload()
    expect((await load(project))("relay")?.variants.map((v) => v.id)).toEqual(full)
  } finally {
    for (const key of Object.keys(process.env)) if (!(key in saved)) delete process.env[key]
    Object.assign(process.env, saved)
    await rm(root, { recursive: true, force: true, maxRetries: 3 })
  }
}, 30_000)
