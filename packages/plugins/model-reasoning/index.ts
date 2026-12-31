import type { Plugin } from "@opencode/plugin"
import { isDeepStrictEqual } from "node:util"
import { mappedVariants } from "./mapping"
import { catalog, protocol } from "./rules"

export default {
  id: "imoy.model-reasoning",
  async setup(ctx) {
    // 每个 Location 在加载用户配置前记录已有供应商，保留其专属插件的决定。
    let existing = new Set<string>()
    await ctx.provider.transform((editor) => {
      existing = new Set(editor.list().map(({ provider }) => provider.id))
    })

    await ctx.model.transform((editor) => {
      for (const { provider, models, sourceConnection } of editor.provider.list()) {
        if (existing.has(provider.id) || sourceConnection || provider.activation !== "enabled") continue
        for (const entry of models.values()) {
          if (!entry.enabled || (entry.type ?? "chat") !== "chat") continue
          const api = protocol(entry.package ?? provider.package)
          if (!api) continue
          const { maker, name } = catalog(api, entry.modelID)
          if (provider.canonical && provider.canonical !== maker) continue
          const template = editor.provider.get(maker)
          const source = template?.models.get(name)
          if (!template || !source?.enabled || (source.type ?? "chat") !== "chat" || !source.variants.length) continue
          const model = editor.get(provider.id, entry.id)
          if (!model?.enabled || model.modelID !== entry.modelID || model.package !== entry.package) continue
          if (!isDeepStrictEqual(model.variants, entry.variants)) continue
          const from = protocol(source.package ?? template.provider.package)
          const variants = mappedVariants(api, model, from, source)
          if (!variants || isDeepStrictEqual(variants, model.variants)) continue
          editor.update(provider.id, entry.id, (draft) => {
            draft.variants = variants
          })
        }
      }
    })
  },
} satisfies Plugin.Plugin
