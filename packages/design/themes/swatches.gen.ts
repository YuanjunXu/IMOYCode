// 由 design:build 生成。

import type { ThemeSwatchColors } from "./swatch"

export const BUNDLED_THEME_SWATCHES = {
  "oc-2": {
    dark: { sidebar: "#091019", stage: "#171a21", surface: "#0b3a69", primary: "#2997ff", accent: "#55b7ff" },
    light: { sidebar: "#f2f8ff", stage: "#ffffff", surface: "#c3e1ff", primary: "#0066ff", accent: "#0058de" },
  },
  indigo: {
    dark: { sidebar: "#0e0e19", stage: "#171a21", surface: "#38266e", primary: "#9978ff", accent: "#b29aff" },
    light: { sidebar: "#f8f5ff", stage: "#ffffff", surface: "#e1d3ff", primary: "#602bff", accent: "#5714ed" },
  },
  green: {
    dark: { sidebar: "#091112", stage: "#171a21", surface: "#06452c", primary: "#21da70", accent: "#4bea8d" },
    light: { sidebar: "#f0fef4", stage: "#ffffff", surface: "#b9f9cf", primary: "#00c65a", accent: "#007e35" },
  },
  orange: {
    dark: { sidebar: "#110f0e", stage: "#171a21", surface: "#532d07", primary: "#ff9825", accent: "#ffaf46" },
    light: { sidebar: "#fff7eb", stage: "#ffffff", surface: "#ffdba6", primary: "#ff7700", accent: "#b04300" },
  },
  red: {
    dark: { sidebar: "#110c12", stage: "#171a21", surface: "#541729", primary: "#ff4d67", accent: "#ff768d" },
    light: { sidebar: "#fff5f7", stage: "#ffffff", surface: "#ffd0da", primary: "#ea0033", accent: "#da002b" },
  },
  graphite: {
    dark: { sidebar: "#0d1118", stage: "#171a21", surface: "#2b415d", primary: "#b3cdf3", accent: "#b1d4ff" },
    light: { sidebar: "#f3f8ff", stage: "#ffffff", surface: "#c9dfff", primary: "#162a47", accent: "#193963" },
  },
  cream: {
    dark: { sidebar: "#1d1814", stage: "#2c241f", surface: "#57402b", primary: "#f6d5a4", accent: "#f7cc92" },
    light: { sidebar: "#f7f0e4", stage: "#fffdf8", surface: "#fae8cb", primary: "#f2cb92", accent: "#86501f" },
  },
} as const satisfies Readonly<Record<string, { readonly dark: ThemeSwatchColors; readonly light: ThemeSwatchColors }>>
