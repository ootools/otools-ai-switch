# 逐账号供应商插件：本地验收与回退

验收日期：2026-12-14。对应 [2026-12-13 设计](../superpowers/specs/2026-12-13-provider-registry-per-account-design.md)与[实施计划 T12](../superpowers/plans/2026-12-13-provider-registry-per-account.md)。

**结论：** Windows 本地的账号创建、模板升级、独立授权、禁用和恢复流程通过。这里验证的是 AI Switch 自有的 V2 包和 Provider API v1，不是 Magpie 插件原样安装、Node 运行时或真实厂商联调。安装方式与接口见[开发指南](../plugins/provider-api.md)。

## 范围与复现

- 环境：Windows NT 10.0.26100、Node.js 22.22.2、pnpm 10.33.2、rustc/Cargo 1.100.0。仓库 `main`，基准 `306758b`。开工时 `git status --short` 已有 26 条已修改和 7 条未跟踪记录（含目录）；下列结果针对本地工作区，不代表该提交本身。
- 从仓库根运行。准备好前端依赖和 Rust 编译工具后，可只跑下列两条定向命令。第一次启动测试宿主可能需编译，测试不依赖已发布的 DLL 或桌面插件。

```sh
cargo test --manifest-path native/Cargo.toml --lib provider_journey_
pnpm exec vitest run tests/ProviderAccountJourney.test.tsx tests/PluginBoundaries.test.tsx tests/transport/otools-transport.test.ts
```

[原生生命周期测试](../../native/src/services/provider_account/integration_tests.rs)通过 `dispatch_command` 安装实际示例，初始化和重开临时 SQLite，运行真实中间件、QuickJS 与可计数的内存传输。[前端旅程](../../tests/ProviderAccountJourney.test.tsx)通过公开客户端调用[专用 Rust 宿主](../../native/examples/provider_journey.rs)：替换 Tauri IPC，保留 `handle_json`、命令分派及持久化。宿主只接受测试所需命令和示例目录，客户端配置读取返回固定值；它不启动网关或执行供应商请求，关闭输入后退出并释放临时目录。

## 验证结果

以下为独立审查修复后的本地结果。定向分组按最终测试日志统计，已包含在全量套件中，不重复计数。串行边界和打包夹具为审查前的补充结果，单独标明。

| 命令 | 实测 |
| --- | --- |
| `cargo test --manifest-path native/Cargo.toml --lib` | 2,440 通过，0 失败，7 忽略（外部 CLI、子进程夹具、真实上游或本机数据依赖） |
| `cargo test --manifest-path native/Cargo.toml --lib -- plugin_middleware:: plugin_service:: provider_ route_relay_balance_service:: route_credential_service:: balance_driver::` | 270/270，包含下列原生审查、旅程和示例用例 |
| `cargo test --manifest-path native/Cargo.toml --lib provider_review_` | 6/6，含初始化副作用保护 |
| `cargo test --manifest-path native/Cargo.toml --lib provider_journey_` | 2/2，两条生命周期用例均命中 |
| `cargo test --manifest-path native/Cargo.toml --lib provider_example_install_` | 2/2，示例、改包 ID、指南片段及回调 |
| `cargo test --manifest-path native/Cargo.toml --test plugin_boundary` | 4/4；审查前另加 `-- --test-threads=1` 也为 4/4 |
| 上述三文件 `pnpm exec vitest run` | 27/27，其中跨端旅程 5 项，含目录首次加载期间提交 |
| `pnpm test:run` | 120 个文件，1,233/1,233，包含账号切换、目录加载、模板默认值和键盘焦点回归 |
| `pnpm typecheck`、`pnpm build` | 类型检查、Vite 生产构建通过 |
| `pnpm test:middleware-docs`、`node --test scripts/provider-examples.test.mjs` | 分别 7/7、3/3 |
| `pnpm exec vitest run tests/ProviderFeatures.test.tsx tests/PluginsScreen.test.tsx tests/host/HostApp.test.tsx tests/PipelineFlowEditor.test.tsx` | 33/33，宿主入口、普通与高级字段（属于前端全量） |
| `node --test scripts/package.test.mjs` | 审查前 5/5，临时打包夹具；没有生成发布包 |
| `pnpm shared-core:test`、`pnpm shared-core:check` | 44/44；`local-baseline-ok`，79 shared、36 host adapters、8 pending，仅本仓 |
| `rustfmt --edition 2021 --check native/examples/provider_journey.rs`、`git diff --check`、`git status --short` | 示例格式和已跟踪差异检查通过，按开工清单复核工作区，未暂存 |

非阻断输出：Rust 有未使用项等警告；Vitest 有 React `act` 警告（含供应商任务、旅程测试），用量导出测试有 jsdom 不支持页面跳转的提示；OCRAD 有 asm.js / `eval` 提示；Vite 提示大分块。Git 有 CRLF/LF 规范化提示。没有把这些警告当成测试失败，也没有为了消除警告改动无关文件。

## 设计验收与失败回归

| 设计项 | 验证内容和可定位的证据 |
| --- | --- |
| 1、2、10：身份、匹配和迁移 | `provider_identity_roundtrip`、`provider_identity_official_guard`、`provider_match_matrix`、`provider_account_transfer`：复用 `RouteCredential.provider`，保留旧 ID、官方身份边界和缺包引用。未知配置可在本地保留；跨端导出只传允许的模板元数据，不搬运专属授权、运行状态或不透明设置。 |
| 3、4：同域隔离和升级 | `provider_journey_two_accounts_upgrade_disable_restore`、`account_journey_upgrade_disable_restore`：A/B 同域，B 使用 Sub2API。重开数据库后，升级包不改旧账号，拒绝过期预览。仅勾选 A，取消不写入，再确认只更新 A 的版本，不覆盖链。原生测试用 SQLite 触发器拒绝对 B 的 UPDATE，末尾逐字比较 B 的 `config_json`，供应商传输调用为 0。 |
| 5、6：公共接口和余额 | [Relay Demo](../../examples/providers/relay-demo/) 复用内置驱动；[DeepSeek](../../examples/providers/deepseek/) 更换随机包 ID 后仍能处理按币种区分的账户余额；[百炼](../../examples/providers/aliyun-model-studio/) 只给地域和模型预设。`balance_driver_builtin_matrix`、`provider_reading_*`、`provider_runtime_*` 覆盖内置协议、关闭/不可用、空数据/真实零、响应大小、超时、目标与授权限制。用量和账单不作为余额写入。 |
| 7、8、9：执行和副作用 | `provider_pipeline_once_per_stage`、`provider_pipeline_review_does_not_override_later_edits`：普通与高级操作同一个 `pipeline`，各阶段不重复执行。`provider_task_account_actions_off_by_default_and_no_duplicate_posts`、`ProviderTasks.test.tsx`：按账号确认权限，授权本身不执行操作，重复请求不重复投递，无法确认的已发操作不自动重试。使用固定响应或模拟传输，未使用真实账号、签到或收费接口。 |

验收过程中修复了以下问题：

- 原生边界测试并行操作同一个进程运行时，曾导致冷关闭断言失败。测试现在隔离临时目录，串行访问进程生命周期，保留生产关闭逻辑及其并发测试。
- `CoreScreens.tsx`、`PipelineFlowEditor.tsx` 曾触发 `shared-drift`。插件页改由 `HostApp` 的扩展入口挂载，普通字段编辑放在账号组件。未改共享哈希或放宽检查规则。
- 同域冲突曾在立即提交和等待识别完成两种情况下都能创建账号。现在两种情况都要求手选来源，手选后保留自定义 Base URL。
- 新增、编辑和预览弹窗曾出现焦点留在背景或 Tab 跳出。验证了键盘进入、正反向循环、Escape 取消及返回入口；取消失败的新增表单后重新打开，不带入上次的 Key 和错误提示。

### 独立审查后的修复

审查提出 1 项严重问题、5 项重要问题。以下六项都先用失败测试复现，再修复并运行全量套件。没有待处理的次要问题。

| 问题 | 修复和回归证据 |
| --- | --- |
| 切换账号时迟到的余额覆盖另一个账号 | `AccountsScreen.test.tsx` 让 A 的刷新延迟至 B 打开后才完成，验证 B 仍显示并保存自己的 17，而非 A 的 93。`provider_review_editor_cannot_replace_a_stored_balance_reading` 检查有无旧读数两种情况。普通编辑不接受客户端提供的快照，写回前再核对数据库行，避免覆盖并发查询。 |
| V2 共享脚本变量 | `provider_review_middleware_invocations_do_not_share_js_state` 以 A、B、A 顺序执行，每次闭包和全局计数均从 1 开始。`provider_review_middleware_initialization_has_no_host_side_effects` 验证初始化不写日志，实际钩子仍能按能力写入。 |
| 仅含中间件的 V2 包未校验实现 | `provider_review_middleware_only_pack_requires_confirmed_content` 使用真实安装、启用和重新加载。改写已安装的 `middleware.js` 后，脚本不执行，详情、列表、目录都不再显示可用，直接启用失败；重新安装并确认后恢复。 |
| 旧链实例继承新模板 | `provider_review_existing_pipeline_does_not_inherit_new_defaults` 与 `ProviderFeatures.test.tsx` 验证普通、高级和执行层不补入升级后新增的字段。恢复原方向保留旧配置，新增方向才复制新默认值。 |
| 首次加载目录时绕过同域冲突 | `ProviderAccountJourney.test.tsx` 延迟首次目录响应，验证未手选来源时提交不会创建账号。目录返回后冲突仍需明确选择。 |
| 功能开关覆盖未知配置 | `provider_review_feature_toggle_retains_opaque_local_fields` 先关闭再启用，验证只修改 `enabled`，保留嵌套的账号本地字段。 |

## Chromium 交互

用本地构建的账号页、插件页和隔离 Rust 宿主，在无头 Chromium 中运行。浏览器仅允许读取本地构建文件。8 次测量的容器横向溢出均为 0，无页面异常或外部请求。以下是实测组合，不代表覆盖了所有主题与尺寸的排列：

| 视口 | 测量和操作 |
| --- | --- |
| 1280 × 840，亮色 | 新增、请求处理、插件搜索。用键盘打开和取消表单；输入 `https://relay.example.test/v1` 自动识别，核对推荐功能后直接保存，无需进入高级模式。编辑时切换普通/高级，参数一致。 |
| 375 × 750，暗色 | 新增、编辑、请求处理、批量预览、插件搜索。取消后焦点返回行菜单或预览入口。升级后只改名称仍为模板 v1；两次预览仅确认一次，A 变为 v2，B 配置不变。同域冲突时账号数仍为 2，手选后第三个账号保留代理地址。 |

本地复测命令 `node --experimental-strip-types artifacts/provider-20261213/verify.mjs`。脚本、浏览器路径、`browser-results.json`、`review-final-*.log`、`review-native-target.log` 和修复后截图（合图 `review-final-chromium.png`）位于 Git 忽略的 `artifacts/provider-20261213/`，不是随仓分发的测试依赖。新检出环境可使用上面的两条定向命令复现自动化验收。

## 回退演练与操作顺序

以下对临时数据库执行的是**包级回退**，不是数据库或应用降级。

1. 先核对依赖该包的账号、版本和正在进行的操作。禁用 V2 包，不删除账号、不改写为 `custom`。验证已保存的来源 ID 和配置仍在，自动匹配不再选取该包，独立的 V1 响应转换仍执行，专属功能报告不可用。
2. `provider_journey_renamed_wallet_stops_in_flight_and_requires_fresh_grant` 中仅 A 获授权，B 被拒且未发请求。在 A 等待模拟响应时禁用包，任务取消或失效，迟到结果不写回。卸载后仍能只改名称；重装同 ID 后旧授权不可重放。核对目标与权限，重新授权 A 后得到有效的 USD 0 账户余额。两次模拟传输都属于 A，B 配置未变。
3. 恢复时从可信目录安装原 ID 的旧版本，审阅后启用。Relay Demo 从模板 v2 恢复到旧包时未重置已保存的账号配置。检查每个账号的功能、驱动与权限；同一安装仅停用再启用不等于撤权，若要取消权限应显式撤销。已发送的 POST 不能靠禁用撤回；`unknown` 先向供应商核对，勿自动重试。
4. 若要退回不认识 V2 的旧应用，先停用相关包，停止写入，备份数据库及插件数据，仅在副本上验证读取、编辑和恢复。账号导出不是完整运行状态备份。未验证旧应用能无损编辑，不能直接让它写入生产库。

## 未验证范围

未配置 `AI_SWITCH_PEER`，未运行 `shared-core:pair`，没有修改配对仓。未使用真实供应商、真实用户账号、线上社区仓库或正式安装包做端到端测试。没有执行跨平台打包、发布、提交或推送；Chromium 结果不能替代各平台原生 WebView 验收。
