# 项目记忆

## 维护目标
- 项目是 CC Switch CLI，面向服务器与 VPS。个人公开 fork：AjianNie/cc-switch-cli，上游 CLI：SaladDay/cc-switch-cli，功能修复参考源：farion1231/cc-switch。
- 个人维护，不向上游提 PR。验证后推送个人仓库并发布 Linux ARM64、AMD64 二进制。使用环境包括 Debian 12 VPS 与 macOS 27。
- 优先修复用户遇到的问题，再同步上游重要修复、评估 CLI 开放修复 PR，完成测试、审查和发布。

## Codex Responses 故障
- sub2api + CLI 代理时压缩常报 `function_call_output requires call_id`，本地和远程压缩均出现。直连并手动设 `supports_websockets = true` 后，600K 上下文预算生效；代理此前约 300K 压缩。
- 直连曾提示 WebSocket 断开并回退 HTTPS。该字段已删除。需核对代理对 Responses、WebSocket、压缩及续接的处理，不以绕过方式代替修复。

## 执行约束
- 代理及网络集成测试必须使用非默认端口，默认端口已有用户 CLI 占用。
- 优先移植已验证上游修复，避免无关重构。远程只推送 AjianNie/cc-switch-cli，不向上游推送或提 PR。
- 持续推进当前任务，不因插入消息中断。不要硬编码密钥。
