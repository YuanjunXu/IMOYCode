import { OpenCode } from "@opencode/sdk"
import { Global } from "@opencode/util/global"
import { databasePath } from "./database"
import product from "../../package.json"

export type EngineOptions = Pick<OpenCode.CreateOptions, "config" | "fetch" | "fs" | "models" | "plugins"> & {
  database?: string
}

export function openEngine({ database, ...options }: EngineOptions = {}) {
  return OpenCode.create({
    ...options,
    app: { name: product.name, version: product.version, channel: "local" },
    database: { path: database ?? databasePath(Global.Path.data) },
  })
}
