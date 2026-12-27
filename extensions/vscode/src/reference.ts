import type { Selection } from "vscode"

export function fileReference(path: string, selection: Pick<Selection, "start" | "end" | "isEmpty">) {
  if (!path || /[\x00-\x1f\x7f]/.test(path)) return
  const ref = "@" + path.replaceAll("\\", "/")
  if (selection.isEmpty) return ref
  const first = selection.start.line + 1
  // 选区结束在下一行行首时，末行没有被选中。
  const last = selection.end.line + (selection.end.character === 0 ? 0 : 1)
  return ref + "#" + first + (last > first ? "-" + last : "")
}
