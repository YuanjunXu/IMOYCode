export const iconNames = [
  "vscode",
  "cursor",
  "zed",
  "file-explorer",
  "finder",
  "terminal",
  "iterm2",
  "ghostty",
  "warp",
  "xcode",
  "android-studio",
  "antigravity",
  "textmate",
  "powershell",
  "sublime-text",
  "windows-terminal",
] as const

export type IconName = (typeof iconNames)[number]

const png = new Set<IconName>(["finder", "terminal", "textmate", "warp", "xcode"])

export function appIconPath(name: IconName, mode: "light" | "dark" = "light") {
  if (name === "zed" && mode === "dark") return "app-icons/zed-dark.svg"
  const file = name === "sublime-text" ? "sublimetext" : name
  return `app-icons/${file}.${png.has(name) ? "png" : "svg"}`
}
