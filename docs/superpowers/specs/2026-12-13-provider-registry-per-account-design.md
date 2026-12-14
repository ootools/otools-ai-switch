# 将 Provider 分类升级为逐账号供应商集成设计

日期：2026-12-13
状态：修订提案，待用户审阅；批准后再写实施计划。

## 意图

把 AI Switch 现有的 route-credential `provider` 分类扩展成开放、可扩展的供应商注册表：插件注册实际供应商、声明官方接口域名、可选功能和账号配置模板。**不增加平行的 `integration_id`，也不添加可写的跨账号供应商设置。** 供应商插件虽然全局安装和受信任，但它的各项能力在匹配后的每个账号独立启用、独立配置、独立运行。域名识别在新增账号时自动选出当前账号的 Provider 并应用其逐账号默认模板；已有账号只提示或由用户逐个/选择目标账号应用，不因安装插件而静默批量变更。

目标是既让普通用户不用手工拼请求、响应和错误处理中间件，又保留逐账号差异与现有高级执行链。首期面向 API Key / route credentials。**不提供 Magpie 兼容层、Node ESM 运行时或 Magpie 插件原样安装支持。**

## 当前实现基线

- `RouteCredential.provider` 在数据库中已有明确字段，但 API accounts 受 `AccountProvider::parse_api` 和 `src/lib/accountProviders.ts` 等少量固定分类约束；现有 API id 包括 `custom`、`openrouter`、`packycode`、`agentrouter`。Provider 字段还承载 OpenAI/Claude/Gemini/Grok 等官方账号身份：改为开放 registry 时保留这些内置保留值与官方 OAuth 分派，不允许任意 API plugin 充当官方账号。
- `platform`、`interface_format` 描述请求平台/协议，不是供应商品牌；`native/src/models/provider.rs` 是另一类模型目标配置，不是账号的供应商身份。
- 插件包 manifest 目前提供声明式 provider presets 和可选逐账号 `middleware.js`。逐账号 pipeline 保存在账号配置中，request、response、recovery 阶段由 `native/src/services/plugin_middleware.rs` 执行。
- relay balance 已有 `RelayBalanceProvider`：`new_api`、`sub2api`、`ai-switch-saas` 与 `custom`，结果规范化为 `RelayBalanceSnapshot`。查询、错误处理、New API/Sub2API dialect fallback 和测试均已存在；扩展时复用，不重写或回归破坏这些行为。当前 custom 支持配置端点与 JSON dotted paths，余额设置保存在账号 `config_json.relay_balance`。

## 目标

1. 把现有 `RouteCredential.provider` 的**封闭候选列表**升级为动态 provider registry。内置 Provider 与插件贡献 Provider 用同一套稳定字符串 id；现有 `provider` 字段和已保存 id 兼容。不得再增加另一个并行供应商身份字段。
2. 允许 Provider 插件声明精确官方 hostname 或明确许可的子域规则。新建账号时按 Base URL 匹配并预选 Provider；保存创建只作用于当前账号。已有账号的匹配只展示建议或由用户明确选择要更新的账号后应用，不静默更改全部账号。
3. provider plugin 的功能、enablement、配置、query cursor/cache 和任务记录均按 `credential_id + plugin_id + feature_id` 隔离。账号 A 的修改、密钥或状态不可变更/泄露至账号 B。
4. provider 声明默认值及可重用的配置描述；新增匹配账号时把默认模板**复制一份至这个账号自己的配置**。不是跨账号继承或可编辑的全局供应商设置。已有账号不会因 plugin 更新/默认值修改而自动重配；用户可查看差异并对选中账号分别应用。
5. 将余额查询升级为可发现、可选的 driver registry。账号可分别选用已有 New API、Sub2API、AI Switch SaaS、现有 Custom JSON driver，或启用该供应商插件实现的专属查询逻辑；统一规范化输出和诊断。保持旧的 `relay_balance` 读取/写入和行为兼容。
6. 允许供应商插件渐进增加 API Key 账号所需的 provider 行为，例如默认 Base URL 和模型、模型发现、用量/额度/余额、请求/响应兼容、账号级缓存及明确授权的账号操作；不要求每个包实现全套方法。
7. 普通界面以“供应商 + 能力开关 + 常用参数”配置当前账号，高级视图继续提供请求/响应/恢复原始 pipeline 与诊断。
8. 使用 DeepSeek 与阿里云模型服务的供应商插件样例，证明 provider 由 manifest/插件注册、协议复用现有桥接、余额方法可选择或自定义，且宿主无厂商特判。

## 非目标

- 引入 Magpie `auth.loader.fetch`/SDK/插件兼容运行时。
- 引入 Node/npm 任意依赖、CDP 读取用户浏览器或任意 shell 权限。
- 新建任何可变的跨账号供应商配置，或安装 Provider 后自动重配所有已存账号。
- 将 `platform` / `interface_format` 改为供应商品牌 id。
- 重写 New API、Sub2API、AI Switch SaaS 余额协议、fallback、单位或错误语义。
- 在无每账号明确配置/授权时开启每日签到、抽奖、其他账号变更操作或有费用的模型探测。
- 宣称云平台账单、workspace 用量、剩余额度和可充值钱包余额是同一计量。

## 方法选择

### A. 只让现有 pipeline 支持 provider 条件

只在逐账号 middleware 上加 provider 筛选，仍不能开放当前硬编码的 Provider 分类、模型发现或专用余额能力；单纯 pipeline preset 也无法表达供应商生命周期。提供商默认值可以作为账号创建时复制的模板，但不足以独自构成注册表和通用能力接口。

### B. 开放现有 Provider registry，插件注册供应商，账号独立保存有效配置（推荐）

升级当前 `provider` 分类的封闭校验和 UI 数据源，兼容既有 id。插件 manifest 注册一个或多个真实 Provider、域名和 capabilities；选定匹配 Provider 后，宿主只为**当前账号**物化默认模板副本。所有 feature 的启停/参数、余额驱动与查询状态都由该账号单独保存。复用现有 middleware 插件动作与余额 driver；新 Provider 生命周期 hook 按受限的共享宿主 API 扩展。此方法在用户可见身份上不复制概念，也不让供应商配置隐式传播到其它账号。

### C. 在 host 为 DeepSeek、阿里云等每个 Provider 写特判

容易先发布个别实现，但扩充每个品牌都要改宿主，无法提供公共插件架构。拒绝。

## 设计决定

### 一个供应商身份：动态化既有 `provider`

- `RouteCredential.provider` 是 route credential 的供应商身份，也是插件 provider registry 的 key。保留当前合法 id，不新增 `integration_id`。
- 内置 provider descriptors 与插件 descriptors 统一从宿主 API 提供。插件包 id 与它注册的 provider id 都需 namespaced 且稳定；已有账号只保存 provider id，无需再保存另一个集成身份。
- `platform` 和 `interface_format` 继续只描述客户端/线协议。比如 DeepSeek Provider 可以使用兼容的现有 API 协议 bridge，但不让 bridge id 冒充供应商。
- 新增/编辑账号时读取可用 provider descriptors、官方预设、默认 hostname 和 capability UI。hostname 唯一命中时自动预选并载入该账号的本地默认配置；多个匹配或自定义代理域时要求用户在此账号明确选择。保存 API key/账号是应用该本地 Provider 配置的边界。
- 显式手工 Provider 选择优先于域名检测。对于已存在的 `custom`/其他 Provider 账号，显示匹配项和迁移/应用预览；用户可逐个选择账号，确认后写入各账号各自的 Provider 与配置。严禁安装或启用插件即改写全部匹配账号。
- 使用可信 Hostname 解析与规范化：DNS 主机小写、IDNA、末尾点和端口处理；精确主机优先；仅当 manifest 明确声明时才接受子域。URL 的路径/query、字符串包含和非 DNS 后缀不得触发匹配。冲突时绝不猜选。

### 配置是每账号本地副本，不是跨账号 Provider 配置

Provider plugin 在 manifest 中声明 capability schema、表单 schema、默认 provider settings、默认 feature 状态与兼容性需求。它们是**插件发布物里的只读模板**。在新增账号时选定 Provider 后，将发布物中的模板物化为该账号自己的配置副本（常规兼容功能可依 manifest 推荐初始化；联网轮询、敏感数据读取、数据写入、有费用/外部副作用的功能默认关闭）。副本随后按账号编辑：

- 编辑账号 X 不改变账号 Y，也不影响其它账号列表/请求。
- 新 Provider 插件默认值只用在之后创建的匹配账号；已存在账号不会因安装或更新而改变。
- 对已存在账号应用新版默认值必须在账号级明确预览并确认；界面的批量操作必须让用户先选好账号并逐个执行相同迁移，不允许按 host 隐式 bulk-write。
- 每项 capability 有独立显式 `enabled`/`disabled`、设置及配置 schema；默认中有副作用的任务默认关闭。账号关闭 provider capability 时不执行该 handler，但保留其配置；重新启用时恢复该账号自己的配置。
- `provider` ID 手工变更但 plugin 缺失、禁用或版本/API 不兼容时保留该账号选择/配置，展示“插件未安装/不可用”和恢复动作；绝不静默换成另一个 Provider。
- 账号级 pipeline 仍是可组合的高级扩展。若 provider capability 与 account pipeline 调用同一插件、hook 或功能，执行计划须去重并明确优先级和诊断；不得重复运行造成重复收费/动作。高级配置修改仍须留在账号本身。

### Provider 插件和执行模型

统一 package manifest 以贡献 `providers[]`（provider id、label、recognized hostnames、platform/interface preset、capabilities、schema/defaults、所需 API version）。现有 `provider_presets[]` v1 包和仅 middleware 包继续安装/读取；升级 schema 不能破坏旧包。

具体异步模型遵循以下原则：

- Provider 的可编程逻辑运行在受限 QuickJS / 公开 SDK 中，仅执行有版本契约的同步 callback，不加载 Node 内建模块/npm 依赖，不给 browser CDP、Tauri 或 shell。
- 网络 I/O/等待/调度由宿主 bounded async worker 承担；callback 返回明确的 request/effect plan，宿主按 manifest 的 HTTPS host/capability 白名单执行、超时、取消、限制响应体，然后把规范化结果送回对应账号/插件 callback。Hook 不直接获得任意 `fetch`。
- Provider handler 每次只收到当前账号范围内的配置与遮蔽凭据引用；不允许按其他 `credential_id` 读取/操作账号。Host 代理认证写入请求，避免将 api key 暴露给通用诊断、日志或不受限网络调用。保留现有 request/headers hook 的明确敏感输入告警，不把新 provider API 宣称为普遍脱敏能力。
- 长任务不运行在现有约 50ms 正文 hook 时限中，具有各自的超时、取消、按 provider/账号并发上限、去重/idempotency key 和结构化诊断。
- 签到/其他写操作单列 capability，要求用户在该账号明确开启并可手动触发/查看状态。浏览器 OAuth/CDP 不是首期范围；未来只能用独立、origin 限定的宿主登录能力设计。

### 可组合的余额/用量 driver

余额 driver 是 Provider capability 描述符中的实现选项及账号级配置，而不是把每个新插件 id 硬编码进当前闭合 `RelayBalanceProvider` enum：

1. 提供内置 driver `new_api`、`sub2api`、`ai-switch-saas`，保持现有代码路径、错误/fallback 行为及快照不变。供应商 manifest 可声明其推荐的一种或多种；账号选择一项或明确关闭。
2. 保留 `custom` JSON-path driver 作为不写脚本的通用中转站方案。可评估将自定义 method/auth/header/body schema 做成 descriptor，仍须由宿主限制出站 URL、响应长度和 timeout。
3. 允许 provider 插件注册自己命名空间下的余额/用量 callback。插件定义从有限响应映射到现有 `RelayBalanceSnapshot`，Host 执行受限网络 I/O 并校验单位、数值、日期和来源。缓存和错误只写当前账号。
4. 对无法合理映射成“余额”的数据使用分开的 usage/billing capability 与适配器，不把历史账单、预付金、订阅 Token Plan 配额互相换算为剩余额度。具体 driver id 字符串可动态解析；未知 driver 保留在账号配置中但不执行，显示明确的插件缺失诊断。
5. 旧 `config_json.relay_balance` 继续按原格式回读。升级时不将旧账号余额驱动改成插件默认值；由每账号预览/用户确认完成迁移。

DeepSeek 与阿里云模型服务用于验证不同 Provider API 的样例设计；具体余额、用量、账单及套餐 Credits 接口和计量边界应在实施时分别核验官方文档，不应把其中一种指标冒充另一种。

### 简化后的设置体验

- **安装/插件页**：显示包的 Provider registrations、声明域名、权限/capabilities、API 兼容性、提供的余额 drivers，以及插件是否可信/可用。全局状态只控制插件代码可否使用，不保存 Vendor 使用中的账号参数，不开跨账号能力。
- **账号新增**：URL 识别出唯一 Provider 后自动选择并填入当前账号的默认 Base URL、协议选项和 capability config；显示 Provider 和将开启的功能供用户核对。账号保存后仅此账号生效。常规请求/协议功能可按 manifest recommendation 初始化；联网轮询、敏感数据、写操作、有费用/副作用任务需按该账号显式选择。
- **账号配置页**：以能力（模型发现、请求兼容、响应兼容、余额/用量、恢复、账号任务）展示单账号开关和常用字段；信息注明“Provider 推荐值 / 本账号修改值”及 source。普通情况不要求用户操作 request/response/recovery 三条链。
- **高级设置**：继续显示该账号最终有效 hook 执行顺序、middleware 链、复杂字段和诊断。各特性 UI 改同一个账号本地配置模型，不引入与 raw pipeline 冲突的第二套可写设置。
- **已有账号**：匹配建议和单账号 diff；用户手工选定需要更新的 credential，再预览写入/禁用的 capability。应用 N 条匹配时必须呈现 N 个明确选中的账号，并将配置分别落到每个账号。
- **插件升级/卸载**：展示哪些账号已选了该 Provider 及会有哪些新能力/不兼容/缺失；升级后插件实现可对已启用它的账号生效，但任何账号参数不自动迁移。卸载保留账号 provider id 与本地设置，不能改写别的账号或静默降级。

## 验收要点

1. provider registry 以开放字符串注册；native 校验、前端供应商筛选、账号创建/编辑、导入导出都支持 plugin-defined id，现有 provider id、缺失插件引用和未知配置可往返保存。
2. 自动主机匹配只对当前正在创建/编辑的账号选择 Provider。多个 hostname 冲突可解释、手工选择优先；已有账号仅建议/经选定迁移，安装后没有任何未选择账号产生配置变化。
3. 逐账号隔离测试：两个相同 hostname、相同 Provider 的账号可以有不同 feature enablement、余额 driver/secret、pipeline 和任务状态；更新账号 A 的任一项，账号 B 的序列化、查询和执行无变化。
4. 默认值物化只写入当前账号；升级模板只影响新账号；已选账号的预览/确认迁移不会更改未选账号。
5. 随机 plugin id 注册新 Provider 并运行一般 capability hook；host、repository、balance dispatch 无 DeepSeek/Aliyun 专属条件分支。
6. `new_api`、`sub2api`、`ai-switch-saas`、旧 `custom` 请求和相关测试保持；动态 driver 能验证账号作用域、Host allowlist/SSRF、HTTPS 限制、redirect、timeout、max body、非数字/null 数据、单位及时区。
7. 每账号 pipeline 和 provider callback 若重复贡献时执行一次且诊断有确定来源；错误、超时、取消和凭据过期不误记成账号余额 0，也不重复执行副作用。
8. 副作用能力每账号默认关闭，无真实 Key 的自动化测试，且 UI 显示作用账号、被请求域名及可能的费用/账号状态变化。
9. 真实供应商只使用官方公开文档和 mock 本地服务测试；不得自动对用户实际账号签到、操作余额或发起收费探测。
10. 插件 ID、Provider ID、现存账号设置、plugins v1 包和 schema migration 在无损导入/更新/卸载场景有覆盖。

## 提案建议

选择方法 B：provider 身份本身升级成扩展注册表，不加第二种供应商身份；Provider plugin 代码全局安装/受信任，但匹配、特性启用、配置和数据写入都按账号管理。manifest 提供不可变默认模板，新账号自动匹配并把模板物化到当前账号，旧账号只有在用户选中后才应用；现有 New API/Sub2API 等余额逻辑成为可选择的公共 driver，插件可贡献自定义余额/用量 driver。默认运行时不支持 Magpie 兼容，也不引入任意 Node 插件进程。
