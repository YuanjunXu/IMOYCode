#!/usr/bin/env bun
import { resolve as resolvePath } from "node:path"
import { readPresets } from "@imoy/design/themes/presets"
import {
  DEFAULT_THEME_ID,
  resolveThemeVariant,
  resolveThemeVariantV2,
  type DesktopTheme,
} from "@imoy/design/themes"

const V2 = [
  "background-bg-base",
  "background-bg-deep",
  "background-bg-layer-01",
  "background-bg-layer-02",
  "background-bg-layer-03",
  "background-bg-layer-04",
  "background-bg-contrast",
  "background-bg-accent",
  "background-bg-button-neutral",
  "background-bg-icon-button-contrast",
  "background-bg-inverse",
  "background-bg-code-path",
  "text-text-base",
  "text-text-muted",
  "text-text-faint",
  "text-text-accent",
  "text-text-accent-hover",
  "text-text-inverse",
  "text-text-contrast",
  "text-text-code-accent",
  "text-text-code-path",
  "icon-icon-base",
  "icon-icon-muted",
  "icon-icon-faint",
  "icon-icon-contrast",
  "icon-icon-inverse",
  "icon-icon-accent",
  "icon-icon-accent-hover",
  "border-border-base",
  "border-border-muted",
  "border-border-strong",
  "border-border-inverse",
  "border-border-focus",
  "overlay-simple-overlay-hover",
  "overlay-simple-overlay-pressed",
  "overlay-simple-overlay-contrast-hover",
  "overlay-simple-overlay-contrast-pressed",
  "overlay-simple-overlay-scrim",
  "state-bg-info",
  "state-fg-info",
  "state-border-info",
  "state-bg-success",
  "state-fg-success",
  "state-border-success",
  "state-bg-danger",
  "state-fg-danger",
  "state-border-danger",
  "state-bg-warning",
  "state-fg-warning",
  "state-border-warning",
  "agent-plan-solid",
  "agent-build-solid",
  "agent-explore-solid",
  "agent-review-solid",
  "agent-writer-solid",
  "illustration-illustration-layer-01",
  "illustration-illustration-layer-02",
  "illustration-illustration-layer-03",
  "blue-400",
  "blue-500",
  "blue-700",
  "blue-1100",
  "grey-300",
  "grey-500",
  "grey-700",
  "grey-800",
  "red-900",
  "yellow-900",
]
const V1 = [
  "text-stronger",
  "text-strong",
  "text-base",
  "text-weak",
  "background-stronger",
  "surface-raised-stronger-non-alpha",
  "surface-raised-base-hover",
  "icon-base",
  "icon-weak-base",
  "icon-warning-base",
  "icon-interactive-base",
  "syntax-comment",
  "syntax-string",
  "syntax-keyword",
  "syntax-primitive",
  "syntax-property",
  "syntax-type",
  "syntax-constant",
  "syntax-punctuation",
  "syntax-operator",
  "syntax-regexp",
  "syntax-info",
  "syntax-variable",
  "syntax-diff-add",
  "syntax-diff-delete",
]

function hex(v: string): string {
  const s = v.trim().toLowerCase()
  if (/^#[0-9a-f]{8}$/.test(s)) return s
  if (/^#[0-9a-f]{6}$/.test(s)) return `${s}ff`
  if (/^#[0-9a-f]{3}$/.test(s)) return `#${[...s.slice(1)].map((c) => c + c).join("")}ff`
  const m = s.match(/^rgba?\(\s*([\d.]+)[,\s]+([\d.]+)[,\s]+([\d.]+)(?:[,\s/]+([\d.]+%?))?\s*\)$/)
  if (m) {
    const a = m[4] === undefined ? 1 : m[4].endsWith("%") ? parseFloat(m[4]) / 100 : parseFloat(m[4])
    const b = (n: number) =>
      Math.round(Math.max(0, Math.min(255, n)))
        .toString(16)
        .padStart(2, "0")
    return `#${b(+m[1])}${b(+m[2])}${b(+m[3])}${b(a * 255)}`
  }
  throw new Error(`not a colour: ${v}`)
}

function resolve(tokens: Record<string, string>, key: string, seen = new Set<string>()): string {
  const v = tokens[key]
  if (v === undefined) {
    const alpha = key.startsWith("v2-alpha-") ? key.slice(3) : key
    if (alpha.startsWith("alpha-")) return alpha
    throw new Error(`missing token ${key}`)
  }
  const ref = v.match(/^var\(--([a-z0-9-]+)\)$/)
  if (!ref) return hex(v)
  const name = ref[1]
  if (seen.has(name)) throw new Error(`cycle at ${name}`)
  seen.add(name)
  return resolve(tokens, name, seen)
}

export function desktopThemes(presets: DesktopTheme[]) {
  return presets
    .toSorted((a, b) => Number(b.id === DEFAULT_THEME_ID) - Number(a.id === DEFAULT_THEME_ID))
    .map((theme) => {
      const { id, name } = theme
      const mode = (dark: boolean) => {
        const variant = dark ? theme.dark : theme.light
        // V2 覆盖部分 V1 颜色，默认主题的 V2 颜色由 theme.json 提供。
        const combined = { ...resolveThemeVariant(variant, dark), ...resolveThemeVariantV2(variant, dark) }
        const out: Record<string, string> = {}
        if (id !== DEFAULT_THEME_ID) for (const k of V2) out[k] = resolve(combined, `v2-${k}`)
        for (const k of V1) out[k] = resolve(combined, k)
        return out
      }
      return { id, name, light: mode(false), dark: mode(true) }
    })
}

if (import.meta.main) {
  const dir = process.argv[2] ? resolvePath(process.argv[2]) : undefined
  console.log(JSON.stringify(desktopThemes(readPresets(dir)), null, 1))
}
