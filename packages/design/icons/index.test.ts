import { expect, test } from "bun:test"
import { appIconPath, chooseIconName, fileIconPath, getIcon, iconNames, providerIconPath } from "./index"

test("通用图标和别名均能找到图稿", () => {
  for (const name of iconNames()) {
    const icon = getIcon(name)
    expect(icon.viewBox).toBeTruthy()
    expect(icon.body).toBeTruthy()
  }
})

test("文件图标支持 Windows 路径、复合后缀和展开目录", () => {
  expect(fileIconPath(chooseIconName("C:\\work\\package.json", "file", false))).toBe("file-icons/nodejs.svg")
  expect(fileIconPath(chooseIconName("index.d.ts", "file", false))).toBe("file-icons/typescript-def.svg")
  expect(fileIconPath(chooseIconName("src", "directory", true))).toBe("file-icons/folder-src-open.svg")
  expect(chooseIconName("constructor", "file", false)).toBe("Document")
  expect(chooseIconName("__proto__", "directory", false)).toBe("Folder")
})

test("应用图标处理别名、位图和深色变体", () => {
  expect(appIconPath("sublime-text")).toBe("app-icons/sublimetext.svg")
  expect(appIconPath("terminal")).toBe("app-icons/terminal.png")
  expect(appIconPath("zed", "dark")).toBe("app-icons/zed-dark.svg")
})

test("供应商图标使用实际文件并保留缺省图稿", () => {
  expect(providerIconPath("anthropic")).toBe("provider-icons/anthropic.svg")
  expect(providerIconPath("unknown-provider")).toBe("provider-icons/synthetic.svg")
})
