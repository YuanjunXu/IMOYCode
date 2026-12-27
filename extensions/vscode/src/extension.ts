import { isAbsolute } from "node:path"
import { existsSync } from "node:fs"
import * as vscode from "vscode"
import { fileReference } from "./reference"

const name = "IMOY"

function currentFolder() {
  const editor = vscode.window.activeTextEditor
  if (editor) return vscode.workspace.getWorkspaceFolder(editor.document.uri)
  return vscode.workspace.workspaceFolders?.[0]
}

function terminalFor(folder?: vscode.WorkspaceFolder) {
  const { activeTerminal, terminals } = vscode.window
  const matches = (terminal: vscode.Terminal) => {
    const options = terminal.creationOptions
    if (!("env" in options) || options.env?.IMOY_CALLER !== "vscode" || options.name !== name) return false
    return options.cwd?.toString() === folder?.uri.toString()
  }
  if (activeTerminal && matches(activeTerminal)) return activeTerminal
  return terminals.findLast(matches)
}

function openTerminal(forceNew: boolean) {
  const folder = currentFolder()
  const existing = !forceNew && terminalFor(folder)
  if (existing) return existing.show()

  const configured = vscode.workspace.getConfiguration("imoy").get<string>("executablePath", "").trim()
  if (configured && (!isAbsolute(configured) || !existsSync(configured))) {
    return vscode.window.showErrorMessage("请将 imoy.executablePath 设为本机 IMOY CLI 的绝对路径。")
  }

  const terminal = vscode.window.createTerminal({
    name,
    shellPath: configured || "imoy",
    shellArgs: [],
    cwd: folder?.uri,
    iconPath: new vscode.ThemeIcon("terminal"),
    location: { viewColumn: vscode.ViewColumn.Beside, preserveFocus: false },
    env: { IMOY_CALLER: "vscode" },
  })
  terminal.show()
}

function insertReference() {
  const editor = vscode.window.activeTextEditor
  const folder = currentFolder()
  if (!editor || !folder) return vscode.window.showInformationMessage("请先打开工作区内的文件。")
  const terminal = terminalFor(folder)
  if (!terminal) return vscode.window.showInformationMessage("请先在当前工作区打开 IMOY 终端。")
  const ref = fileReference(vscode.workspace.asRelativePath(editor.document.uri, false), editor.selection)
  if (!ref) return vscode.window.showInformationMessage("当前文件路径无法插入终端。")
  terminal.sendText(ref, false)
  terminal.show()
}

export function activate(context: vscode.ExtensionContext) {
  context.subscriptions.push(
    vscode.commands.registerCommand("imoy.openTerminal", () => openTerminal(false)),
    vscode.commands.registerCommand("imoy.openNewTerminal", () => openTerminal(true)),
    vscode.commands.registerCommand("imoy.addFilepathToTerminal", insertReference),
  )
}
