import { createHash } from "node:crypto"
import { existsSync, mkdirSync, writeFileSync } from "node:fs"
import { join, resolve } from "node:path"
import { roots } from "./paths"

// 便携版没有系统安装记录。卸载时只检查入口是否仍在，不按记录中的路径删除文件。
export function rememberClient(kind: "cli" | "web", entry: string) {
  if (process.platform !== "win32") return
  const path = resolve(entry)
  if (!existsSync(path)) return
  const key = createHash("sha256").update(path.toLowerCase()).digest("hex")
  const directory = join(roots().state, "clients")
  const marker = join(directory, `${kind}-${key}.path`)
  if (existsSync(marker)) return
  try {
    mkdirSync(directory, { recursive: true })
    writeFileSync(marker, path, { flag: "wx" })
  } catch {
    // 只读环境下仍可启动。
  }
}
