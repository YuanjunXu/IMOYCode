import { existsSync, readdirSync, readFileSync } from "node:fs"
import { join } from "node:path"
import { DEFAULT_THEME_ID } from "./machine"
import type { DesktopTheme } from "./types"

const order = [DEFAULT_THEME_ID, "indigo", "green", "orange", "red", "graphite", "cream"]

export function readPresets(dir = import.meta.dir) {
  const presets = join(dir, existsSync(join(dir, "presets")) ? "presets" : "themes")
  const ids = readdirSync(presets)
    .filter((f) => f.endsWith(".json"))
    .map((f) => f.slice(0, -5))
    .sort((a, b) => order.indexOf(a) - order.indexOf(b) || a.localeCompare(b))
  if (!ids.includes(DEFAULT_THEME_ID)) throw new Error("缺少默认主题 " + DEFAULT_THEME_ID)
  return ids.map((id) => {
    const theme: DesktopTheme = JSON.parse(readFileSync(join(presets, id + ".json"), "utf8"))
    if (!/^[a-z0-9-]+$/.test(id) || theme.id !== id || !theme.name?.trim() || !theme.light || !theme.dark) {
      throw new Error("主题文件名、名称或明暗配置无效 " + id)
    }
    return theme
  })
}
