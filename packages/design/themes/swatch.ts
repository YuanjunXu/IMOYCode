import { contrastRatio, hexToOklch, oklchToHex } from "./color"
import type { ResolvedMode } from "./machine"
import type { DesktopTheme, HexColor, ResolvedV2Theme } from "./types"
import { resolveThemeVariantV2 } from "./v2/resolve"

export type ThemeSwatchColors = {
  readonly sidebar: string
  readonly stage: string
  readonly surface: string
  readonly primary: string
  readonly accent: string
}

const MIN_SWATCH_CONTRAST = 3.2

const swatchCache = new WeakMap<DesktopTheme, Partial<Record<ResolvedMode, ThemeSwatchColors>>>()

function normalizeHex(value: string | undefined): HexColor | undefined {
  if (!value) return undefined

  const trimmed = value.trim()

  if (/^#[0-9a-fA-F]{6,8}$/.test(trimmed)) return `#${trimmed.slice(1, 7).toLowerCase()}`

  if (/^#[0-9a-fA-F]{3,4}$/.test(trimmed)) {
    const r = trimmed[1].toLowerCase()
    const g = trimmed[2].toLowerCase()
    const b = trimmed[3].toLowerCase()

    return `#${r}${r}${g}${g}${b}${b}`
  }

  return undefined
}

function resolveTokenHex(tokens: ResolvedV2Theme, key: string, fallback: HexColor): HexColor {
  let current = tokens[key]

  for (let i = 0; i < 6 && current?.startsWith("var(--"); i++) {
    current = tokens[current.slice(6, -1)]
  }

  return normalizeHex(current) ?? fallback
}

function ensureSwatchContrast(color: HexColor, background: HexColor): HexColor {
  if (contrastRatio(color, background) >= MIN_SWATCH_CONTRAST) return color

  const base = hexToOklch(color)
  const goLighter = hexToOklch(background).l < 0.55

  let lo = goLighter ? base.l : 0
  let hi = goLighter ? 1 : base.l

  for (let i = 0; i < 18; i++) {
    const mid = (lo + hi) / 2
    const passes = contrastRatio(oklchToHex({ l: mid, c: base.c, h: base.h }), background) >= MIN_SWATCH_CONTRAST

    if (goLighter) {
      hi = passes ? mid : hi
      lo = passes ? lo : mid

      continue
    }

    lo = passes ? mid : lo
    hi = passes ? hi : mid
  }

  const nudged = oklchToHex({ l: goLighter ? hi : lo, c: base.c, h: base.h })

  if (contrastRatio(nudged, background) >= MIN_SWATCH_CONTRAST) return nudged

  return goLighter ? "#ffffff" : "#000000"
}

function computeThemeSwatch(theme: DesktopTheme, mode: ResolvedMode): ThemeSwatchColors {
  const isDark = mode === "dark"
  const variant = isDark ? theme.dark : theme.light
  const tokens = resolveThemeVariantV2(variant, isDark)

  const stage = resolveTokenHex(tokens, "v2-background-bg-base", isDark ? "#171a21" : "#ffffff")
  const sidebar = resolveTokenHex(tokens, "v2-background-bg-deep", stage)
  const surface = resolveTokenHex(tokens, "v2-background-bg-layer-03", sidebar)
  const bgAccent = resolveTokenHex(tokens, "v2-background-bg-accent", isDark ? "#2997ff" : "#0066ff")
  if (variant.v2Overrides?.["v2-background-bg-accent"]) {
    return {
      sidebar,
      stage,
      surface,
      primary: bgAccent,
      accent: resolveTokenHex(tokens, "v2-text-text-accent", bgAccent),
    }
  }

  const palette = variant.palette ?? variant.seeds
  const paletteAccent = "accent" in palette ? palette.accent : undefined

  const rawPrimary = normalizeHex(palette.primary) ?? normalizeHex(palette.interactive) ?? bgAccent
  const rawAccent =
    [paletteAccent, palette.info, palette.error, palette.warning, palette.success]
      .map((candidate) => normalizeHex(candidate))
      .find((candidate): candidate is HexColor => candidate !== undefined && candidate !== rawPrimary) ?? rawPrimary
  const primary = ensureSwatchContrast(rawPrimary, stage)
  const accent = ensureSwatchContrast(rawAccent, stage)

  return { sidebar, stage, surface, primary, accent }
}

export function resolveThemeSwatch(theme: DesktopTheme, mode: ResolvedMode): ThemeSwatchColors {
  const cached = swatchCache.get(theme)
  const existing = cached?.[mode]

  if (existing) return existing

  const swatch = computeThemeSwatch(theme, mode)
  const entry = cached ?? {}
  entry[mode] = swatch
  swatchCache.set(theme, entry)

  return swatch
}
