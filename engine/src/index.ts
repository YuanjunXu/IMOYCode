import type { OpenCode } from "@opencode/sdk"
import { databasePath } from "./database"
import product from "../../package.json"
import { roots } from "../../packages/product/paths"

export type EngineOptions = Pick<OpenCode.CreateOptions, "config" | "fetch" | "fs" | "models" | "plugins"> & {
  database?: string
}

export async function openEngine({ database, ...options }: EngineOptions = {}) {
  // 上游模块首次加载时会固定数据和锁目录。
  if (typeof Bun !== "undefined") await import("../../packages/product/preload")
  const { Global } = await import("@opencode/util/global")
  const expected = roots()
  for (const key of ["data", "config", "cache", "state", "tmp", "bin", "log"] as const) {
    if (Global.Path[key] !== expected[key]) {
      throw new Error(`IMOY 的 ${key} 目录未生效，请在导入 OpenCode 前加载 packages/product/preload.ts`)
    }
  }
  const { OpenCode } = await import("@opencode/sdk")
  return OpenCode.create({
    ...options,
    app: { name: product.name, version: product.version, channel: "local" },
    database: { path: database ?? databasePath(Global.Path.data) },
  })
}
