# 项目记忆

## 维护目标
- 项目处于休眠维护期，只处理已确认的 bug，不新增功能。
- 个人 fork：`AjianNie/cc-switch-cli`；CLI 原仓库：`SaladDay/cc-switch-cli`；桌面版参考：`farion1231/cc-switch`。
- 仅维护个人 fork。涉及提交或发布时，检查是否包含机密或敏感信息。

## 维护规则
- 全局上游 PR/Release 评估维护在仓库专用台账，从最新上游 Release 和当前未合并 PR 起记。Changelog 在本项目发布时记录相关 PR 的评估与采纳进度、来源及已知问题。Release 说明沿用 v5.11.5 的详细格式。
- 复核 CLI 上游 PR/Release 前，先阅读 `agent-knowledge/upstream-cli-pr-release-ledger.md`、根目录及 `docs/CHANGELOG.md`、`docs/releases/` 和 README，避免重复研究已评估/已采纳项目；台账须记录源项目与本 fork 的具体合入时间、Linux/macOS 适用性、bug/性能属性及推荐结论。
- CLI PR #297 的自动故障转移实现暂缓。恢复评估前先对照桌面版成熟实现，不直接移植。
- 代理和网络集成测试使用非默认端口，不修改真实主机配置。
- `.codegraph/` 是必须保留的本地代码索引，维持 Git 忽略。当前索引配置及限制见 `docs/wiki/0-当前状态.md`。
