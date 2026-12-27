import type { ResolvedMode } from "./machine"
import type { ThemeSwatchColors } from "./swatch"
import { BUNDLED_THEME_SWATCHES } from "./swatches.gen"

export type {
  DesktopTheme,
  ThemePaletteColors,
  ThemeSeedColors,
  ThemeVariant,
  HexColor,
  OklchColor,
  ResolvedTheme,
  ColorValue,
  CssVarRef,
  V2ColorValue,
  ResolvedV2Theme,
} from "./types"

export {
  hexToRgb,
  rgbToHex,
  hexToOklch,
  oklchToHex,
  rgbToOklch,
  oklchToRgb,
  generateScale,
  generateNeutralScale,
  fitOklch,
  blend,
  mixColors,
  shift,
  withAlpha,
} from "./color"

export { resolveThemeVariant, themeToCss } from "./resolve"

export { resolveThemeVariantV2, resolveThemeV2, themeV2ToCss, generateV2Primitives } from "./v2/resolve"

export { BUNDLED_THEME_SWATCHES }
export { resolveThemeSwatch, type ThemeSwatchColors } from "./swatch"

export * from "./machine"

const bundledSwatchMap = new Map<string, { readonly dark: ThemeSwatchColors; readonly light: ThemeSwatchColors }>(
  Object.entries(BUNDLED_THEME_SWATCHES),
)

export function getBundledThemeSwatch(id: string, mode: ResolvedMode): ThemeSwatchColors | undefined {
  return bundledSwatchMap.get(id)?.[mode]
}
