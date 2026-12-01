# 项目记忆

## 维护目标
- 项目进入休眠维护期，后续工作仅处理已确认的 bug 修复，不新增功能。
- CC Switch CLI 面向服务器与 VPS。个人公开 fork：AjianNie/cc-switch-cli；CLI 上游：SaladDay/cc-switch-cli；修复参考源桌面版：farion1231/cc-switch。
- 个人维护，不向上游提 PR。验证后推送个人仓库并发布 Linux x64/ARM64 二进制。环境包括 Debian 12 VPS 与 macOS 27。
- 优先修复已报告故障，再同步上游重要修复、评估 CLI 开放错误修复 PR，测试、审查、发布。

## CHANGELOG 与 release
- changelog里详细标注所有信息,包括但不限于:已被研究的PR详情,源PR链接,原因等,方便后续agent快速接手
- relase信息直接参考第一版v5.11.5格式

## 待评估修复
- CLI PR #297 涉及 Codex 自动故障转移的供应商路由、配置快照与凭据边界。该实现复杂，后续评估前必须先对照桌面版 `farion1231/cc-switch` 的成熟实现；当前标记为暂不处理，不要直接移植 CLI PR 的故障转移改动。

## 执行约束
- 代理与网络集成测试用非默认端口，默认端口由用户 CLI 占用。
- 不改真实主机 Codex 配置，不硬编码密钥。优先同步验证过的上游修复，避免无关重构。
- 仅推送 AjianNie/cc-switch-cli，不向上游推送或提 PR。持续完成任务，不因插队消息中止。
- 不提交或发布包含任何机密或敏感信息的内容,每次提交/推送时务必检查
- `.codegraph/` 是项目保留的代码索引，必须保留并维持 Git 忽略，不纳入缓存清理。
