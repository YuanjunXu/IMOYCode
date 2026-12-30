# 更新记录

正式版本的变更说明、安装包和校验文件见 [GitHub Releases](https://github.com/YuanjunXu/IMOYCode/releases)。`dev` 中的改动可能尚未发布。

## 未发布

- Windows 正式版默认在退出时安装从 GitHub Releases 下载并校验通过的更新，保留用户已保存的开关设置。
- Windows 正式版首次建库时导入旧本地安装包的本机项目、偏好、模型选择和置顶会话。已有正式版数据可用 `imoy-restore` 预览并合并。
- Windows 安装目录新增 `Uninstall.exe`，双击即可打开卸载确认窗口，默认保留数据。
- 修复 Windows 本地安装包覆盖正式版卸载记录、开始菜单快捷方式和 `imoy://` 链接的问题。
- 增加 Windows 持续集成，检查类型、设计资源、生成文件以及 SDK 和 CLI 的会话读写。
- 增加[贡献指南](CONTRIBUTING.md)、[私密安全报告入口](SECURITY.md)和问题反馈表单。

## 早期本地构建

`dist/` 中的 `0.1.0` 本地安装包没有接入正式版更新源。迁移时需要手动安装正式版，详见[更新说明](README.md#windows-桌面自动更新)。
