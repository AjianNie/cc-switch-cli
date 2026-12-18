# 上游 CLI PR 与 Release 评估台账

> 本文用于后续 Agent 接手和去重。检查基准：2026-12-18（Asia/Shanghai）；本轮从 CLI v5.12.0 / 桌面 v4.0.47 之后的 changelog、release、提交和仍开放 PR 继续核对。
> 上游：`SaladDay/cc-switch-cli`；维护仓库：`AjianNie/cc-switch-cli`。
> 本文只登记核对过的 PR/Release、适用平台、问题性质、推荐和两边的具体落地时间；没有写“合并”的项目，不得仅因出现在上游 Release 正文就视为已合入本仓库。

## 1. 检查范围和去重规则

本台账是上游 CLI PR/Release 评估的全局主记录；`CHANGELOG.md` 及 Release 文档记录与各次发布有关的评估和采纳进度，属于本台账的子集。每轮从当时最新的上游 Release 和当前仍未合并的 PR 开始检查，不从上游项目历史起点回填完整清单。

本次先检索本仓库 `CHANGELOG.md`、`docs/CHANGELOG.md`、所有 `docs/releases/`、README 的维护入口、项目记忆和 Git 合并历史；已记录的 PR 只做状态核对，不重复展开源代码评估。检查基准是上游最新 Release `v5.12.0`（高于本仓库当时的 `v5.11.7`），以及检查时仍开放、明确涉及 Linux、跨设备同步、性能/正确性的候选 PR；同时评估本轮近期已合并、但尚未进入本仓库的相关 PR。既有历史 PR 仅从现有项目文档选取有限条目用于去重，不补齐更早历史，也不要求未来每轮重新追踪。

**平台判定口径：**本项目当前发行维护重点为 Linux（Debian/glibc 与 musl、x64/ARM64）及 macOS；Windows-only 不适用。与跨平台共享数据库、CLI/桌面同步协议相关的内容仍视为适用，即使首次报告来自桌面用户。

**时间口径：**上游 PR 时间以 GitHub API 的 UTC 时间为准；本仓库合入时间以 Git 提交时间为准，按 Asia/Shanghai 记载。上游 PR 当前为 open 时，“上游合并”记为“尚未合并（检查时仍开放）”，不虚构合并时间。Release 发布时间同时列出上游与本仓库。

## 2. 结论摘要

### 推荐优先进入后续修复评估

1. **PR #603（性能）— 已选择性实现，待提交/发布。**其中 SSE 缓冲区逐块 `String::drain` 会反复移动剩余数据，长流可能呈二次复杂度；改为单次扫描、区间迭代与摊销压缩对代理长流有真实价值。该 PR 的定价读缓存/失效与本仓库 v5.11.7 新增的“单次补算负缓存”不是同一层：后者解决批量回填重复 miss，前者优化请求处理中的定价读取和跨连接/事务一致性。建议拆成 SSE 算法与定价缓存两块审查，避免整 PR 搬运上游宽范围差异。
2. **PR #608（同步可靠性/代理字段）— 已选择性实现并通过分项审查，待提交/发布。**WebDAV 不完整 PUT 重试、动态传输超时、空闲 stall 检测、保留底层错误、归档 symlink/Unix 权限处理和失败回滚快照，适用于 Linux/macOS 且涉及用户同步数据完整性；需要重点验证幂等重试、符号链接策略、恢复回滚及 S3/WebDAV 两条路径。Copilot `reasoning_text` 修复也已独立实现；未移植上游 PR 的其它宽范围改动。
3. **PR #606（测试中发现的模型名清洗 bug）— 推荐合入其中的生产修复，优先级中高。**上游发现 `[1m]` 标记和空格交错重复时一次清理不幂等；本地函数确有相同的一次性尾部清理实现，且它参与历史/实时定价候选匹配。建议只移植短循环清理及最小回归测试；不要因此整套引入 22 组 property harness。
4. **PR #611（使用量图表测试稳定性）— 推荐小修测试，优先级低、成本很小。**原测试用固定 26 小时偏移表示“昨天”，凌晨可能落到前天。本地已改用目标日期的本地中午。该 PR 目前仍开放，没有产品代码变更。
5. **PR #602 / #594（数据库兼容）— 推荐先做专项边界评估，再决定分阶段合并。**本地 CLI 数据库 schema 当前为 27；上游 v5.12.0 兼容到 schema 31。Linux/macOS 用户在 CLI 与桌面版 WebDAV/S3 之间恢复数据库时确有兼容价值，且有 MCP/Skills 状态保留与迁移安全含义；但升级 schema 后 v5.11.7 和更旧 CLI 无法打开 schema 31 数据库。禁止整 PR 盲合；先核查每个 migration、回滚/备份、桌面专属列保留及多设备版本提示，并按 schema 28–31 分段测试。

### 暂不建议直接合入

- **PR #597（Linux 当前终端恢复会话）：**Linux 适用且有使用价值，但属于用户可见的新交互能力，不是 bug/性能修复；会改变子进程接管、工作目录和 TUI 终端生命周期。休眠维护期暂缓，若确有需求再单独评估。
- **PR #598（WebDAV/S3 加密快照）：**跨设备同步场景适用，但属于协议/格式能力，涉及密钥管理、旧版本互操作、加密认证和恢复回滚；现阶段不为追版本直接引入。只有确认需要与桌面 v4.0.47+ 加密快照互通后，专项评估并制定兼容策略。
- **PR #590：**已经在本仓库 v5.11.5 评估并采纳，安装脚本拒绝非普通文件目标；不重复合入。
- **PR #609：**88API 域名、预设默认模型及合作方展示更新，不是 bug/性能修复；合作方/用户需求未验证，不推荐。
- **PR #605、#601、#607：**分别是结构性代码压缩、代理指令文档/CI 实验、Z3 形式化验证设施。不是当前已确认用户问题的直接修复，且会引入较大维护或工作流变化，不推荐整体移植。
- **PR #595：**Agent 技能市场新功能，非 bug/性能优化，与当前休眠维护目标不符，不推荐。
- **PR #610：**仅上游版本准备与发布资料，不是可移植的产品修复。
- **PR #611：**推荐的仅是 fixture 小修；不要把它标为产品 bug 修复。

## 3. 最新上游 Release

| 源项目 Release | 发布时间（UTC） | 本项目对应 Release | 对 Linux/macOS 的适用性 | 修复/性能属性与具体内容 | 是否有真实价值 / 推荐 |
|---|---:|---|---|---|---|
| `SaladDay/cc-switch-cli v5.12.0` | 2026-12-08 06:05:24Z | `AjianNie/cc-switch-cli v5.11.7` 于 2026-12-08 08:00:57Z 发布；**没有合并 v5.12.0 Release** | Release 不是一个单一功能包。Windows 安装器/启动明确排除；schema、SSE 性能、同步可靠性及代理修复对 Linux/macOS 适用 | 聚合 PR #578/#581/#594/#602 的 schema 27–31 对齐；#603 SSE/定价性能；#608 WebDAV/S3/归档及 Copilot 翻译修复；#609 预设/合作方变化；还汇总多个早已在本项目有记录的修复 | 不建议整版合并。按下表分拆高价值修复；schema 28–31 必须单独做互操作和降级边界评估。 |
| `SaladDay/cc-switch-cli v5.11.4`（上一版上游稳定发布） | 2026-11-17 08:09:36Z | 本项目之后的 v5.11.5/v5.11.6/v5.11.7 已分别发布 | 与本地记录过的 PR 重叠较多 | 本次未把该版本当作新候选重新逐项评估；已由既有 changelog/Release PR 台账覆盖 | 不重复研究；以后只有上游新增提交或本地仍缺的具体修复才重新立项。 |

## 4. 本轮 PR 逐项台账（上游 v5.12.0 及附近候选）

时间均为上游 GitHub 时间 UTC；本仓库尚未合入的项目，项目时间明确记“未合入”。

| PR / 源项目时间 | 本仓库时间 / 状态 | Linux/macOS 适用 | Bug 修复 / 性能优化 | 具体价值与推荐 |
|---|---|---|---|---|
| [#612](https://github.com/SaladDay/cc-switch-cli/pull/612)，创建 2026-12-08 09:20:33Z，仍开放 | 未合入 | 是 | 修正 CLI/TUI 提示，探测行为不变 | 本地探测只确认收到 HTTP 响应，404 也属于可达。推荐单独采纳更准确的提示，优先级低。 |
| [#611](https://github.com/SaladDay/cc-switch-cli/pull/611)，创建 2026-12-08 06:29:59Z，仍开放、无上游合并时间 | 本地实现进入发布提交：2026-12-09 00:39:05+08:00（commit `35208565d7462006b440d0ee96b64fd34fbc0afc`） | 是 | 测试稳定性修复 | 测试样本采用目标日期本地中午，并断言转换回来的日期匹配；定向测试在 UTC、America/New_York、Asia/Shanghai 通过；独立复审通过。 |
| [#610](https://github.com/SaladDay/cc-switch-cli/pull/610)，创建 2026-12-08 05:42:11Z，合入 05:49:40Z | 未合入；仅上游版本准备 | 否（发布元数据本身） | 否 | 无产品变更，不移植。 |
| [#609](https://github.com/SaladDay/cc-switch-cli/pull/609)，创建 2026-12-08 05:28:31Z，合入 05:36:15Z | 未合入 | 部分（预设文件跨平台；面向特定合作方） | 否 | 更新 88API 域名、推广链接及默认模型。除非本项目用户需要该供应商变化，不推荐；不得将合作链接变更当作 bugfix。 |
| [#608](https://github.com/SaladDay/cc-switch-cli/pull/608)，创建 2026-12-08 05:15:55Z，合入 05:23:59Z | 本地选择性实现进入发布提交：2026-12-09 00:39:05+08:00（commit `35208565d7462006b440d0ee96b64fd34fbc0afc`） | 是 | 是：同步可靠性/错误恢复；另有 Copilot reasoning_text 转换正确性 | 分别移植 WebDAV/S3 超时、停滞检测、PUT 重放/同源重定向、错误原因与同步归档回滚/权限修复、Copilot reasoning_text 转换；传输、归档、Copilot 分项审查未发现阻断项。隔离 HOME、单线程运行的全库 4,704 项通过、2 项忽略。限制：Reqwest 流耗尽标记仅表示客户端请求体流交给 HTTP 客户端，不证明网络送达或远端持久化；S3 跨源重定向被安全拒绝。PR 中其它上游更广泛改动未移植，本条不代表整个 PR 合入。 |
| [#607](https://github.com/SaladDay/cc-switch-cli/pull/607)，创建 2026-12-07 14:23:42Z，合入 14:32:18Z | 未合入 | 不是产品平台功能 | 测试/验证设施，不是运行时修复 | 增加 SMT-LIB2/Z3 形式化检查及反例复现；引入工具链和 CI 维护负担。当前无已确认需求，不推荐整套移植。 |
| [#606](https://github.com/SaladDay/cc-switch-cli/pull/606)，创建 2026-12-07 14:11:01Z，合入 14:17:42Z | 本地实现进入发布提交：2026-12-09 00:39:05+08:00（commit `35208565d7462006b440d0ee96b64fd34fbc0afc`） | 是 | 是：发现并修复价格模型 ID 清理的幂等性 bug；其余为测试设施 | 只移植重复尾标迭代规范化与聚焦回归用例；格式、定向测试及全库测试通过，独立 Reviewer 通过。未引入上游 property-test harness。 |
| [#605](https://github.com/SaladDay/cc-switch-cli/pull/605)，创建 2026-12-07 13:53:17Z，合入 13:59:53Z | 未合入 | 是（代码跨平台） | 以重构/代码缩减为主；声称无行为变化 | 把大量 i18n 访问器改为宏并做其它去重。当前价值不是用户 bug/性能目标，改动面积大，不建议移植。 |
| [#603](https://github.com/SaladDay/cc-switch-cli/pull/603)，创建 2026-12-07 13:32:21Z，合入 13:40:12Z | SSE 子范围本地实现（2026-12-08）并经两名独立 Reviewer 审查通过；本地选择性实现进入发布提交：2026-12-09 00:39:05+08:00（commit `35208565d7462006b440d0ee96b64fd34fbc0afc`） | 是，尤其代理长流与大量使用统计 | **是，明确性能修复** | 将活动代理流的缓冲消费改为游标扫描和累计前缀压缩。`cargo check --lib -j1`、解析与代理/流定向测试、全库测试通过；局部微基准：1 万事件 302.9ms→0.586ms、4 万事件 4.858s→2.285ms、2MiB/128字节分块事件 8.537s→6.697ms。微基准不是端到端/现场 CPU 结果。定价缓存与 i18n 原子化未随 SSE 移植。 |
| [#602](https://github.com/SaladDay/cc-switch-cli/pull/602)，创建 2026-12-07 13:07:15Z，合入 13:17:58Z | 未合入 | 是（CLI/桌面跨设备数据库与代理）；忽略 Windows-only 路径 | 是：安全加固、兼容性修复；也含较大上游同步 | 约 80 个文件，桌面 v4.0.49 后端逻辑/schema31 对齐。跨设备数据保留有真实价值，但不能整包套入：本 fork 的 live projection、daemon、数据库和 Codex shared-home 有本地契约。建议按安全/数据完整性问题逐项审计。 |
| [#601](https://github.com/SaladDay/cc-switch-cli/pull/601)，创建 2026-12-07 12:48:09Z，合入 12:58:36Z | 未合入 | 不适用产品运行平台 | 否；文档/CI 代理指令实验 | 上游缩减自身 Agent 指令并添加实验性 CI。与本仓库显式多层指导和文档治理不同，不推荐照搬。 |
| [#598](https://github.com/SaladDay/cc-switch-cli/pull/598)，创建 2026-12-05 04:23:59Z，仍开放 | 未合入 | 是，适用于 CLI 与桌面版跨设备同步 | 不是已确认 bug/perf；是协议兼容能力 | 支持 v4.0.47+ 加密 WebDAV/S3 快照。若用户实际用桌面版加密备份与 CLI 互通，价值高；但触及密钥、协议、旧版本兼容与恢复数据完整性，当前建议先不合并，等明确需求后专项审查。 |
| [#597](https://github.com/SaladDay/cc-switch-cli/pull/597)，创建 2026-12-04 13:37:17Z，仍开放 | 未合入 | **是，明确 Linux**；macOS维持外部终端行为 | 不是性能修复；补当前终端恢复会话能力 | 对 Linux TUI 用户有价值，但会改变终端接管、工作目录及子进程生命周期，属于新增交互功能。项目处于休眠维护期，暂不建议，除非用户明确需要。 |
| [#595](https://github.com/SaladDay/cc-switch-cli/pull/595)，创建 2026-12-01 15:54:48Z，仍开放 | 未合入 | 是（Agent 工具跨平台） | 否；新增 Marketplace 功能 | 与休眠维护目标不符，不推荐。 |
| [#594](https://github.com/SaladDay/cc-switch-cli/pull/594)，创建 2026-12-01 12:37:13Z，合入 12:46:10Z | 未合入 | 是（桌面/CLI 共享 WebDAV/S3 数据库） | 是：恢复兼容性/数据完整性 | schemas 28–30 已被上游 v5.12.0 升级路径取代为连续迁移 28–31；本 fork 最高仍为 27。合并前应按 #602 最新 schema 一起审查；不建议只挑 #594 后就让 schema 升级断档。 |
| [#593](https://github.com/SaladDay/cc-switch-cli/pull/593)，创建 2026-12-01 12:28:36Z，合入 12:36:09Z | 未合入 | 不直接适用于产品平台；适用于开发测试环境 | 测试隔离/安全性 | 修复集成测试写入真实 HOME 风险。适合作为本仓库测试治理参考，但当前发布 CI 已由隔离 HOME 运行库测；待修集成测试的 `TestEnvGuard` 编译缺口时再择需移植。非产品修复。 |
| [#592](https://github.com/SaladDay/cc-switch-cli/pull/592)，创建 2026-12-01 04:39:10Z，关闭但未合入 | 未合入 | 是开发/CI 测试，不是发行平台功能 | 测试清理/稳定性 | Benchmark TUI 启动失败时清理进程与终端；若本仓库基准测试出现同一泄漏再处理，目前不是产品优先项。 |
| [#591](https://github.com/SaladDay/cc-switch-cli/pull/591)，创建 2026-12-01 04:38:08Z，关闭但未合入 | 未合入 | 是开发/CI 测试 | 测量数据校验修复，不是产品运行 bug | 防止负耗时、NaN、布尔值等无效 benchmark 记录污染指标。当前没有确认同类故障，不推荐立即移植。 |
| [#590](https://github.com/SaladDay/cc-switch-cli/pull/590)，创建 2026-12-01 04:32:04Z，仍开放 | **已合入**：2026-12-01 15:00:13+08:00（merge commit `d9e03c0d`） | 是，POSIX 安装目标 | 是，安装器错误修复 | 本地 changelog 已记为 v5.11.5 已采纳；`install.sh` 与安装器测试已包含相同行为。不要重复移植。 |
| [#589](https://github.com/SaladDay/cc-switch-cli/pull/589)，创建 2026-12-01 04:22:22Z，仍开放 | 未合入 | 是（S3 文档） | 否；文档补全 | 上游增加 S3 配置指引。检查 README 发现本 fork 已有 S3 命令/设置说明，暂不重复搬运；如确认具体缺项再补。 |
| [#588](https://github.com/SaladDay/cc-switch-cli/pull/588)，创建 2026-12-01 04:19:58Z，关闭未合入 | 未合入 | 是（Pi 与 WebDAV 的说明） | 否；文档 | Pi 原生模型文件不由 CC-Switch 云快照恢复。本仓库需按实际 Pi 配置路径检查文档缺口，功能上不需合入。 |
| [#587](https://github.com/SaladDay/cc-switch-cli/pull/587)，创建 2026-12-01 04:14:09Z，合入 12:20:55Z | 未合入 | 是（开发文档） | 否；文档修正 | 上游源代码构建说明 Rust 版本与 Windows 安装路径。本仓库已有 Rust 1.91.1 指南；不需要重复改。 |

## 5. 从既有项目记录继承的有限去重索引（非历史全集）

本节仅摘录现有 changelog/Release 中已经有明确评估或实现结论的 PR，供去重使用；它不是上游 PR 历史全集，不要求补齐更早条目，也不要求每轮持续重查这些历史状态。若后续发现某条与新问题直接相关，再针对性复核。本节用于避免未来 Agent 将它们作为新 PR 重新查证。上游是否仍保持 open/closed 以本次 GitHub API 检查结果为准；“上游合并时间”无记录时即表示该 PR 本身未被上游 merge，不能把 fork cherry-pick 时间误写成上游时间。

| PR | 已有结论 | 源项目创建/合并时间（UTC） | 本仓库首次代码合入时间（Asia/Shanghai） | 依据 |
|---|---|---|---|---|
| #264 | 部分采纳；token 用量修正/智谱分类已有等效行为，采用区域 endpoint 选择 | 创建 2026-06-09 22:10:14Z；PR 仍 open，无 merge 时间 | 首批部分修复 2026-06-11 04:59:39（commit `78a4592d`）；智谱窗口分类代码 2026-07-28（commit `990a3b31`）；该 PR 仅部分采纳 | 根目录 `CHANGELOG.md` PR 评估及 v5.11.5 |
| #266 | 已采纳 Claude 深链自定义环境/API key 回退 | 创建 2026-06-09 22:12:53Z；仍 open，无 merge 时间 | 2026-06-11 04:59:55（commit `be5d05b6`） | 同上 |
| #297 | 暂缓；Codex 故障转移切换与凭据/状态边界复杂，需独立评估 | 创建 2026-06-23 08:58:29Z；仍 open | 未合入；决定记录在 2026-12-01 18:41:07+08:00（commit `4ab9a34b`） | changelog 已明确不移植 |
| #322 | 用户要求排除 | 创建 2026-07-02 10:33:18Z；仍 open | 未合入；排除结论记在 v5.11.5 文档记录提交 `12696f3f`（2026-12-01 18:04:29+08:00） | 不重开 |
| #339 | 不适用：本 fork 已禁止 takeover 时通过对应 common-config API 改动 | 创建 2026-07-10 16:17:11Z；仍 open | 未合入；结论记入 `CHANGELOG.md` PR 评估（2026-12-01 18:04:29+08:00） | 不重开 |
| #399/#400/#401 | 三项故障转移缺陷已采纳并随 v5.11.5 发布 | 分别创建 2026-08-07 09:13:58Z、09:13:58Z、09:14:42Z；PR 当前仍 open，无 merge 时间 | #399 2026-12-01 14:20:26+08:00；#400 14:23:02；#401 14:24:41（对应 upstream/pr merge commits） | v5.11.5 Release 文档 |
| #498 | Claude Workflow 子代理 transcript 用量扫描已采纳 | 创建 2026-10-09 08:35:43Z；仍 open，无 merge 时间 | 2026-12-01 15:01:08+08:00（commit `51a518a2`） | v5.11.5 Release 文档 |
| #514 | Codex replacement rollout/父历史导入已采纳 | 创建 2026-10-14 03:16:43Z；仍 open，无 merge 时间 | 2026-12-01 13:27:31+08:00（commit `fe740e68`） | v5.11.5 Release 文档 |
| #567/#577/#584/#585/#586/#590 | Codex 深链配置、第三方切换保留 API-key 登录、临时 Claude 凭证隔离、TUI 密钥遮蔽、GPT max 推理强度、安装器目标校验均已记录采纳 | #584 合入上游 2026-12-01 12:20:07Z；#586 合入 12:35:41Z；其余当前仍 open，未见上游 merge 时间 | #567 13:27:17；#577 13:27:23；#584 15:00:25；#585 15:00:40；#586 20:35:39；#590 15:00:13（均为 2026-12-01 +08:00） | v5.11.5 Release 与 fork merge history |

## 6. 数据库/Release 兼容提醒

- 本项目 v5.11.7 当前 schema 上限为 **27**；上游 v5.12.0 支持到 **31**。
- 上游 Release 明确提示：schema 31 数据库不能由 CLI v5.11.4 或更早版本打开；本 fork v5.11.7 也尚未具备 schema 28–31 迁移，不能把上游 Release 作为“可直接升级使用”的等价承诺。
- 若将来移植 schemas 28–31，应同步做数据库备份/恢复、外部 schema 列保留、CLI↔桌面双向同步和旧版本回退提示测试；这是数据完整性门槛，不可仅按 PR 合并顺序机械升级。

### #594 / #602 迁移边界核查

| 步骤 | 上游提交 | 对同步数据的影响 |
|---|---|---|
| 27 → 28 | #594 `bc8dfab9` | 为 MCP 和 Skills 补 CodeBuddy 开关，并补齐旧版可能缺失的开关和技能仓库主机列。 |
| 28 → 29 | #594 `bc8dfab9` | 为 MCP 和 Skills 加默认关闭的 ZCode 开关。 |
| 29 → 30 | #594 `bc8dfab9` | 重建代理配置表并补 Antigravity 配置行，须核对已有配置、时间戳和默认值。 |
| 30 → 31 | #602 `bf7d1490` | 为 MCP 和 Skills 加默认关闭的 Qoder 开关。 |

当前仍采用 schema 27。本地启动、只读快照和同步恢复拒绝更高版本；同步会在修改 Skills 前进行版本检查。旧 CLI 无法直接打开升级后的数据库，回退需要迁移前的备份。采纳前应分别以 schema 27–31 验证启动、SQL 导入、WebDAV/S3 快照往返及桌面互操作，核对开关和代理配置保值，并注入迁移、备份和导入失败以验证数据库及 Skills 可恢复。本轮完成源代码比对，尚未运行跨版本迁移矩阵。

## 7. 下次检查更新规则

1. 先读本台账、本仓库根目录与 `docs/CHANGELOG.md`、所有 Release 文档，再查询当时最新的上游 Release 和当前未合并 PR；台账已有 PR ID 不重做背景研究，只查状态变化或新增证据。无需回溯上游历史起点。
2. 每个新项目记录：源项目创建时间、源项目 merge/release 时间、本仓库实际代码合入时间（没有就写“未合入”）、Linux/macOS 适用性、bug/性能分类、价值和推荐决定。
3. 不把上游 v5.12.0整版升级当作 PR。按 schema/功能边界拆分，说明不能合并的原因和要满足的验收条件。
4. 仅“推荐”不等于已执行。用户要求实际移植后，先在本台账更新评估/实施进度；随本项目 Release 将本次交付及相关评估进度摘要同步到 `CHANGELOG.md` / Release 文档。


## 8. 2026-12-18 刷新：v5.12.1/v5.13.0 与桌面版 v4.0.58 后续候选

本轮从上一台账基准和 v5.11.8 发布记录后继续核查，不重评已经在 v5.11.8 采纳的 #603/#608/#606/#611。当前 CLI fork 从 **v5.11.8** 按本地实际进展准备升为 **v5.11.9**，不跟随上游 CLI 版本号。本节记录的是本次本地 patch release 内容。

### CLI 上游 Release 与提交范围

- 上游 `v5.12.1` 于 2026-12-08 16:27:44 UTC 发布，收录 #614–#619：延迟 HTTP client/启动路径、会话清单与缓存、TUI/用量读取、数据库与 live-config 持久化、Codex/Gemini/Pi 用量导入性能调整。其范围是跨服务性能改造而非单个局部缺陷；#616 等包含数据库/schema 路径。本 fork 已有本地定点负缓存修复，故未整组搬运，待用量/会话和 schema 兼容分别专项取证。
- 上游 `v5.13.0` 于 2026-12-10 16:29:09 UTC 发布，主要增加 Antigravity 全功能支持并修复对应审计问题（#623–#628），还包含本地 E2E skill #629 及 README sponsor 变化 #622。以上属于用户未使用的其他 AI 工具/代理流程或开发文档，不采纳。
- `v5.13.0` 仍使用 schema 31；本 fork 仍为 schema 27。继续沿用 #594/#602 的数据兼容提醒，不导入整版升级。

### CLI 未合并 PR 复核

| PR | 上游状态/时间 | Linux/macOS 与性质 | 本 fork 结论与当前落地 |
|---|---|---|---|
| #638 | 2026-12-16 创建；2026-12-18 查询仍 open | 是，Claude 自定义 profile MCP 路径 bug；PR 另含 Gemini/OpenCode 路径 | **仅采纳 Claude 部分**：MCP/onboarding 路径按 `CLAUDE_CONFIG_DIR` 与所选 profile 定位，默认 `~/.claude.json` 保持兼容。工作树已有配置路径回归测试；Gemini/OpenCode 部分明确排除。 |
| #632 | 2026-12-11 创建；查询仍 open | macOS 系统路径符号链接下的错误分类/诊断；不改变目录写入防护 | **选择性采纳**：先识别传入的 `/tmp` 等系统别名，再运行安全路径解析；增加要求报出配置目录变量名的测试。Linux 行为不变。 |
| #612 | 2026-12-08 创建；查询仍 open | 跨平台 provider 探测结果说明 bug | **选择性采纳**：把 `operational` 改为 HTTP 可达描述，并在 TUI 明示检查不覆盖密钥、模型和推理；新增 404 中英回归测试。请求方式/命令不变。 |
| #631 | 2026-12-11 创建；查询仍 open | macOS 测试夹具无法在 Nix sandbox 调用 chflags；没有生产代码变化 | 不移植：当前没有该 Nix/macOS 测试阻断证据。 |
| #611 | 2026-12-08 创建；查询仍 open | 测试午夜 fixture | 已在前一轮随 v5.11.8 采纳；不重复处理。 |

### 桌面版已合并提交/Release 修复（v4.0.48–v4.0.58）筛选

已逐项筛查 `CHANGELOG.md` 的 v4.0.48–v4.0.58 固定版本区和 `v4.0.58` release 正文；只列出与当前 CLI 代码路径相符、且本轮有明确结论的 Codex/ClaudeCode 候选。已移植或核实已有同等修复的条目不重复作为待办。

| 上游修复（版本/提交或 PR） | 判定 | 本 fork 处理 |
|---|---|---|
| Codex 统一历史迁移保留旧线程模型（PR #10689） | 对第三方续聊有直接 bug 影响 | 已按上表选择性移植；官方桶 `model` 清空并保持备份/其他 provider 保值。 |
| Codex 原生 Responses 桥接 reasoning ID（PR #10615） | 第三方 Responses 上游 400 | 已按上表选择性移植。 |
| Codex 严格 Chat 上游工具结果顺序（v4.0.56，commit `26ade86e84`，#10599） | 用户消息插在 function_call 与 output 之间时，之后所有会话请求可能 400 | 本轮采纳：只把夹在有匹配结果的工具调用批次内的 user 内容延后到结果后，加入回归测试；无此模式时不改顺序。 |
| Codex 压缩后空 user 消息（v4.0.57，commit `f7002d1e2`，#9660） | Responses→Chat 产生 `content: ""`，严格上游拒绝 | 本轮采纳：先折叠 system 指令后删除空 user 项，保留空 assistant 和非空用户消息。 |
| Chat 上游流式用量类型宽松（v4.0.57，PR #10673，commit `aa8d9da177`） | string/float/null/vendor 扩展导致整个 SSE chunk 被丢弃或 0 覆盖真值 | 本轮采纳：token 数解析有限非负数字/数字串并截断小数；无效 trailing usage 不覆盖已有有效用量。 |
| Codex Chat SSE 的 `error: null`（v4.0.57，commit `a6bae867cd`） | 把无错误的正常 chunk 当成失败事件 | 本轮采纳：只把非 null 的 error 字段视为失败，增加 SSE 回归。 |
| 可能已发送的 POST 被传输层重放（v4.0.57，PR #10642，commit `17aca2bedb`） | 网络超时发生在服务端接收请求后，重复推理/产生副作用 | 本轮采纳保守边界：只允许连接建立失败做同 provider 传输重试；发送阶段超时不在本 provider 自动重放，外层既有 provider failover 策略不变。追加服务端命中计数测试。 |
| Claude API base URL 已包含 endpoint 后缀（v4.0.54，#6292，commit `49e07f608a`） | 非 full-url 模式重复拼接路径导致模型发现 404 | 本轮采纳到 Anthropic 模型发现候选 URL：识别 `/v1/messages`、`/claude/v1/messages`、`/chat/completions` 与 `/v1/chat/completions`，回退到 provider 根目录。 |
| Codex Desktop state DB 位于 `CODEX_HOME/sqlite/`（v4.0.49，#4289，commit `8fb0f4bca`） | 统一会话迁移/标题读取只查 root DB，导致桌面会话历史空缺或迁错库 | 本轮采纳共享 Codex state DB 路径发现，依次纳入 root、`sqlite/`、显式 sqlite_home；新增默认 sqlite 子目录测试。 |
| Claude API-key 模型发现必须带 `x-api-key` 和版本头（v4.0.49，#3738，commit `0db20b467`） | 检查当前 fork 后发现已有 Anthropic strategy 同时发送 `x-api-key` 与 `anthropic-version: 2023-06-01`，该行为已覆盖 | 无需额外代码改动，记为既有等效实现。 |
| Codex current-time reminder 破坏前缀缓存（v4.0.57，PR #10650，commit `b29d60af51`） | 周期性 developer 时间提示并入 system 前缀会降低第三方缓存命中，已由桌面本地测量证明 | 已确认当前 CLI 的 Responses→Chat 会把 developer 一律折叠进首条 system；有真实性能价值，但还要同时覆盖 Chat 与 Anthropic 转换、工具调用/结果紧邻性及多轮前缀不变性。本轮不做半边修复，列为下一专项。 |
| Codex/Claude thinking 拒绝与 Responses priming timeout（v4.0.53 #10446/#10460；开放 PR #10670） | #10670 当前 CLI 的 `started_at.elapsed()` 已从发送阶段共享同一绝对预算，比逐个 SSE event 重置更严格；Claude thinking disabled rectifier 尚需对照上游拒绝识别与重试协议 | #10670 不需要补丁；#10446/#10460 暂列待对照，避免误把 thinking 关闭与签名清理混为一类。 |

### 桌面版 Release 与未合并 PR

桌面版参考 `farion1231/cc-switch` 最新 Release 为 `v4.0.58`，发布于 2026-12-18 14:45:53 UTC。Release/changelog 中的其他 AI 工具新增/修复不纳入；本轮筛选 v4.0.48–v4.0.58 及当前仍开放的 Codex、ClaudeCode 候选和共享实现。桌面 PR 的合并状态以 2026-12-18 查询时为准：

| PR | 上游状态/创建时间 | 适用性与决定 | 本 fork 落地 |
|---|---|---|---|
| #10719 | open，2026-12-18 | 用量统计模型 ID 含冒号命名空间（如 `cn:kimi-*`）被旧逻辑误当后缀截断，已有完整 ID 定价也无法命中；兼容 Codex/Claude 代理用量 | **选择性采纳**：先匹配保留冒号的归一化 ID，再回退旧的冒号后缀清理；增加冒号命名空间及 `:free` 回退测试。 |
| #10689 | open，2026-12-17 | Codex 官方历史迁入统一桶时残留线程 `gpt-*` 模型名，第三方续聊报错；Linux/macOS 共用 state DB 代码 | **选择性采纳**：仅官方迁移清空模型字段，先备份 DB；其他 provider 迁移保留模型值；单元测试校验未迁移的 custom 行不变。 |
| #10615 | open，2026-12-15 | Codex 转换桥生成无加密状态的 reasoning id，第三方原生 Responses API 可能拒绝并 400 | **选择性采纳**：只清理无可用 `encrypted_content` 的 reasoning ID，保留所有摘要、正文、function_call 与 call_id，`store: true` 保持原样；加入请求转发回归测试。 |
| #10671 | open，2026-12-17 | Claude 会话的桥接 reasoning signature 被上游拒绝后，后续轮次可能重复回放 | **暂缓专项设计**：桌面实现新增跨请求签名拒绝缓存（provider/session/base URL/model 隔离）及 opaque-state 整流，约 400 行改动；当前 CLI 仅有单次请求 thinking signature rectifier、没有等价 bridge-state 生命周期。不是将其当作已修复；列入非阻塞待办，需单独构造 Claude 会话回放复现并验证缓存边界后再移植。 |
| #10628 | open，2026-12-16 | Codex 隐藏推理耗时纳入 token/s 统计；数据来源和用量视图依赖桌面聚合路径 | 暂不移植：先确认 CLI 原始 session/proxy 行是否同时包含对应时间戳，避免把桌面统计口径直接套用。 |
| #10627 | open，2026-12-16 | Codex API-key 模型发现安全导入；包含桌面端目录 UI/提示流程 | 暂不移植 UI/导入交互；若后续确认共享 CLI discovery 服务存在相同不安全写入，单独评估纯服务层修复。 |
| #10588 | open，2026-12-15 | Codex app-server 进程分类器未跳过带值全局参数 | 不适用：当前 CLI 不包含桌面版 `codex_client_catalog` 进程分类模块。 |
| #10638 | open，2026-12-16 | 桌面设置页显示备份读取失败并提供重试 | UI 专属，不适合当前无对应界面的 CLI。 |

### 本轮验证与采纳状态

截至 2026-12-18，本工作树选择性包含 CLI #638（仅 Claude 路径）、#632、#612，以及桌面 #10689、#10615、#10599、#9660、#10673、`error: null`、#10642、#6292、#4289 和开放 PR #10719 对应修复。第二轮独立盲审发现的浮点 `u32` 上界低风险问题已补边界检查及回归；第三轮独立盲审无发现。完整隔离 HOME 的 `cargo test --lib` 为 4,715 通过、2 忽略；配置 152 项、迁移 39 项、Responses 请求兼容 5 项、stream-check 15 项、原生 Codex Responses 转发及本轮新增失败复现测试均通过。`cargo fmt --check`、`git diff --check` 通过。普通 `cargo clippy` 受仓库既有 `src/cli/tui/ui/home_chart.rs` 的 `clippy::reversed_empty_ranges` deny lint 阻断；使用 `cargo clippy -- -A clippy::reversed_empty_ranges` 后通过（仓库仍有既有 warnings）。本次发布版本按本 fork 实际进展定为 v5.11.9，并非上游版本号同步；提交 `7b04fbed` 与 tag 已推送，Rust CI run `50403224253`、Benchmark CI run `50403224251`、Release workflow run `50403227223` 均成功，四份 Linux 包已发布。v4.0.58 中 Gemini Native 等多协议新增、Antigravity/其他 CLI 工具修复均排除；Claude Code Copilot `/model` 问题 #10726 已评估但本 fork 无相同 Copilot warmup 替换路径，列为不适用；Codex Gemini Native、DeepSeek 专属模型目录和桌面 Codex 旧模型提示分别为较大协议支持、厂商预设/桌面 UI 范围，不移植。

### 非阻塞遗留项

1. 桌面版 #10671 Claude 跨轮签名拒绝缓存：需要独立确认 CLI 可重现条件并设计 per-session/provider 隔离，当前不应宣称已修复。
2. CLI v5.12.1 #614–#619 的性能改造：待围绕启动、session scan、Codex 导入和 TUI usage 分批做本 fork 基准对照，尤其先处理任何 schema 变更的回滚/桌面互通矩阵。
3. 桌面 #10628/#10627：先验证 CLI 是否拥有相同 token 时间数据/模型发现数据流，再判定共享层 bug，不复制桌面 UI。
4. Codex current-time reminder 前缀缓存修复 #10650：须同时覆盖 Chat 与 Anthropic 格式并保证工具 call/result 连续、累积历史前缀稳定；作为单独缓存性能专项评估，不可仅改一条转换路径。
5. schema 27 到上游 31 的兼容边界仍未解决；旧版回退与 WebDAV/S3/桌面互通是独立数据完整性验收，不随本轮其他小修一并升级。
