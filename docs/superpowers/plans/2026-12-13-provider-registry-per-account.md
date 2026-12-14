# AI Switch · Provider 注册与逐账号插件能力 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 用户填写接口地址后，只需核对识别出的供应商和本账号要开的功能，不再手工拼装三条中间件链；插件作者能添加供应商、复用内置余额查询或实现专属查询，无需提交厂商专用宿主代码。

**Architecture:** 直接开放 `RouteCredential.provider`，由 Rust 汇总内置与插件提供的供应商定义。插件包全局可用，推荐值只在当前账号保存时复制；网关只执行账号自己的 pipeline。余额查询按账号选驱动，受限脚本负责业务判断与解析，异步 I/O 和凭据由宿主掌握。

**Tech Stack:** Rust / serde / SQLx + SQLite / Tokio / reqwest / rquickjs，React / TypeScript / TanStack Query，Cargo tests / Vitest / Testing Library；沿用项目现有工具链。

**Spec:** [逐账号供应商集成设计](../specs/2026-12-13-provider-registry-per-account-design.md)。本文件为待审阅的实施计划，所有复选框均是将来执行的工作，非完成记录。

## Global Constraints

- 只有一个供应商身份：`RouteCredential.provider`。不增加 `integration_id`，不复用目标配置的 `Provider` 表；保留 `kind`、统一池 `platform`、线协议 `interface_format` 各自的含义。
- API 老 ID `custom`、`openrouter`、`packycode`、`agentrouter` 保留。官方 `openai`、`claude`、`gemini`、`grok` 的 OAuth、额度分派和导入约束不开放给 API 插件。V1 预设的展示名不是注册 ID。
- 全局只有安装、信任和代码可用性；没有供应商级可写默认设置、运行时继承、按域名批量回写或按请求猜供应商。模板升级不重配存量账号；代码版本更新与模板更新的影响分开说明。
- 普通协议兼容可在新账号草稿中预选；联网轮询、敏感数据读取、写操作、收费探测等必须逐账号明确选择。匹配、预览、打开表单、取消、安装、升级本身不得发起上游请求。域名命中不等于有权向该域发送凭据。
- V1 插件、旧 pipeline、旧 `relay_balance` 及缺失插件的配置可回读。首期只扩展 API Key 账号，不做 Magpie 兼容、Node/npm 运行时、任意 `fetch`、浏览器接管或全局自动任务。沿用网关唯一的重试、取消和流式输出责任边界。
- 开发前只记录 `git status --short` 和相关基线，不重置工作区，不另建分支或 worktree。已有修改包含 `AccountsScreen.tsx`、`PipelineFlowEditor.tsx`、`web/handlers/mod.rs` 等；实施时逐块核对，仅提交本任务的变更，不自动推送或触碰配对仓。
- 以下命令均在仓库根执行。测试只用虚拟账号、临时数据库、固定时钟、模拟 transport 或受控本地 fixture；不调用真实账户，不发起签到或收费请求。测试片段为目标断言，fixture 名在各任务内定义。

## Review Focus

1. 两个相同域名和 Provider 的账号同时操作，A 的开关、脚本变量、查询回包、任务记录不影响 B；切换账号后旧响应不得写回新账号。见 T4、T8、T9。
2. 冲突主机、伪后缀、用户手动选择、自定义代理或编辑旧账号：不能改错身份、覆盖用户输入或扩大网络授权。见 T2、T5、T8。
3. 插件卸载、降级、同名替换或导入缺失引用：ID、未知字段和停用状态往返不丢失，未授权实现不能接管旧配置。见 T1、T3、T4、T10。
4. 普通开关与高级链引用相同插件，不能重复执行、破坏旁路、错误去掉跨阶段 hook，或让新版默认值悄悄改变旧账号。见 T4、T6。
5. 新旧余额驱动并存：区分关闭、不可用、查询失败、无限和真实零；慢请求完成时不得覆盖用户新选择，账单不能写成余额。见 T7、T9、T11。

---

## 交付顺序与可用结果

| 阶段 | 任务 | 用户能验证的结果 | 放行条件 |
|---|---|---|---|
| A · 供应商身份 | T1–T3 | 本地包可以注册 API 供应商；新 ID 可保存、筛选和迁移 | 旧 ID、官方身份及缺包往返不回归 |
| B · 先简化账号配置 | T4–T6 | 新建时按地址预选，常用功能一次设置；旧账号可预览，进高级仍能微调 | 同站两账号各自保存，不需要新的脚本运行器 |
| C · 可复用余额查询 | T7 | 声明式供应商只选 New API 或 Sub2API 即可接入 | 四种既有驱动、错误和快照行为不变 |
| D · 专属能力 | T8–T10 | 受限回调支持定制余额、模型、用量及明确授权的操作；能停用和恢复 | 网络权限、并发隔离、取消与诊断通过 |
| E · 样例和发布门槛 | T11–T12 | 第三方按文档写包、安装、验证，无品牌特判 | 固定响应样例和完整本地回归通过 |

建议先评审并交付 A–C：中转站只用已有驱动时，作者不需要写脚本，用户不需要手工配置插件链。D–E 不阻塞这部分；未交付的能力在界面标为不可用，不能展示假成功。

## 文件分工与数据约定

| 责任 | 主要文件（相对仓库根） |
|---|---|
| 供应商声明、注册与匹配 | 新增 `native/src/models/account_provider.rs`、`native/src/services/provider_registry.rs`；扩展 `native/src/models/plugin.rs`、`native/src/services/plugin_service.rs` |
| 账号配置、导入与筛选 | 新增 `native/src/services/provider_account.rs`；接入 `route_credential_service.rs`、账号仓储和传输服务，不修改另一个目标 Provider 模型 |
| 账号交互与链编辑 | 新增 `src/lib/providerDraft.ts`、`src/components/accounts/ProviderFeatures.tsx`；复用 `src/lib/pipeline.ts`、`src/components/PipelineFlowEditor.tsx`，避免继续堆叠账号大页面 |
| 查询和脚本 | 新增 `native/src/services/balance_driver.rs`、`native/src/services/provider_runtime.rs`、`native/src/services/provider_tasks.rs`；复用 `route_relay_balance_service.rs` 的查询及写回路径 |
| 接口与验收 | `native/src/web/handlers/mod.rs`、`src/lib/api/{client,types}.ts`、`tests/`、`docs/plugins/`、`examples/providers/` |

**每项设置只有一个写入位置。** `provider` 列存品牌；`config_json.pipeline` 存三条实际链；`config_json.relay_balance` 存当前查询选择，缺失仍是关闭；`config_json.provider_options` 只存模板版本、选择来源、非链功能的本地参数和停用后需恢复的草稿，不另存一套有效链或有效余额开关。敏感值不进入这些块。账号关闭功能保留参数，不等于清空配置。运行状态按账号、包、功能隔离，不随模板复制或导出。

**贯穿样例：** 同一站点 `relay.example.test` 下 A、B 的 `provider` 都是 `demo-relay:main`。A 使用推荐的 `new_api` 并打开请求兼容，B 关闭查询且请求旁路。安装 v2 模板把推荐驱动改成 `sub2api` 后，A、B 仍保持原值；新建 C 才看到新推荐。仅将新版应用到 A 时，B 的配置、执行次数和快照必须完全不变。

**提议的最小声明片段**（V2 `plugin.json` 的 `contributes` 内，包 ID 为 `demo-relay`；只演示结构，不是已可安装的包）：

```json
{
  "providers": [{
    "id": "main",
    "label": "示例中转站",
    "template_version": 1,
    "hosts": [{ "hostname": "relay.example.test", "include_subdomains": false }],
    "features": [{
      "id": "wallet", "kind": "balance", "enabled_by_default": false,
      "drivers": ["new_api", "sub2api"], "recommended": "new_api"
    }]
  }]
}
```

`main` 只在包内有意义，目录导出的 `demo-relay:main` 就是账号唯一的 `provider`。选择“使用 New API 查询”后，原余额块写 `{ "provider": "new_api" }`；用户不需要理解两个字段的历史命名。只使用内置查询的包不带 `provider.js`。

## A · 让现有 Provider 开放注册

### T1 · 定义包清单 V2 与供应商目录

**Files:** 新增 `native/src/models/account_provider.rs`、`native/src/services/provider_registry.rs`；修改 `native/src/models/{mod,plugin}.rs`、`native/src/services/{mod,plugin_service}.rs`、`native/src/database/repositories/route_credential_repository.rs`、`native/src/web/handlers/mod.rs`、`src/lib/api/{types,client}.ts`、`src/components/settings/PluginsSettings.tsx`。测试放在上述 Rust 模块与 `tests/transport/otools-transport.test.ts`。

**Interfaces:** `PluginService::provider_catalog(paths: &AppPaths) -> Result<ProviderCatalog, AppError>`（async）；命令 `account_provider_catalog` ↔ `accountProviderCatalog(): Promise<ProviderCatalog>`。目录返回 `{revision, providers, warnings}`；每项有 `id, label, kind, pack_id, available, hosts, presets, features, template_version`。命令处理器另用 `state.pool` 只读查询已保存的不同 API 供应商 ID，将 `stored_ids` 附加到目录响应传给 T5，避免缺包项随分页消失；这些 ID 不参与自动匹配和目录版本计算。`revision` 指向本次可用目录内容，`template_version` 是模板版本，二者不是第二个账号身份。

- [ ] **1 · 写测试** `provider_registry_v1_v2_and_reserved_ids`：先装原 V1 预设与脚本包，再装含两个本地 provider 的 V2 包。断言 `assert_eq!(api_ids.iter().filter(|s| *s == "demo-relay:main").count(), 1)`；`assert!(!api_ids.contains(&"openai".to_owned()))`；同包重复 ID、非法 ID、错误版本、V1 冒用 V2 字段、用 URL 安装可执行贡献均拒绝。失败升级后旧包仍能列出。
- [ ] **2 · 红灯** `cargo test --manifest-path native/Cargo.toml --lib provider_registry_v1_v2`，确认缺少 V2 解析或注册能力，而不是无匹配用例。
- [ ] **3 · 实现** 清单沿用顶层元数据与 `contributes.middleware`，增加 `schema_version: 2` 下的 `contributes.providers[]`。包内 `id` 为局部 slug；宿主以 `<pack-id>:<slug>` 导出唯一 ID，包作者不能提供完整外部 ID。包 ID 继续使用 `validate_pack_id`；官方和现有内置项仅宿主能注册。新包只能注册 `kind=api`（由宿主填充，未声明的 `presets` 默认为空），严格校验字段、版本和引用；同包允许多供应商，特性 ID 在各自定义内唯一。V1 `provider_presets` 维持原行为。首期 V2 仅从目录安装。现有 `install_bytes` 会自动把包加入启用集合：V2 改为先展示声明与来源，未确认前不得自动启用或加载脚本；仅在信任确认后才纳入匹配。URL 和 V1 安装沿用原约定。
- [ ] **4 · 接线与验证** 前端只显示目录返回的可信来源与可用性；启停、安装、卸载后失效 `['account-provider-catalog']` 及原预设查询。列目录只解析数据，不执行作者脚本。不兼容项保留可解释的不可用原因。重跑步骤 2、`cargo test --manifest-path native/Cargo.toml --lib plugin_service`、`pnpm exec vitest run tests/transport/otools-transport.test.ts`；新旧目录、调用参数和回滚用例均绿。
- [ ] **5 · 提交点** `feat: register API providers from versioned plugin manifests`。

### T2 · 唯一的地址匹配器与预览接口

**Files:** 在 `native/src/services/provider_registry.rs` 实现及单测；修改 `native/src/web/handlers/mod.rs`、`src/lib/api/{types,client}.ts`，在 `tests/transport/otools-transport.test.ts` 验证桥接。

**Interfaces:** `match_provider(catalog: &ProviderCatalog, base_url: &str, manual: Option<&str>) -> ProviderMatch`；`account_provider_match` ↔ `matchAccountProvider(input: ProviderMatchInput): Promise<ProviderMatch>`。输入仅 `{base_url, manual}`；返回 `{revision, status, candidates, selected, reason}`，`status` 为 `manual | unique | ambiguous | none | unavailable | invalid`，无选择时 `selected=null`。

- [ ] **1 · 写测试** `provider_match_matrix`：`assert_eq!(selected("https://RELAY.example.test.:443/v1"), Some("demo-relay:main"))`；对 `relay.example.test.evil.test`、`notrelay.example.test`、路径或 query 中的同名片段断言 `None`。同时测 IDNA 等价、同域并列、精确优先、明确手选 `custom`、禁用包、无效 URL、HTTP/非标准端口、子域未授权。
- [ ] **2 · 红灯** `cargo test --manifest-path native/Cargo.toml --lib provider_match_matrix`，确认未实现或匹配结果错误。
- [ ] **3 · 实现** 用项目现有 URL 解析器规范化主机，拒绝含用户信息的地址；只将启用且可用的 API 项加入自动候选。第三方自动预选限 HTTPS 标准端口；其他地址仍可保留原自定义账号或手动选，但不授予发送权限。精确域名 > 显式子域规则中最长的 DNS 标签后缀；相同最高优先级出现不同 ID 则返回候选而不猜。手动项优先，缺失时不换绑；匹配只读、不访问网络、不写库。
- [ ] **4 · 绿灯** 重跑步骤 2 和桥接测试；验证相同输入顺序无关、返回可解释原因且不回传 URL 中的敏感字段。
- [ ] **5 · 提交点** `feat: resolve provider suggestions from normalized account hosts`。

### T3 · 打通创建、编辑、筛选和传输链路

**Files:** 修改 `native/src/models/route_credential.rs`、`native/src/services/{route_credential_service,cpa_export_service,route_credential_transfer_import_service,route_credential_transfer_service}.rs`、`native/src/database/repositories/route_credential_repository.rs`、`native/src/web/handlers/mod.rs`；在这些模块中添加测试。

**Interfaces:** `validate_api_choice(catalog: &ProviderCatalog, requested: &str, current: Option<&str>) -> Result<String, AppError>`。管理命令使用 `state.paths` 取目录，服务暴露异步 `create_api_with_catalog(pool: &SqlitePool, input: CreateApiRouteCredentialInput, catalog: &ProviderCatalog) -> Result<RouteCredential, AppError>` 与 `update_with_catalog(pool: &SqlitePool, id: String, input: UpdateRouteCredentialInput, catalog: &ProviderCatalog) -> Result<RouteCredential, AppError>`；保留原 `create_api` / `update` 签名作为旧调用的内置兼容入口。仓储只接收已校验的字符串，不负责装包或联网。

- [ ] **1 · 写测试** `provider_identity_roundtrip`、`provider_identity_official_guard`：从实际命令创建 `demo-relay:main`，改名、分页筛选、重排、复制、导出再导入后 `assert_eq!(row.provider, "demo-relay:main")`。卸载后仅编辑名称仍成功；伪造未注册的新选择、API 冒用官方 ID、修改官方归属均失败。`config_json` 备注含 `openrouter.ai` 不得识别为该站。
- [ ] **2 · 红灯** `cargo test --manifest-path native/Cargo.toml --lib provider_identity_`，应暴露 `parse_api` 拒绝、导入丢 ID 或整段配置子串误判。
- [ ] **3 · 实现** 把 API 写入口的封闭枚举转换改为目录校验，保留 `parse_official` 与官方不可改规则。创建时未显式传 ID 的旧调用只对 `base_url` 使用内置匹配器，未命中写 `custom`；明示 `custom` 永远不再猜。移除仓储对整个 JSON 的 `contains`，复用已有 `provider TEXT`、显式写入和 SQL 等值筛选，不做全表重分类。已存不可用 ID 允许原样保存，但不允许新指派。
- [ ] **4 · 传输与绿灯** `x-ai-switch.provider` 保留内置 ID 和合法命名空间 ID。外部无命名空间的未知值继续走旧规则；合法缺包 ID 可导入并标记不可用，导入不等于授权。保留原格式指纹和敏感字段丢弃提示；增强元数据的本地选项在 T4 补齐。重跑步骤 2 和 `cargo test --manifest-path native/Cargo.toml --lib route_credential`，确认新旧导入、复制、官方账号和筛选测试通过。
- [ ] **5 · 提交点** `feat: preserve registered account providers through CRUD and transfers`。

## B · 让用户只配置自己的账号

### T4 · 推荐值只复制一次，旧账号只应用确认的差异

**Files:** 新增 `native/src/services/provider_account.rs`；修改 `native/src/services/{mod,route_credential_service,cpa_export_service,route_credential_transfer_import_service}.rs`、`native/src/models/{account_provider,pipeline}.rs`、`native/src/database/repositories/route_credential_repository.rs`、`native/src/web/handlers/mod.rs`、`src/lib/api/{types,client}.ts`。测试放在服务模块和命令分派测试内。

**Interfaces:** `preview_account(catalog: &ProviderCatalog, input: &ProviderDraftInput) -> Result<ProviderPreview, AppError>`；命令 `account_provider_preview` ↔ `previewAccountProvider(input: ProviderDraftInput): Promise<ProviderPreview>`。输入含 `provider, base_url, selection, template_version, changes` 及可选 `credential_id`；已有账号由命令处理器按 ID 读取原值，组装服务端 `ProviderDraftInput` 后交给纯预览函数，不采信客户端的旧配置。返回 `revision, template_version, changes, conflicts, base_revision`，仅含非敏感差异和防过期标记。创建、更新命令新增与 `input` 同级的可选 `providerDraft`，T3 两个新服务函数追加 `draft: Option<ProviderDraft>`，旧调用传 `None`，不改变旧 Rust 输入结构体字面量。`ProviderDraft` 是预览输入加 `revision, base_revision`，只携带已确认的变更；与预览共用 `apply_draft(config: &mut Value, draft: &ProviderDraft, catalog: &ProviderCatalog) -> Result<(), AppError>`。

- [ ] **1 · 写测试** `provider_account_isolation`、`provider_account_template_upgrade`、`provider_account_transfer`：对贯穿样例断言 `assert_eq!(b_after.config_json, b_before.config_json)`、`assert_eq!(a_before_upgrade, a_after_install)`、`assert_eq!(c_recommended, "sub2api")`。关闭再开恢复自己的参数；预览后账号或目录变更返回冲突；复制与导入不携带任务状态和授权；不认识的安全配置字段仍在。
- [ ] **2 · 红灯** `cargo test --manifest-path native/Cargo.toml --lib provider_account_`，预期账号草稿或差异校验尚缺。
- [ ] **3 · 实现** `provider_options` 采用 `{version:1, selection:'auto'|'manual', template_version, features, disabled_drafts}`。新建先生成现有默认 pipeline，再按用户确认的选项一次写回；显式编辑、旁路和停用优先，未选项和未知字段不动。保存时从当前目录重新校验合法引用、字段、权限和版本；不信任客户端的差异清单。校验与保存同一账号原子完成；旧账号用原始配置及目录版本做并发检查，过期返回 `provider.preview_stale`、不落部分数据。未传草稿走旧入口，不能借直接写 `config_json` 新增受限授权。
- [ ] **4 · 复制、导入与绿灯** 同协议复制只保留适用的非敏感配置，跨协议不强套旧链；改 Provider 时展示差异、取消旧任务，旧凭据授权不得转给新实现。增强导出仅白名单传输非敏感设置，未知字段保留在本机，不能安全传输时给提示；导入的可执行引用保持未授权，需本地确认。新版模板只改明确勾选的项。重跑步骤 2、`cargo test --manifest-path native/Cargo.toml --lib route_credential_transfer`，检查无导入副作用或丢失旧选项。
- [ ] **5 · 提交点** `feat: materialize reviewed provider defaults per credential`。

### T5 · 动态供应商选择与仅限当前账号的预览

**Files:** 新增 `src/lib/providerDraft.ts`、`src/components/accounts/ProviderPicker.tsx`、`tests/providerDraft.test.ts`；修改 `src/lib/{accountProviders.ts,accountPresets.ts,i18n.tsx}`、`src/lib/api/{client,types}.ts`、`src/screens/AccountsScreen.tsx`、`tests/{AccountsScreen,AccountSourceFilterBar}.test.tsx`、`tests/accountPresets.test.ts`。

**Interfaces:** `providerChoices(catalog: ProviderCatalog, storedIds: string[]): ProviderChoice[]`、`reduceProviderDraft(state: ProviderDraftState, event: ProviderDraftEvent): ProviderDraftState`；消费 T1–T4 的目录、匹配、预览和保存。`ProviderChoice` 至少含 `value, label, available, kind`。创建选项只列可选项，筛选和编辑还列出已存缺包 ID。

- [ ] **1 · 写测试** `manual_beats_late_match`、`existing_is_suggestion_only`、`switching_draft_drops_stale_result`：`expect(state.selected).toBe('custom')`、`expect(save).not.toHaveBeenCalled()`。补 `two_keys_get_independent_drafts`：两个新账号的参数不共用引用；重复打开、取消、换账号不残留上一个账号的密钥或授权。模拟目录失败时保留内置和原值，不能自动改成列表首项。
- [ ] **2 · 红灯** `pnpm exec vitest run tests/providerDraft.test.ts tests/AccountSourceFilterBar.test.tsx tests/AccountsScreen.test.tsx`，确认缺少动态选项或旧账号被自动套用。
- [ ] **3 · 实现** 创建页选择器、编辑页、来源筛选、跳转定位和列表标签使用同一目录；选择请求以草稿 ID、输入版本和目录版本关联，忽略迟到的结果。新账号唯一命中只填空白或系统生成字段，不改用户输入的 Base URL、协议和映射；手选优先，可点“重新识别”。原 V1 预设继续填表，不以展示名注册供应商。旧账号只显示“发现可用配置 → 查看差异 → 应用到此账号”，取消或只改名称不套模板。对多账号操作列出逐项差异，默认不选；提交明确的 ID 列表并逐个报告冲突和成功，不按域名动态扩大范围。
- [ ] **4 · 绿灯** 重跑步骤 2、`pnpm exec vitest run tests/accountPresets.test.ts` 和 `pnpm typecheck`。核对编辑未知 ID、快速切换、明示自定义、导入后未授权、无网络自动调用。
- [ ] **5 · 提交点** `feat: suggest registered providers only for the active account draft`。

### T6 · 把请求、响应、恢复从三条链变成按用途设置

**Files:** 新增 `src/lib/providerFeatures.ts`、`src/components/accounts/ProviderFeatures.tsx`、`tests/ProviderFeatures.test.tsx`；修改 `src/lib/{pipeline.ts,i18n.tsx}`、`src/components/PipelineFlowEditor.tsx`、`src/screens/AccountsScreen.tsx`、`native/src/services/provider_account.rs`。回归 `tests/{PipelineFlowEditor,AccountsScreen}.test.tsx`、`tests/pipelineLifecycle.test.ts` 和 `native/src/services/plugin_middleware.rs`。

**Interfaces:** `describeFeatures(pipeline: PipelineConfig, catalog: BuiltinPluginDescriptor[], recipe: FeatureRecipe[]): FeatureView[]`；`editFeature(pipeline: PipelineConfig, recipe: FeatureRecipe, edit: FeatureEdit): PipelineConfig`。`FeatureRecipe` 以 `id, label, help, targets[]` 描述同一用途，目标只引用已校验的 `{lane, plugin_id, fields}`。开关由实际链推导，状态 `on | off | mixed | bypassed | unavailable`，不是新的一份可写状态。

- [ ] **1 · 写测试** `basic_advanced_basic_roundtrip`、`two_lanes_one_switch`、`provider_pipeline_once_per_stage`：`expect(after.request.chain.filter(p => p.id === id)).toHaveLength(1)`；`expect(after.response.chain[0].config.private_field).toBe(42)`；同名脚本在一次请求的目标阶段和响应各计一次。覆盖多目标部分启用、旁路、已有禁用实例、规则编辑、缺包、不同 stage 的同一 hook，以及只改一个参数时其他链不变。
- [ ] **2 · 红灯** `pnpm exec vitest run tests/ProviderFeatures.test.tsx tests/pipelineLifecycle.test.ts`、`cargo test --manifest-path native/Cargo.toml --lib provider_pipeline_`，预期缺少功能投影或有重复注入。
- [ ] **3 · 实现** 默认显示“协议兼容 / 失败重试与换号 / 流式处理 / 账号健康”，按可用能力追加“模型 / 余额与用量 / 账号任务”。每行只放开关、结果摘要和常用字段；例如“失败重试”直接改次数与间隔，按错误类型的规则进高级。一个功能跨请求和响应只显示一次。无供应商的 `custom` 账号也能使用通用功能。复杂组合显示“已自定义”，旁路不暗中改为处理；依赖缺失或多个功能争用同一字段时展示冲突，禁止静默覆盖。
- [ ] **4 · 锁定单一执行路径** 复用已有 `resolvePipeline`、`writePipelineToConfig`、`validate_pipeline`。按目标方向与插件 ID 更新原实例，已存在的自定义值和顺序优先；没有才插入合规阶段。启用已禁用项复用原参数。无关项、未知字段、未授权项和旧旁路原样保留。高级编辑器直接操作同一个 `PipelineConfig`；不得在 `route_proxy_service.rs` 再叠加供应商执行链或创建第二份重试预算。脚本跨方向、跨阶段的合法调用不可按包 ID 一刀切去除。
- [ ] **5 · 绿灯与提交点** 重跑步骤 2 和 `pnpm exec vitest run tests/PipelineFlowEditor.test.tsx tests/AccountsScreen.test.tsx`，确认普通/高级双向操作、键盘与窄屏不丢信息。提交 `feat: edit account pipeline through task-oriented feature controls`。

## C · 先让供应商不写脚本也能查余额

### T7 · 把已有协议包装成可选驱动

**Files:** 新增 `native/src/services/balance_driver.rs`、`src/lib/relayBalanceForm.ts`、`src/components/accounts/BalanceDriverField.tsx`、`tests/BalanceDriverField.test.tsx`；修改 `native/src/services/{mod,route_relay_balance_service,route_credential_service,provider_account}.rs`、`native/src/models/{account_provider,route_relay_balance}.rs`、`src/lib/api/types.ts`、`src/screens/AccountsScreen.tsx`、`tests/AccountsScreen.test.tsx`。

**Interfaces:** `resolve_balance(config: &Value, provider: &str, catalog: &ProviderCatalog) -> Result<BalanceSelection, AppError>`；`BalanceSelection = Off | Builtin(RelayBalanceConfig) | Plugin { driver_id, settings } | Unavailable { driver_id }`。目录 `balance` 特性含 `drivers[]`、`recommended`；推荐选择不等于开启。账号存储按下表读取：

| `config_json.relay_balance` | 含义 | 执行 |
|---|---|---|
| 缺失 / 老格式 `none` | 关闭 | 单次与批次均不发请求 |
| `{ "provider": "new_api" }` 等旧对象 | 原协议 | 继续使用旧 `RelayBalanceConfig` 和 `RelayBalanceSnapshot`；`provider` 在此块仅表示面板协议 |
| `{ "driver_id": "demo-relay:main:wallet", "settings": {} }` | 专属查询 | T9 之前只读不可执行；缺插件不换成通用协议；不同时写 `provider` 和 `driver_id` |

- [ ] **1 · 写测试** `balance_driver_builtin_matrix`、`balance_driver_missing_is_not_off`：`assert_eq!(requests_when_off, 0)`；同包的两个账号可分别选 `new_api`、`sub2api`，重启回读不变。仅所有候选端点均不存在时允许 New API ↔ Sub2API 旧回退；401、403、网络不可达、业务错误、自定义端点均不得触发新回退。检查 `snapshot.provider` 记录实际应答方、账户级与 Key 级标记、换算、无限及零余额。
- [ ] **2 · 红灯** `cargo test --manifest-path native/Cargo.toml --lib balance_driver_`、`pnpm exec vitest run tests/BalanceDriverField.test.tsx`，预期尚不能从供应商声明选择驱动。
- [ ] **3 · 实现** 内置注册项直接委托原服务的 `fetch_snapshot` / `fetch_with_dialect_fallback`，不重写四个协议。复用旧 `custom` 端点、dotted paths 和面板账号凭据字段；未选择查询不要求填凭据。前端新建、编辑、列表徽标和批量刷新用同一解析规则；原创建入口仍只接原支持的驱动，需完整自定义配置走 T4 草稿。提取表单/快照解析，避免把未知驱动读成“关闭”再覆盖。关闭时只移出当前有效查询，必要参数留在该账号停用草稿，秘密仍在原秘密存储；切换实现不得沿用别的端点的快照或自动转交旧的面板授权。
- [ ] **4 · 绿灯** 重跑步骤 2、`cargo test --manifest-path native/Cargo.toml --lib route_relay_balance`、`pnpm exec vitest run tests/AccountsScreen.test.tsx`。以只有 `plugin.json` 的中转站本地包走一遍识别、选择驱动、保存、模拟单查与批查；不用编写 JS，不改宿主即能换推荐协议。
- [ ] **5 · 提交点** `feat: expose existing relay balance adapters to account providers`。

## D · 只为通用驱动覆盖不了的能力增加受限回调

### T8 · 分开执行短脚本和异步网络请求

**Files:** 新增 `native/src/services/{provider_runtime,provider_tasks}.rs`；修改 `native/src/services/{mod,plugin_service,provider_registry}.rs`、`native/src/models/{plugin,account_provider}.rs`、`native/src/app_state.rs`、`native/src/runtime.rs`，给 `AppState` 增加共享的 `Arc<ProviderTasks>`，运行时退出时停止任务。同步补齐 `native/src/{runtime_tests,web/router,web/video_routes,web/handlers/mod,imagegen/service,videogen/service,services/route_proxy_https_service}.rs` 的测试构造点。用上述模块内的假 transport 和实际本地包装载测试，不把 V1 的 `middleware.js` 变成联网脚本。

**Interfaces:** V2 可选 `contributes.provider_script.file = "provider.js"`，`api_version=1`；每个 `features[]` 以局部 `id`、`kind`、`handler`、请求模板和字段约束绑定本包实现。`providerStep(event, ctx) -> StepResult` 是同步 JS 入口，`event` 为 `start` 或 `response`，`StepResult` 只能是 `request { template_id, params }`、`done { value }`、`error { code }` 之一。`ProviderRuntime::step(&self, event: &ProviderEvent) -> Result<StepResult, AppError>`；`ProviderTasks::run(&self, scope: TaskScope) -> Result<ProviderOutput, AppError>`（async）。`TaskScope` 由宿主据当前账号、Provider、包、功能、配置版本及调用 ID 构建，脚本不能指定目标账号。T8 定义 T9 所列 `ProviderOutput` 及各返回类型，T9 负责将类型接入业务服务。

- [ ] **1 · 写测试** `provider_runtime_` 组：真实安装随机 ID 的仅声明包、带脚本包和非法包。让 JS 写一个全局计数器，并发调用 A、B 时 `assert_eq!((a.first_count, b.first_count), (1, 1))`；网络等待期间另一账号的正文 hook 能完成。拒绝未声明模板、替换主机、非 HTTPS、重定向、非公网目标、篡改认证头、超限响应、无限脚本和回调超预算；`assert_eq!(denied_transport_calls, 0)`，哨兵密钥不出现在 JS 输入和诊断中。
- [ ] **2 · 红灯** `cargo test --manifest-path native/Cargo.toml --lib provider_runtime_`，应缺少入口、执行器或授权检查。
- [ ] **3 · 实现加载边界** 仅支持本地包内固定文件名及 UTF-8 脚本，限制 256 KiB，拒绝目录越界和链接替换。加载前核对用户确认的清单与脚本内容摘要、引用和入口，内容变化时先暂停新实现并重新确认；使用独立 QuickJS 上下文，按任务隔离可变全局量，不复用 V1 的全局对象或敏感头事件。建议初始限额为每次计算 50 ms、每个运行时 64 MiB；锁和 JS 上下文不跨网络等待。V1 仍有旧 hook 输入边界，不将其描述为自动脱敏。
- [ ] **4 · 实现工作器** 由宿主按声明构造请求，模板固定方法、HTTPS origin、路径、允许的参数名、认证用途；脚本只能给结构化参数，不能指定认证值、账号或任意 URL。匹配域名和允许认证的 origin 分开验证；额外面板域名必须明确授权。禁跟随跳转，校验实际连接目标，限制响应，向脚本仅提供所需业务数据；输出按类型校验。首版预算建议每任务总计 15 秒、最多 3 次请求、单响应 1 MiB、每包并发 4、同账号同功能仅一个在途请求；预算只针对新增回调，不改旧余额服务的超时。取消、归档、切换 Provider、撤权或更新包均停止后续步骤。
- [ ] **5 · 绿灯与提交点** 重跑步骤 2、`cargo test --manifest-path native/Cargo.toml --lib plugin_middleware` 和 `cargo test --manifest-path native/Cargo.toml --lib plugin_service`；断言 V1 超时与安装回滚仍正常。提交 `feat: run bounded account-scoped provider callbacks through host effects`。

### T9 · 专属查询接入单查、批查和安全写回

**Files:** 修改 `native/src/services/{balance_driver,provider_tasks,route_relay_balance_service,route_model_fetch_service}.rs`、`native/src/models/{route_relay_balance,account_provider}.rs`、`native/src/database/repositories/route_credential_repository.rs`、`native/src/web/handlers/mod.rs`、`src/lib/{api/types,api/client,relayBalanceForm,accountFetchedModels}.ts`。测试在对应 Rust 模块与 `tests/{accountFetchedModels.test.ts,BalanceDriverField.test.tsx}`。

**Interfaces:** `ProviderOutput = Balance(ProviderBalance) | Models(Vec<FetchedRouteModel>) | Usage(UsageReading) | Action(ActionResult)`。新余额结果 `ProviderBalance` 采用旧快照的金额、单位、账户范围、时间及来源语义，但以 `driver_id` 标识实现。增加 `read_balance_snapshot(config: &Value) -> Option<BalanceReading>`，其中 `BalanceReading = Builtin(RelayBalanceSnapshot) | Plugin(ProviderBalance)`，读写原 `relay_balance_snapshot` 键，不给旧枚举伪造 `custom`；`commit_reading_if_current(pool: &SqlitePool, scope: &TaskScope, result: &ProviderOutput) -> Result<bool, AppError>`（async）。

- [ ] **1 · 写测试** `provider_reading_` 组：设置阻塞中的 A 查询，依次模拟关掉查询、换 Key、换驱动、换 URL、归档、禁包及同时编辑备注；前六种 `assert!(!committed)`，仅编辑备注时允许合并且备注保留。并发 B 不受影响。单查和批查都识别 `driver_id`，同批 A 失败 B 成功；响应缺值/解析失败不写 0，真实零写 0、无限单独标、用量不进余额、不同币种不加总。
- [ ] **2 · 红灯** `cargo test --manifest-path native/Cargo.toml --lib provider_reading_`，确认仅检查旧 `RelayBalanceConfig` 的批查会漏掉插件选择，或旧响应错误覆盖了新数据。
- [ ] **3 · 统一分派** 单次刷新和 `refresh_platform` 的入队条件均用 T7 解析结果。内置走原协议，专属调用 T8；无驱动、缺授权、缺插件、超时、无数据、失败分开诊断。保持批查结果顺序、并发上限 4 及逐账号错误隔离。不要对自定义驱动套内置回退。新结果只接受有限数字、明确单位、合法时间/状态；`checked_at` 和脱敏来源由宿主确定。账号列表、流量摘要和刷新接口读取两种快照，保留旧 `account_level` 与 `unlimited` 含义，不写官方 `quota_*`。
- [ ] **4 · 防止过期结果** 在短事务中重读当前行，只比较会影响这次任务的输入与授权版本，核对撤权及包版本；条件变化时丢弃并记录 `stale`。只合并目标快照，不把发起请求时的整行配置或 secret 写回。余额以外：模型回调转换为已有 `FetchedRouteModel[]` 供用户预览后选择，原 `fetch_route_models` 保持可用；`UsageReading` 有指标类型、数值、单位、范围和时间窗，独立展示；账单不得作为 Key 级余额。
- [ ] **5 · 绿灯与提交点** 重跑步骤 2、`cargo test --manifest-path native/Cargo.toml --lib route_relay_balance`、`pnpm exec vitest run tests/accountFetchedModels.test.ts tests/BalanceDriverField.test.tsx tests/TrafficScreen.test.tsx`；确认真正完成了延迟写回和批查场景。提交 `feat: dispatch plugin readings and commit only current account results`。

### T10 · 账号任务、授权撤销和诊断闭环

**Files:** 修改 `native/src/services/{provider_tasks,plugin_service,provider_account}.rs`、`native/src/web/handlers/mod.rs`、`src/lib/api/{client,types}.ts`、`src/components/settings/PluginsSettings.tsx`、`src/components/accounts/ProviderFeatures.tsx`、`src/lib/i18n.tsx`。测试放入 `native/src/services/provider_tasks.rs`、`tests/{PluginsSettings,ProviderFeatures,AccountsScreen}.test.tsx`。

**Interfaces:** `runAccountProviderFeature(input: {credential_id: string; feature_id: string; request_id: string}): Promise<ProviderTaskResult>`、`cancelAccountProviderFeature(requestId: string): Promise<boolean>` ↔ `account_provider_run`、`account_provider_cancel`。`ProviderTaskResult` 包含 `request_id, status, result, error_code`，不包含密钥、完整请求头、脚本堆栈或原始错误正文。状态 `completed | failed | cancelled | stale | unknown`。真实操作只接受已保存且获授权的账号，预览命令永远不调用它们。

- [ ] **1 · 写测试** `provider_task_` 组及 `account_actions_off_by_default`：同站账号 A、B 各有同名动作；A 未授权时 `assert_eq!(writes, 0)`，A 手动授权后同时双击 `assert_eq!(writes, 1)`，B 依旧关闭。覆盖重启后重复投递、请求已送达但响应超时、取消、禁用/卸载、同名包内容变更、旧界面结果迟到以及诊断脱敏。
- [ ] **2 · 红灯** `cargo test --manifest-path native/Cargo.toml --lib provider_task_`、`pnpm exec vitest run tests/PluginsSettings.test.tsx tests/ProviderFeatures.test.tsx`，确认缺少任务状态、授权或取消处理。
- [ ] **3 · 实现任务** 在已有 `plugin_scoped_state` / `plugin_effect_receipts` 的专用命名空间保存非敏感状态与操作回执，包含账号、包、Provider、功能及逻辑操作键；不得让 V1 脚本读写任务授权。写操作先原子占位，再执行，无需长事务。任务状态使用宿主保留的 `provider-task:<provider>:<feature>` 命名空间，授权记录另用 `provider-grant:<provider>:<feature>`，校验账号、内容摘要和允许的操作；不从可编辑配置或导入文件恢复授权。相同操作键不重复提交；当外部执行结果未知时显示“结果待确认”，不自动重试、不声称外部恰好执行一次。首版仅提供用户触发入口，不引入定时器。操作来源、账号身份与取消目标由宿主核验。
- [ ] **4 · 实现界面** 插件页展示域名、作用能力、权限、包版本和受影响账号数，安装/升级展示差异；新增权限、实现替换和来源变化必须重新确认，不延续旧授权。账号页展示各自的余额、模型和操作入口、时间、错误及取消按钮；危险操作提示范围和可能费用。全局禁用只使实现不可用，保留账号设置；缺失关键能力明确报错，不能自动绑定其他品牌。绑定旧账号的手动操作不能更新当前已切到的另一张账号卡。
- [ ] **5 · 绿灯与提交点** 重跑步骤 2 与 `pnpm exec vitest run tests/AccountsScreen.test.tsx`，使用假时钟、临时 SQLite 和可计数 mock 验证任务和 UI。提交 `feat: surface account-specific provider permissions tasks and diagnostics`。

## E · 证明这是公共插件接口，而不是两家厂商的特殊处理

### T11 · 交付三个可以独立安装的样例及开发指南

**Files:** 新增 `examples/providers/relay-demo/{plugin.json,README.md}`、`examples/providers/deepseek/{plugin.json,provider.js,README.md}`、`examples/providers/aliyun-model-studio/{plugin.json,README.md}`、`examples/providers/fixtures/{relay,deepseek,aliyun-model-studio}.json`、`docs/plugins/provider-api.md`、`scripts/provider-examples.test.mjs`；修改 `docs/plugins/{README,package-format,host-api,troubleshooting}.md`、`native/src/services/provider_registry.rs` 的集成测试。示例是 AI Switch 内部扩展包，不是单独的 OTools 应用。

**Interfaces:** 只使用 T1 的 `contributes.providers[]`、T6 的 `FeatureRecipe`、T7 的 `drivers[]`、T8 的 `providerStep`，不增加供应商专属命令。作者指南从最少的声明式包开始，再给出一个可运行的专属查询。

- [ ] **1 · 写测试** `provider_example_install_`、`examples_use_public_contract_only`：从本地目录安装，改写包 ID 再安装后 `assert_ne!(original.id, renamed.id)`；禁用其中一个包后另一包仍能识别。两个相同域名候选同时可用时 `assert_eq!(status, "ambiguous")`。用 fixture 校验每个公开字段和功能，不允许为样例偷偷注册宿主分支。
- [ ] **2 · 红灯** `node --test scripts/provider-examples.test.mjs`、`cargo test --manifest-path native/Cargo.toml --lib provider_example_install_`，确认缺少样例或配置未满足契约。
- [ ] **3 · 实现样例** `relay-demo` 不写脚本，只声明域名、推荐协议、可选 `new_api` / `sub2api` 与一个请求兼容模板；`deepseek` 验证自定义余额回调、金额字符串、不同币种、无数据与失效响应；`aliyun-model-studio` 验证多个明确的区域域名、兼容协议和模型预设，不为缺失的余额能力显示虚构的数字。实现前分别核对厂商官方文档，在示例 README 记录核对日期、出处、所需授权和数据口径；没有可核实 API 的能力不声明。不能用普通模型 Key 假设拥有云账单权限，也不需要真实 Key 完成自动化验证。
- [ ] **4 · 绿灯与提交点** 重跑步骤 2 和 `pnpm test:middleware-docs`，确保 V1 指南与示例仍有效。文档须包含最小清单、账号启用步骤、升级/卸载行为、权限及副作用、普通与高级配置对应表，以及“为什么识别到了供应商但没有发请求”的排错示例。提交 `docs: ship declaration and callback examples for account providers`。

### T12 · 集成验收与回退演练

**Files:** 新增 `native/src/services/provider_account/integration_tests.rs`，由 `native/src/services/provider_account.rs` 的 `#[cfg(test)]` 引入；新增 `tests/ProviderAccountJourney.test.tsx`、`docs/validation/2026-12-13-provider-registry-per-account.md`。回归 `native/tests/plugin_boundary.rs`、`tests/PluginBoundaries.test.tsx`、`tests/transport/otools-transport.test.ts`；本任务不修改配对仓或删除基线差异。

**Interfaces:** 使用 `dispatch_command` 与公开前端客户端，走真实目录安装、临时 SQLite 及 mock transport，不在验收里直接伪造 `ProviderCatalog` 或跳过账号持久化。

- [ ] **1 · 先锁验收** `provider_journey_two_accounts` / `account_journey_upgrade_disable_restore` 覆盖贯穿样例和旧 V1：首次保存 → 切换普通/高级 → 重启 → 升级模板 → 仅选 A 预览 → 取消 → 仅选 A 确认 → 禁用 → 卸载 → 重装恢复。每一步断言 `expect(unselectedWrites).toEqual([])`、`assert_eq!(unapproved_requests, 0)`；有冲突时展示明确结果，不吞掉用户原值。
- [ ] **2 · 定向验收** `cargo test --manifest-path native/Cargo.toml --lib provider_journey_`、`pnpm exec vitest run tests/ProviderAccountJourney.test.tsx tests/PluginBoundaries.test.tsx tests/transport/otools-transport.test.ts`。要求命中实际用例且全部通过；失败返回对应任务修正，不放宽断言。
- [ ] **3 · 全量验证** 执行下表命令，记录退出码、命中用例数、失败归属和基线差异。不能以过滤器返回 0 个测试、仅编译通过或只跑 mock helper 代替集成验证。
- [ ] **4 · 交互验收** 使用测试账号检查亮/暗主题、窄窗口、键盘导航、焦点恢复、错误提示和取消。新账号从输入地址到保存只需核对功能，不打开高级链；老账号仅改名称不会套模板。切换到自定义代理不会擅自替换已输入的地址；只迁移选中账号，未选账号无请求。保存以上实测结果，不预填“通过”。
- [ ] **5 · 回退与提交点** 对测试副本禁用 V2 包，确认老账号与 V1 插件仍工作，依赖专属能力的账号显示不可用且停止任务。恢复之前信任的包版本，重新核对权限后可恢复配置。回退不删除账号、不把未知 ID 改写为 `custom`；如需回退至不认识 V2 的旧应用，先备份并验证副本，不能假设旧客户端能无损编辑。提交 `test: verify provider lifecycle and per-account rollback`。

| 验证范围 | 执行命令 | 通过标准 |
|---|---|---|
| 原生库、命令、账号和边界 | `cargo test --manifest-path native/Cargo.toml --lib`；`cargo test --manifest-path native/Cargo.toml --test plugin_boundary` | 新旧测试均通过，官方身份和中间件边界未退化 |
| 类型、界面与构建 | `pnpm typecheck`；`pnpm test:run`；`pnpm build` | 类型、Vitest 和打包均通过，无意外网络调用 |
| 作者文档与可安装样例 | `pnpm test:middleware-docs`；`node --test scripts/provider-examples.test.mjs` | V1 示例不变，V2 示例通过公开接口校验 |
| 本地共享边界 | `pnpm shared-core:test`；`pnpm shared-core:check` | 与开工基线比较，不绕开 `shared` / `pending` / `host-adapter` 约束；未通过不得宣称同步完成 |
| 补充的跨仓核对 | 仅在已有获准的配对仓路径时运行 `pnpm shared-core:pair --peer "$env:AI_SWITCH_PEER"` | 只读比较。无配对仓时记“未验证”，不改动其他仓库 |
| 交付差异 | `git diff --check`；`git status --short` | 无本次引入的空白错误、密钥、测试数据或无关变更 |

## 评审索引

| 设计验收项 | 落地任务 | 关键证据 |
|---|---|---|
| 1、2、10 · 单一身份、域名、迁移 | T1–T5、T12 | 动态 ID 往返、冲突不猜选、官方保护、V1 不变 |
| 3、4 · 账号隔离、模板升级 | T4–T6、T8–T10、T12 | A/B/C 场景、并发响应、版本冲突、撤权后不写回 |
| 5、6 · 公共接口与驱动 | T1、T7–T9、T11 | 换包 ID 仍可用、无脚本中转、专属余额和区域预设 |
| 7、8、9 · 执行一次、安全与验证 | T6、T8–T12 | 不重复请求、无副作用默认值、结果未知不重试、模拟传输计数 |

**本轮停止点：** 只交付计划供评审，不开始 T1，不安装任何示例、修改账号数据或执行供应商网络请求。建议先验收 A–C，再开放专属脚本与任务。
