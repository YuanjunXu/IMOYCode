#!/usr/bin/env bun
import { copyFileSync, mkdirSync } from "node:fs"
import { join } from "node:path"
import { compare, engine, files, output, publish, root, runBun, temporary } from "./workspace"

const args = process.argv.slice(2)
if (args.some((arg) => arg !== "--check" && arg !== "--rust")) {
  throw new Error("bun run client:generate [--check] [--rust]")
}
const check = args.includes("--check")
const rust = args.includes("--rust")
if (rust && !Bun.which("rustfmt")) throw new Error("生成 Rust 接口需要 rustfmt")

await temporary(async (dir) => {
  const client = join(dir, "client")
  const scripts = join(client, "script")
  mkdirSync(scripts, { recursive: true })
  // 使用引擎自带的生成器，隔离它基于 import.meta.url 的写入路径。
  copyFileSync(join(engine, "client/script/generate.ts"), join(scripts, "generate.ts"))
  runBun(client, "script/generate.ts")
  const ts = join(client, "src")
  const gui = join(dir, "plugin/gui-experimental")
  mkdirSync(join(gui, "types"), { recursive: true })
  copyFileSync(join(engine, "plugin/gui-experimental/tsconfig.json"), join(gui, "tsconfig.json"))
  for (const file of ["opencode.d.ts", "plugin.schema.json", "types/plugin.d.ts", "types/ui.d.ts"]) {
    copyFileSync(join(root, "packages/desktop/plugins", file), join(gui, file))
  }
  const native = join(dir, "cli-rs")
  if (rust) {
    for (const file of ["api", "flags", "plugin-types-ts"]) {
      runBun(dir, join(import.meta.dir, "api/gen", file + ".ts"), native)
    }
  }

  if (check) {
    for (const path of ["promise/generated", "effect/generated", "effect/api"]) {
      compare(join(ts, path), join(engine, "client/src", path))
    }
    console.log(`TypeScript 客户端与引擎一致，共 ${files(ts).length} 个文件`)
    if (rust) compare(native, join(output, "cli-rs"))
    return
  }
  publish(ts, join(output, "client/src"))
  publish(gui, join(output, "plugin/gui-experimental"))
  if (rust) publish(native, join(output, "cli-rs"))
})
