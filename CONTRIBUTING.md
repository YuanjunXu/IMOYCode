# 参与 IMOY 开发

可以从[适合首次参与的任务](https://github.com/YuanjunXu/IMOYCode/labels/good%20first%20issue)开始，也可以直接改正文档、补充复现步骤或提交修复。参与前请阅读[社区行为准则](CODE_OF_CONDUCT.md)。涉及架构、数据格式或新依赖时，建议先[开 Issue](https://github.com/YuanjunXu/IMOYCode/issues/new/choose)讨论使用场景。安全问题请走[私密报告](SECURITY.md)。

## 第一次提交

1. 在 GitHub Fork 仓库。在 Windows PowerShell 中将下面的 `YOUR-NAME` 换成你的用户名。下列克隆命令会跳过 Git LFS 管理的安装包下载。

   ```powershell
   git -c lfs.fetchexclude="dist/*" clone https://github.com/YOUR-NAME/IMOYCode.git
   cd IMOYCode
   git remote add upstream https://github.com/YuanjunXu/IMOYCode.git
   git fetch upstream dev
   git switch --no-track -c fix/session-restore upstream/dev
   ```

2. 准备 Git、Node.js 和 npm，运行 `./bun.ps1 install --frozen-lockfile`。参阅 [Windows 开发](README.md#windows-开发)和[项目结构](README.md#开发边界)选择启动命令。修改前请查看目标目录中的 `AGENTS.md`（如有）。
3. 每个 PR 解决一个问题。提交前检查 `git diff`，仅暂存本次需要的文件。新文件可用 `git add 文件路径` 暂存。不要提交本地数据、密钥或安装包。
4. 推送自己的分支，向 `YuanjunXu/IMOYCode` 的 **`dev`** 创建 PR。

   ```powershell
   git add -p
   git diff --cached --check
   git commit -m "fix(desktop): 修复会话恢复时的空白窗口"
   git push -u origin fix/session-restore
   ```

   PR 标题沿用 `类型(模块): 变更摘要`，例如 `feat(cli): 增加模型切换命令`。正文写清复现步骤、解决方法和验证结果。有对应任务时可用 `Closes #123` 关联它。截图和日志请先脱敏。

## 运行检查

在仓库根目录执行下列命令，可复现 `IMOY checks` 的基础检查。会话联调在临时目录进行，无需配置模型密钥。

```powershell
./bun.ps1 run typecheck
./bun.ps1 run design:check
./bun.ps1 run catalog:sync --check
./bun.ps1 run client:generate --check
./bun.ps1 run engine:smoke
```

GitHub Actions 每天北京时间 02:30 对默认分支 `dev` 运行基础检查。推送分支、创建或更新 PR、合并 PR 均不会自动触发 CI。维护者可在 Actions 的 CI 页面选择分支，手动运行基础检查并构建不含 CEF 的桌面调试包。

类型检查覆盖引擎适配层、产品共享层和构建脚本。请额外验证你修改的功能，例如桌面端运行 `./bun.ps1 run dev:desktop`，VS Code 扩展运行 `./bun.ps1 run build:vscode`。

## 分支和合并

| 场景 | 分支路径 | 合并方法 |
| --- | --- | --- |
| 功能、修复、文档和维护 | 从 `dev` 创建 `feat/*`、`fix/*`、`docs/*`、`refactor/*`、`perf/*` 或 `chore/*`，提交给 `dev` | Squash and merge |
| OpenCode 同步 | 从 `dev` 创建 `upstream/<标签>`，单独提交给 `dev` | Squash and merge |
| 准备稳定版本 | `dev` → `main` | Create a merge commit |
| 紧急修复 | 从 `main` 创建 `hotfix/*`，先合入 `main`，再通过 `main` → `dev` 同步 | Create a merge commit |

两个长期分支都需要通过 PR 合并并解决审查对话，无需等待 CI 通过。维护者合并前检查改动范围及测试证据，特别关注 `.github/workflows/`、`script/release/` 和锁文件。临时分支合并后可删除。版本发布由维护者在确认 `main` 的提交与根目录 `package.json` 版本一致后按[发布说明](README.md#windows-桌面自动更新)操作。推送正式标签会启动发布，勿用 `v*` 标签测试。

## 引擎和许可

`engine/packages/` 由[引擎更新脚本](README.md#更新引擎)同步。先检查现有 SDK 和插件接口，把产品适配放入 `engine/src/` 或 `packages/product/`。仅在上游接口无法满足需求时维护[独立补丁](README.md#维护引擎补丁)，注明影响的行为和验证方式。避免在加载器中通过替换源码增加业务逻辑。升级 PR 请列出上游标签、补丁变化、兼容性及联调结果，避免混入其他功能。

项目使用 [MIT 许可](LICENSE)。请确认你有权提交所贡献的内容，保留 OpenCode 的版权声明及 [engine/LICENSE](engine/LICENSE)。引入字体、图标、代码或其他第三方资源时，请附来源与适用许可。
