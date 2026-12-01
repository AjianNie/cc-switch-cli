# CC Switch CLI 更新日志

本文件只记录 AjianNie/cc-switch-cli fork 自身发布的变更。已合并的 CLI PR 会标明来源仓库和编号；桌面版参考修复会单独标注，不收录原 CLI 仓库未由本 fork 采纳的常规更新。

## [Unreleased]

## [5.11.5] - 2026-12-01

### 修复

- **Codex Responses**：向原生 Responses 上游转发前，规范化缺少有效 `call_id` 的工具输出收据，保留文本和媒体内容；修复流式工具调用身份及迟到参数处理。
- **Codex 配置切换**：代理热切换时保留供应商未显式设置的上下文窗口、自动压缩阈值和工具输出预算；保留供应商配置字段及用户原生 API-key 登录。
- **Codex 使用量**：正确导入 replacement rollout 和分页父历史记录。
- **自动故障转移**：修复半开探测许可泄漏、供应商凭证串用和非交互激活失败后的非原子恢复。
- **Claude 启动与使用量**：临时启动时隔离全局凭证，并将 Workflow 子代理 transcript 纳入使用量扫描。
- **TUI 与安装器**：在供应商视图中遮蔽 API key；拒绝目录或悬空链接作为安装目标。

### 已采纳的 CLI 仓库 PR

以下修复来自原 CLI 仓库 `SaladDay/cc-switch-cli`，已由本 fork 合并并随本版本发布。

- [#586](https://github.com/SaladDay/cc-switch-cli/pull/586)：为受支持的 GPT 模型保留 `max` 推理强度。
- [#567](https://github.com/SaladDay/cc-switch-cli/pull/567)：导入 Codex 深链时保留供应商配置。
- [#577](https://github.com/SaladDay/cc-switch-cli/pull/577)：切换第三方 Codex 供应商时保留用户 API-key 登录。
- [#514](https://github.com/SaladDay/cc-switch-cli/pull/514)：修复 replacement rollout 与父历史导入。
- [#399](https://github.com/SaladDay/cc-switch-cli/pull/399)、[#400](https://github.com/SaladDay/cc-switch-cli/pull/400)、[#401](https://github.com/SaladDay/cc-switch-cli/pull/401)：修复自动故障转移探测许可、凭证隔离和原子恢复。
- [#590](https://github.com/SaladDay/cc-switch-cli/pull/590)：拒绝无效安装目标。
- [#584](https://github.com/SaladDay/cc-switch-cli/pull/584)：避免 Claude 临时启动继承全局凭证。
- [#585](https://github.com/SaladDay/cc-switch-cli/pull/585)：在 TUI 供应商视图中遮蔽 API key。
- [#498](https://github.com/SaladDay/cc-switch-cli/pull/498)：扫描 Claude Workflow 子代理 transcript。

### 桌面版参考与本 fork 修复

- 移植桌面版仓库 `farion1231/cc-switch` PR [#9328](https://github.com/farion1231/cc-switch/pull/9328)，转发前规范化缺少 `call_id` 的原生 Responses 工具输出。
- 受桌面版 issue [#5611](https://github.com/farion1231/cc-switch/issues/5611) 启发，本 fork 修复代理热切换时 Codex 上下文预算丢失的问题，保留 `model_context_window`、`model_auto_compact_token_limit` 和 `tool_output_token_limit`。
- 修复来自上游的畸形 Codex Responses 工具事件处理。

### 发布文件

本版本 Release 提供两个 Linux GNU/glibc 安装包，分别面向 AMD64/x64（`x86_64`）和 ARM64（`aarch64`）。
