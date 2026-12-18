# CC Switch CLI 更新日志

本文件只记录 AjianNie/cc-switch-cli fork 自身发布的变更。已合并的 CLI PR 会标明来源仓库和编号；桌面版参考修复会单独标注，不收录原 CLI 仓库未由本 fork 采纳的常规更新。

## PR 评估进度

此区记录已检查但未完整合并的候选修复，避免后续维护者重复扫描 CLI 与桌面版仓库。结论变化时更新本区。

- **CLI PR [#638](https://github.com/SaladDay/cc-switch-cli/pull/638) — 选择性采纳 Claude 配置路径修复（随 v5.11.9 发布）**：MCP 与 onboarding 状态必须跟随 `CLAUDE_CONFIG_DIR` 或 CC-Switch 选定的 Claude profile；默认 `~/.claude` 仍沿用 `~/.claude.json`。只采纳 Claude 部分，不移植 Gemini/OpenCode 路径变化。
- **CLI PR [#632](https://github.com/SaladDay/cc-switch-cli/pull/632) — 选择性采纳 macOS 系统目录诊断（随 v5.11.9 发布）**：在解析符号链接前识别 `/tmp` 等系统目录，错误继续明确指向 `CC_SWITCH_CONFIG_DIR`；仅改善诊断，不改变禁止写系统目录的安全规则。
- **CLI PR [#612](https://github.com/SaladDay/cc-switch-cli/pull/612) — 选择性采纳连通性检查说明（随 v5.11.9 发布）**：把“流式健康/operational”改为“HTTP 可达”，并明确不验证 API key、模型可用性或推理；探测请求与命令名称不变。
- **桌面版 PR [#10689](https://github.com/farion1231/cc-switch/pull/10689) — 选择性采纳 Codex 统一历史迁移修复（随 v5.11.9 发布）**：官方 `openai` 历史迁入共享 `custom` 桶时同步清空旧线程的官方模型名，避免第三方模型续聊时仍带 `gpt-*`；迁移前先备份 state DB，其他 provider 桶与 restore 路径不清空模型。
- **桌面版 PR [#10615](https://github.com/farion1231/cc-switch/pull/10615) — 选择性采纳 Codex Responses 兼容修复（随 v5.11.9 发布）**：转发到第三方原生 Responses API 前，只移除没有非空 `encrypted_content` 的 reasoning item ID；保留摘要、推理内容和工具调用 ID，且 `store: true` 不改写。
- **桌面版 PR [#10671](https://github.com/farion1231/cc-switch/pull/10671) — 已评估，暂缓单独移植**：Claude 会话可能重复回放已被当前上游拒绝的桥接推理签名。桌面版补丁依赖其新的跨请求/会话签名拒绝缓存与 opaque-state 整流结构；CLI 现有同请求 thinking-signature 重试不具备该缓存。需先独立设计并验证状态键、会话隔离和缓存生命周期，不能把桌面版大块代理状态改动直接套入。
- **CLI v5.12.1 性能 PR #614–#619 — 已审阅，未整组移植**：覆盖启动、会话清单、用量回填、TUI 阻塞、数据库写入和 Codex/Gemini 日志解析，跨越多个架构/数据路径；#616 含数据库 schema 调整。当前 fork 已先针对现场证实的重复缺价回填单独修复；其余性能改造需按各自基准和 schema/同步边界分批专项验证。
- **桌面版 PR #10628/#10627/#10588 — 已审阅，暂不移植**：前者的 Codex 隐藏推理速度统计依赖桌面版用量管线，#10627 属于桌面版 API-key 模型目录 UI/导入流，#10588 修复的 Codex app-server 进程分类器在当前 CLI 未实现；不将桌面版专属结构强行引入 CLI。
- **CLI PR [#266](https://github.com/SaladDay/cc-switch-cli/pull/266) — 已采纳到 v5.11.5**：Claude 深链会丢弃内嵌配置中的自定义环境变量，且不接受 `ANTHROPIC_API_KEY`。本 fork 已移植自定义字段保留和 API-key 回退，并以 deeplink 单元测试覆盖字段优先级及空 token 回退。
- **CLI PR [#264](https://github.com/SaladDay/cc-switch-cli/pull/264) — 部分采纳到 v5.11.5**：当前实现已覆盖较小 delta 修正和智谱窗口分类，没有重复移植这些部分；新增按解析后主机名选择智谱区域 endpoint，并以 coding-plan 单元测试覆盖中国站、国际站和查询参数误判。
- **CLI PR [#297](https://github.com/SaladDay/cc-switch-cli/pull/297) — 暂不处理**：涉及 Codex 故障转移目标的路由配置与凭据边界，改动复杂且可能与其他状态处理交叉。后续评估前先对照桌面版 `farion1231/cc-switch`，在完成对照前不移植。
- **CLI PR [#339](https://github.com/SaladDay/cc-switch-cli/pull/339) — 不适用于当前 fork**：它修复 takeover 期间更新 Claude common config 后实时设置未刷新；当前 fork 的 Claude common-config API 已拒绝此操作，要求通过供应商配置编辑器修改，因此该触发路径不存在。
- **CLI PR [#322](https://github.com/SaladDay/cc-switch-cli/pull/322) — 按用户要求排除**：未评估、未采纳，不纳入本轮实现。
- **Fork 内置更新仓库 — 已修复到 v5.11.5 重发版**：Cargo 包元数据原指向 `SaladDay/cc-switch-cli`，导致 `cc-switch update` 会检查原 CLI 仓库。已将仓库元数据改为 `AjianNie/cc-switch-cli`，并在安装说明中列出内置更新命令及指定版本用法。
- **GitHub Actions Node.js 20 弃用告警 — 已修复到 v5.11.5 重发版**：将 checkout、artifact upload/download 与 GitHub Release actions 更新至使用 Node.js 24 的官方版本。
- **TUI 用量补算 CPU — 已在 v5.11.7 修复**：本机当前数据库确认存在大量模型缺价记录；周期性历史费用补算原先会对相同缺价模型重复查询。本 fork 改为在单次补算内缓存未命中，下一轮仍重新查价以识别新增价格。桌面版通用定价读取缓存虽保存负结果，其批量历史补算仍有同类缺口；本次修复仅针对 CLI 批量补算。现场前后 CPU 差值需新版进程运行后验证。
- **CLI PR [#606](https://github.com/SaladDay/cc-switch-cli/pull/606) — 已选择性采纳到 v5.11.8**：模型价格匹配现在会清除由空白分隔的重复 `[1m]` 后缀，避免规范化不稳定。只移植生产修复和聚焦回归测试，未引入上游完整属性测试设施。
- **CLI PR [#611](https://github.com/SaladDay/cc-switch-cli/pull/611) — 已采纳到 v5.11.8**：使用量图表测试改用明确的本地目标日期样本，不再依赖固定减去 26 小时来代表“昨天”；不改变产品统计逻辑。
- **CLI PR [#603](https://github.com/SaladDay/cc-switch-cli/pull/603) — 已选择性采纳 SSE 性能部分到 v5.11.8**：活动代理流使用游标扫描和摊销压缩，减少重复扫描与搬移剩余数据。未移植上游独立的定价缓存及国际化改动；局部基准不代表端到端或现场 CPU 测量。
- **CLI PR [#608](https://github.com/SaladDay/cc-switch-cli/pull/608) — 已选择性采纳到 v5.11.8**：改进 WebDAV/S3 传输停滞处理、有限 PUT 重试、同源重定向和错误诊断；修复技能恢复备份保留与 ZIP 权限处理；支持 Copilot `reasoning_text` 转换。未移植该 PR 的全部宽范围变更。上传请求体流耗尽仅代表客户端 HTTP 流边界，不是远端持久化确认；S3 跨源重定向会被拒绝。
- **CLI PR [#594](https://github.com/SaladDay/cc-switch-cli/pull/594) / [#602](https://github.com/SaladDay/cc-switch-cli/pull/602) — 已评估，未升级数据库**：跨 CLI/桌面同步存在兼容价值，但 schema 28–31 会形成旧版不能直接读取的升级边界。v5.11.8 继续使用 schema 27，待跨版本迁移与回退验收具备后再评估。
- **本地构建缓存占用**：开发与测试配置关闭调试符号和增量编译，降低 `target/` 长期累积的空间；release profile 与发布二进制不变。代价是本地调试符号减少、干净重编译可能更慢。

## [Unreleased]

### 修复（待发布）

（暂无）

## [5.11.9] - 2026-12-19

### 修复

- **Codex 会话迁移与历史续聊**（桌面 PR #10689）：官方历史迁入共享第三方桶时清除线程级旧 `gpt-*` 模型选择；仅作用于官方源行，state DB 先备份，已在 custom 桶的线程保持原值。
- **Codex Responses 兼容**（桌面 PR #10615）：向第三方原生 Responses 上游转发前，移除没有可用加密状态的 reasoning item ID；保留摘要、推理文本和工具调用/结果 ID，`store: true` 不改写。
- **Codex 工具历史顺序**（桌面 v4.0.56 #10599）：把误插在工具调用与其结果之间的用户消息延后到对应结果批次之后，避免严格 Chat 上游后续轮次持续返回 400。
- **Codex 压缩后的空消息**（桌面 v4.0.57 #9660）：Responses 转 Chat 后删除空 user 消息，防止严格上游以空内容拒绝会话；system 指令折叠顺序保持不变。
- **Claude/Codex 代理流式用量**（桌面 v4.0.57 #10673）：接受字符串、浮点和 null 形式的供应商用量字段；丢弃负数、非有限值及超出范围的值，空/无效末尾用量不覆盖之前有效结果。
- **Codex Chat 流错误识别**（桌面 v4.0.57）：`error: null` 不再误判为上游错误。
- **代理超时重试**（桌面 v4.0.57 #10642）：连接尚未建立时保留同供应商传输重试；发送请求后的超时不自动重放同一个请求，避免上游已处理而客户端不知情时重复执行。
- **Codex/Claude 用量定价匹配**（桌面开放 PR #10719，2026-12-18）：先按完整冒号命名空间模型 ID 匹配定价，再回退既有 `:free` 等后缀清理，避免 `cn:model` 被错误截断为 `cn`。
- **流式用量上界解析**（桌面 v4.0.57 #10673 的边界补强）：修正 `u32::MAX` 转浮点时上舍入造成 `2^32` 被饱和接受的问题，添加数字与字符串边界回归。
- **Claude 模型发现**（桌面 v4.0.54 #6292）：当非 full-URL 的 Anthropic base URL 已含 `/v1/messages` 等 endpoint 后缀时，尝试从供应商根路径发现模型，避免重复拼接造成 404。
- **Codex 桌面数据库兼容**（桌面 v4.0.49 #4289）：在 `CODEX_HOME/sqlite/state_5.sqlite` 查找 Codex 线程状态，补齐统一历史迁移及会话标题发现的候选路径。
- **供应商连通性检查说明**（CLI PR #612）：使用“HTTP 可达”而非“服务正常”措辞，并说明该探测不验证 API 密钥、模型或推理能力。
- **配置路径与安全诊断**（CLI PR #638、#632）：Claude MCP/onboarding 状态跟随所选 profile；macOS `/tmp` 等符号链接系统目录优先按受保护系统路径报告。Gemini/OpenCode 的 #638 改动未采纳。


## [5.11.8] - 2026-12-09

### 修复与性能

- **上游 CLI PR #606**：修复重复 `[1m]` 后缀导致模型价格匹配名称规范化不稳定的问题。
- **上游 CLI PR #611**：固定使用量图表测试日期样本，避免午夜/时区附近把“昨天”算到前一天；不改运行时统计逻辑。
- **上游 CLI PR #603（选择性移植）**：优化活动 SSE 代理流缓冲处理，减少多事件和分块响应中的重复扫描与剩余内容搬移；不包含上游定价缓存和国际化状态改动。
- **上游 CLI PR #608（选择性移植）**：改进 WebDAV/S3 同步传输的停滞超时、有限重试、同源 PUT 重定向和错误诊断；修复 Skills 恢复失败时备份保留、ZIP 安装回滚报告及 Unix ZIP 文件权限清洗；补充 Copilot `reasoning_text` 推理文本转换。

### 构建与维护

- **Rust 开发/测试缓存**：开发与测试 profile 关闭调试符号和增量编译，减少本地构建目录空间；release profile 未变。代价是调试信息减少，干净构建可能更慢。
- **数据库兼容范围**：经评估暂不采纳上游 CLI PR #594/#602 的 schema 28–31 迁移，继续保持 schema 27，避免当前发布直接造成旧版本不可读的数据库升级。
- **Linux 发布包**：提供 x64、ARM64 的 GNU/glibc 和 musl 安装包；安装器默认选择 musl，可设置 `CC_SWITCH_LINUX_LIBC=glibc` 选择 GNU/glibc 包。

## [5.11.7] - 2026-12-08

### 修复

- **TUI 用量成本回填**：周期性历史费用补算会遇到大量同模型、无定价记录；现在在单轮补算内缓存“没有匹配价格”的结果，避免对每条历史记录重复查库。缓存不跨补算轮次保留，因此后续新增的模型定价仍会被识别。回归测试覆盖同轮缓存和下一轮发现新增定价。

## [5.11.6] - 2026-12-03

### 新功能与修复

- **Linux 发布包**：Release 提供 x64 与 ARM64 的 GNU/glibc、musl 安装包。
- **Linux daemon 开机自启**：安装器默认注册并启用 systemd、OpenRC 或 runit 服务，服务以实际安装用户运行；可用 `CC_SWITCH_AUTOSTART=0` 跳过，或使用 `daemon enable-autostart` / `daemon disable-autostart` 手动管理。
- **重启后恢复代理模式**：daemon 冷启动时根据持久化的应用启用状态重新启动代理 worker 并恢复 live takeover，不再依赖重启前失效的进程标记；worker 暂时无法启动时保留期望状态和备份，供下次重试。

## [5.11.5] - 2026-12-01

- **Linux 发布包**：为 v5.11.5 补充 x64 与 ARM64 的 GNU/glibc、musl 安装包。

### 修复

- **Codex Responses**：向原生 Responses 上游转发前，规范化缺少有效 `call_id` 的工具输出收据，保留文本和媒体内容；修复流式工具调用身份及迟到参数处理。
- **Codex 配置切换**：代理热切换时保留供应商未显式设置的上下文窗口、自动压缩阈值和工具输出预算；保留供应商配置字段及用户原生 API-key 登录。
- **Codex 使用量**：正确导入 replacement rollout 和分页父历史记录。
- **既有故障转移缺陷修复**：修复半开探测许可泄漏、供应商凭证串用和非交互激活失败后的非原子恢复（已采纳 CLI PR #399、#400、#401）。这三项是本 fork v5.11.5 发布前已完成的具体缺陷修复；新的 Codex 故障转移路由/快照改动 CLI PR #297 仍暂缓，等待参考桌面版实现后再评估。
- **Claude 启动与使用量**：临时启动时隔离全局凭证，并将 Workflow 子代理 transcript 纳入使用量扫描。
- **TUI 与安装器**：在供应商视图中遮蔽 API key；拒绝目录或悬空链接作为安装目标。
- **Claude 深链导入**：保留内嵌配置中的自定义环境变量；当 `ANTHROPIC_AUTH_TOKEN` 为空时回退到 `ANTHROPIC_API_KEY`。来源为 CLI PR [#266](https://github.com/SaladDay/cc-switch-cli/pull/266)。
- **智谱配额查询**：根据供应商配置 URL 的主机名选择中国站或国际站额度接口，避免区域不匹配导致查询失败。部分采纳 CLI PR [#264](https://github.com/SaladDay/cc-switch-cli/pull/264)，Claude 流式用量修正已有等效实现。
- **Fork 内置更新**：将 Cargo 仓库元数据改为个人 fork，确保 `cc-switch update` 检查本仓库 Release，而非原 CLI 仓库。
- **Release workflow**：升级到 Node.js 24 运行时的官方 actions，避免 runner 强制迁移运行时的弃用告警。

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
- [#266](https://github.com/SaladDay/cc-switch-cli/pull/266)：保留 Claude 深链内嵌配置中的自定义环境变量，并支持 `ANTHROPIC_API_KEY`。
- [#264](https://github.com/SaladDay/cc-switch-cli/pull/264)：部分采纳，仅补智谱区域 endpoint 选择；Claude 流式用量修正已有等效实现。

### 桌面版参考与本 fork 修复

- 移植桌面版仓库 `farion1231/cc-switch` PR [#9328](https://github.com/farion1231/cc-switch/pull/9328)，转发前规范化缺少 `call_id` 的原生 Responses 工具输出。
- 受桌面版 issue [#5611](https://github.com/farion1231/cc-switch/issues/5611) 启发，本 fork 修复代理热切换时 Codex 上下文预算丢失的问题，保留 `model_context_window`、`model_auto_compact_token_limit` 和 `tool_output_token_limit`。
- 修复来自上游的畸形 Codex Responses 工具事件处理。
