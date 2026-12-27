#!/usr/bin/env bun
import { readThemeTokens } from "../../../../design/script/tokens"

export function desktopPalette(source = readThemeTokens()) {
  const { palette, root: fixed } = source
  function colors(mode: "light" | "dark") {
    const tokens = new Map(source[mode])
    for (const [key, value] of fixed) {
      if (key.startsWith("avatar-") && !tokens.has(key)) tokens.set(key, value)
    }
    const result: Record<string, string> = {}
    for (const key of [...tokens.keys()].sort()) {
      let value = tokens.get(key)
      const seen = new Set<string>()
      while (value) {
        const ref = value.match(/^var\(--v2-([a-z0-9-]+)\)$/)?.[1]
        if (!ref) break
        if (palette.has(ref)) {
          value = ref
          break
        }
        if (seen.has(ref) || !tokens.has(ref)) throw new Error("无效的颜色引用 " + mode + "/" + key + " -> " + ref)
        seen.add(ref)
        value = tokens.get(ref)
      }
      // 阴影和复合颜色由 Rune 绘制。
      if (value && (palette.has(value) || /^#[0-9a-f]{3,8}$/i.test(value))) result[key] = value
    }
    if (!result["background-bg-base"]) throw new Error("缺少背景色 " + mode)
    return result
  }
  return {
    name: "OpenCode",
    blend: { mode: "srgb", over: "background-bg-base" },
    palette: Object.fromEntries(palette),
    light: colors("light"),
    dark: colors("dark"),
    numbers: { "radius-panel": 10, "radius-row": 6, "inset-shell": 8, "container-session": 744 },
  }
}

if (import.meta.main) console.log(JSON.stringify(desktopPalette(readThemeTokens(process.argv[2])), null, 1))
