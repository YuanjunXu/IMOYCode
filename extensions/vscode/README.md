# IMOY for VS Code

在 VS Code 侧边终端运行本机 IMOY CLI，通过快捷键将工作区相对路径和所选行号插入提示框。插入引用后由你确认发送。

## 配置

安装 VSIX 后，在用户设置中将 `imoy.executablePath` 设为 IMOY CLI 可执行文件的绝对路径。Windows 本地构建使用仓库下的 `dist\IMOY\imoy-cli.exe`。如果 `imoy` 命令已在 PATH 中，可以留空。

## 使用

| 操作 | Windows / Linux | macOS |
| --- | --- | --- |
| 打开或切换到当前工作区的终端 | Ctrl + Esc | Cmd + Esc |
| 新建终端 | Ctrl + Shift + Esc | Cmd + Shift + Esc |
| 插入当前文件或所选行引用 | Ctrl + Alt + K | Cmd + Alt + K |

可从命令面板搜索 `IMOY` 执行以上操作。系统占用快捷键时，可在 VS Code 的键盘快捷方式设置中重新绑定。引用示例为 `@src/main.ts#3-7`。多根工作区按当前文件所属的目录匹配终端。

扩展基于 OpenCode v2.6.7 的 `sdks/vscode` 开发，保留 MIT 许可。
