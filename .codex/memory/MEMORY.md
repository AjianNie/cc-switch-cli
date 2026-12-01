# 项目记忆

## 维护目标
- CC Switch CLI 面向服务器与 VPS。个人公开 fork：AjianNie/cc-switch-cli；CLI 上游：SaladDay/cc-switch-cli；修复参考源：farion1231/cc-switch。
- 个人维护，不向上游提 PR。验证后推送个人仓库并发布 Linux x64/ARM64 二进制。环境包括 Debian 12 VPS 与 macOS 27。
- 优先修复已报告故障，再同步上游重要修复、评估 CLI 开放错误修复 PR，测试、审查、发布。

## Codex 故障与配置
- sub2api 经 CLI 代理时 Responses 压缩报 `function_call_output requires call_id`。上游 #9328 在转发第三方原生 Responses 请求前，将无有效 `call_id` 的收据转成保留内容的 user message；#7912 修复则处理响应侧丢失的 tool identity/late arguments，两者不同。
- CLI 代理热切 Codex provider 时必须保留 live 顶层 `model_context_window`、`model_auto_compact_token_limit`、`tool_output_token_limit`；目标 provider 显式设置时以目标值为准。

## 待评估修复
- CLI PR #297 涉及 Codex 自动故障转移的供应商路由、配置快照与凭据边界。该实现复杂，后续评估前必须先对照桌面版 `farion1231/cc-switch` 的成熟实现；当前标记为暂不处理，不要直接移植 CLI PR 的故障转移改动。

## 执行约束
- 代理与网络集成测试用非默认端口，默认端口由用户 CLI 占用。
- 不改真实主机 Codex 配置，不硬编码密钥。优先同步验证过的上游修复，避免无关重构。
- 仅推送 AjianNie/cc-switch-cli，不向上游推送或提 PR。持续完成任务，不因插队消息中止。
