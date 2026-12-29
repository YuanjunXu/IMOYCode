# IMOY 开发计划

查看[待处理任务](https://github.com/YuanjunXu/IMOYCode/issues)、[正在审查的改动](https://github.com/YuanjunXu/IMOYCode/pulls)和[版本里程碑](https://github.com/YuanjunXu/IMOYCode/milestones)。具体版本安排以里程碑为准。

## 当前重点

- **Windows 发布和更新**。验证全新安装、从本地构建包迁移、正式版本间更新以及卸载保留数据的流程。
- **会话一致性**。通过 SDK 和 CLI 联调检查，持续验证桌面端、命令行对同一会话的读写。
- **上游引擎兼容**。单独评估 OpenCode 正式版本的变化，核对补丁、生成接口和桌面端适配后再升级。

## 如何参与

提交[问题或建议](https://github.com/YuanjunXu/IMOYCode/issues/new/choose)时请说明实际场景和预期效果。维护者可按模块和平台分类，用 `P0`（紧急）到 `P3`（可推迟）标注优先级，用 `good first issue` 和 `help wanted` 标注适合社区参与的工作。安全问题请[私下报告](SECURITY.md)。
