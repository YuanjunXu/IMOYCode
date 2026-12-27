#!/usr/bin/env bun
import { copyFileSync, mkdirSync } from "node:fs"
import { join, resolve } from "node:path"
import { compare, engine, files, output, publish, runBun, temporary } from "./workspace"

const args = process.argv.slice(2)
const check = args.includes("--check")
const options = args.filter((arg) => arg !== "--check")
if (options.length && (options[0] !== "--from-models-dev" || options.length > 2 || options[1]?.startsWith("--"))) {
  throw new Error("bun run catalog:sync [--check] [--from-models-dev [文件或 HTTPS 地址]]")
}
const source = options[1]
const input =
  options.length === 0
    ? [join(engine, "core/src/models-dev/snapshot.txt")]
    : source
      ? [source.startsWith("https://") ? source : resolve(source)]
      : []

await temporary(async (dir) => {
  const ai = join(dir, "ai")
  const native = join(dir, "ai-rs")
  for (const path of [ai, native]) mkdirSync(join(path, "script"), { recursive: true })
  copyFileSync(join(engine, "ai/script/catalog.ts"), join(ai, "script/catalog.ts"))
  copyFileSync(join(import.meta.dir, "catalog/sync-catalog.ts"), join(native, "script/sync-catalog.ts"))
  runBun(ai, "script/catalog.ts", ...input)
  const ts = join(ai, "src/providers/catalog")
  const rust = join(native, "crates/opencode-ai/catalog")
  compare(ts, rust)
  for (const file of files(ts)) {
    const data = await Bun.file(join(ts, file)).json()
    if (!Object.keys(data).length) throw new Error("模型目录为空 " + file)
  }
  if (check) {
    compare(ts, join(engine, "ai/src/providers/catalog"))
    console.log("模型目录与引擎一致，已核对 " + files(ts).join("、"))
    return
  }
  publish(ts, join(output, "ai/src/providers/catalog"))
  publish(rust, join(output, "ai-rs/crates/opencode-ai/catalog"))
})
