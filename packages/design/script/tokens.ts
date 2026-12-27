import { readFileSync } from "node:fs"
import { join } from "node:path"

function declarations(css: string) {
  const items = css.matchAll(/--v2-([a-z0-9-]+):\s*([^;]+);/g)
  return new Map(Array.from(items, ([, key, value]) => [key, value.trim().replace(/\s+/g, " ")] as const))
}

export function readThemeTokens(dir = join(import.meta.dir, "../tokens")) {
  const css = (name: string) => readFileSync(join(dir, name), "utf8").replace(/\/\*[\s\S]*?\*\//g, "")
  const palette = declarations(css("colors.css"))
  const source = css("theme.css")

  function block(selector: string) {
    const start = source.indexOf(selector)
    const body = source.slice(start + selector.length).match(/^\s*\{([^{}]*)\}/)
    if (start < 0 || !body) throw new Error("无法读取配色块 " + selector)
    return declarations(body[1])
  }

  return {
    palette,
    root: block(":root"),
    light: block('[data-color-scheme="light"]'),
    dark: block('[data-color-scheme="dark"]'),
  }
}

export function defaultOverrides(tokens: ReturnType<typeof readThemeTokens>, colors: Record<string, string>) {
  function mode(source: Map<string, string>) {
    const result = { ...colors }
    for (const [key, value] of source) {
      if (key !== "avatar-fg" && key !== "font-family-sans") result["v2-" + key] = value
    }
    return result
  }
  return { light: mode(tokens.root), dark: mode(tokens.dark) }
}
