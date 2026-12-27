import { resolve } from "node:path"

// 引擎生成器按上游相对路径加载此模块。
export async function syncCatalogs({ providers }: { providers: readonly string[] }) {
  const src = resolve(import.meta.dir, "../../ai/src/providers/catalog")
  const dst = resolve(import.meta.dir, "../crates/opencode-ai/catalog")
  for (const provider of providers) {
    const file = provider + ".json"
    await Bun.write(resolve(dst, file), Bun.file(resolve(src, file)))
  }
}
