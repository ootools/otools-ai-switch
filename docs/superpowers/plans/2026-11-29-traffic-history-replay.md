# 可视化请求回放与实际上游模型显示实施计划

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 在现有流量拓扑中实时显示实际上游模型及真实上游扣款动画，并可对指定时间区间的代理请求记录分页加载、倍速回放与定位。

**Architecture:** 扩展当前实时活动事件，使其携带可确认的模型和完成费用；增加只读、稳定游标分页的回放查询；前端把回放事件转换为拓扑活动状态，并通过独立播放器状态与现有实时状态互斥呈现。保留当前实时订阅和余额徽标行为，回放中不展示当前余额快照。

**Tech Stack:** Rust、SQLx/SQLite、serde、Tauri/Web command dispatch；React、TypeScript、TanStack Query、Vitest。

**Spec:** `docs/superpowers/specs/2026-11-29-traffic-history-replay-design.md`

## Global Constraints
- 费用动画只用 `price_source = upstream` 的有效正数费用；估算、缺失、零或无效金额不动画。
- 不用 Token 数量推算或代替扣款；不由当前余额快照倒推历史费用或余额。
- 回放只读取代理请求记录，不与本地会话记录合并；请求重试尝试保持为不同回放事件。
- 回放时间范围为本地输入转换出的 RFC 3339 半开区间 `[since, until)`，按请求记录 `created_at` 过滤。
- 历史分页必须稳定排序且无静默截断；取消或切换模式后不能提交旧查询结果。
- 不传递账号完整配置、凭据或密钥； wire 阶段无法确认的实际模型必须为空/未知。
- 保留工作区所有预先存在的未提交改动；不清理、不回滚、不提交无关改动。

## Review Focus
- 最终出站请求无法解析模型，或 wire 中间件改写请求：不得显示成客户端请求模型；由 Task 1 的路由服务测试覆盖。
- 上游费用字段与币种不匹配、为零/负数或标记为 estimated：不得产生动画；由 Task 1/3 的纯逻辑和事件测试覆盖。
- 同一时间戳多条历史记录、跨页游标及半开区间端点：不可重复或漏记；由 Task 2 的 SQLite 测试覆盖。
- 加载期间取消、快速切换时间区间或模式：旧页/旧定时器不能覆盖新状态；由 Task 3/4 的假时钟测试覆盖。
- 记录引用已归档或已删除账号、老记录缺少模型字段：仍回放记录并安全使用历史名称，不伪造模型或历史余额；由 Task 2/4 测试覆盖。

---

## 文件与职责

- Modify: `native/src/services/route_proxy_active_attempts.rs` — 活动事件模型、显式携带模型的开始注册和完成费用的结束事件。
- Modify: `native/src/services/route_proxy_service.rs` — 从最终出站 body 获取模型，并让流式/缓冲式结束事件在 usage 核算后带上真实费用。
- Modify: `native/src/models/route_pool.rs` — 安全的回放行、分页游标/页 DTO 与最小费用 DTO。
- Modify: `native/src/database/repositories/route_pool_repository.rs` — 只读、半开时间窗、稳定游标分页查询。
- Create: `native/src/core/traffic_replay.rs`; Modify: `native/src/core/mod.rs` — 时间窗校验及分页大小归一化。
- Modify: `native/src/web/handlers/mod.rs` — 注册回放 IPC 命令及验证命令输入。
- Modify: `src/lib/api/types.ts`, `src/lib/api/client.ts` — 实时与回放 DTO、分页查询客户端。
- Create: `src/lib/trafficReplay.ts`; Create: `tests/lib/trafficReplay.test.ts` — 分页收集、时间序列调度、费用资格判断等纯逻辑。
- Modify: `src/lib/trafficState.ts`, `src/lib/useTrafficActivity.ts` — 保持实时状态顺序/快照逻辑，兼容模型与结束事件中的费用。
- Modify: `src/screens/TrafficScreen.tsx`, `src/screens/TrafficScreen.css`, `src/lib/i18n.tsx` — 模式切换、日期范围、播放器、活动模型标签、扣款动画及本地化。
- Modify: `native/src/services/route_proxy_active_attempts.rs`、`native/src/database/repositories/route_pool_repository.rs`、`native/src/web/handlers/mod.rs` 内既有测试模块；Modify: `tests/TrafficScreen.test.tsx` 与新增纯逻辑测试 — 覆盖各自边界。

## Task 1: 实时事件携带模型和实际扣款

**Interfaces:**
- `ActiveProxyAttempt` 添加 `requested_model?: string | null`、`upstream_model?: string | null`（Rust 端为 `Option<String>`）。
- 新增 `RecordedCharge { amount_micros: i64, currency: String }`（currency 仅 `usd` / `cny`）。`ActiveProxyAttemptEvent.charge: Option<RecordedCharge>` 只用于 finished 事件；开始事件为 None。TS 对应可选 `charge?: RecordedCharge | null`。
- 保留旧 `begin_in_generation(...)` 行为以兼容调用点；新增 `begin_in_generation_with_models(&self, generation: u64, request_id: &str, platform: &str, client_key: Option<&str>, credential_id: &str, credential_name: &str, requested_model: Option<&str>, upstream_model: Option<&str>) -> Option<ActiveProxyAttemptGuard>`。
- `ActiveProxyAttemptGuard::finish_with_charge(self, charge: Option<RecordedCharge>)` 发出唯一 finished 事件；普通 Drop/clear 仍结束但不附费用。`RecordedCharge::from_usage(&RouteUsageBreakdown) -> Option<RecordedCharge>` 只接受 upstream 来源、货币与 USD/CNY 字段相符且金额为正的记录。
- 活动模型提取基于最终交给 HTTP client 的 wire body；无法解析时传 `None`。费用通过 `RouteUsageBreakdown` 的 `price_source`、`price_currency` 与对应微单位字段派生：只接受 upstream + 对应有效正数金额。

- [x] **Step 1: 先为实时 registry 写失败测试**：开始事件和快照保留模型；`finish_with_charge` 的 finished 事件带费用；普通 Drop 与 clear 生成无费用 finished 事件，且只完成一次。
- [x] **Step 2: 运行定向测试，确认新测试因 DTO/方法尚未实现而失败。**
  Run: `cargo test --manifest-path native/Cargo.toml route_proxy_active_attempts -- --nocapture`
  Expected: 新增字段/方法的测试失败，既有测试继续编译运行。
- [x] **Step 3: 写失败测试覆盖费用派生及模型提取**：upstream USD/CNY 正数映射成功；estimated、缺失、零、负数、未知币种返回 `None`；最终 wire body 改写模型后显示改写值，不可解析时为空。
- [x] **Step 4: 运行相关 route proxy 定向测试确认失败，再实现最小 DTO/guard 和出站提取。** 保持开始活动发生在发送请求前；缓冲及流式路径将现有提前 Drop 移到 usage 已得到且 request 记录已写入之后，仅在 usage 行成功写入后从其真实 upstream 费用生成 charge 并调用 `finish_with_charge`；写库失败、传输失败、取消或没有真实费用时正常无费用结束。
- [x] **Step 5: 运行 registry 和路由服务测试确认通过。**
  Run: `cargo test --manifest-path native/Cargo.toml route_proxy_active_attempts -- --nocapture`；`cargo test --manifest-path native/Cargo.toml real_time_attempt_ends_with_persisted_upstream_charge_and_final_wire_model -- --nocapture`。
  Expected: 新事件在 start/finish 生命周期中只发出一次，费用无估算回退。

## Task 2: 安全的历史回放分页接口

**Interfaces:**
- `TrafficReplayCursor { created_at: String, id: String }`。
- `TrafficReplayEvent { id: String, created_at: String, platform: String, client_key: Option<String>, account_id: Option<String>, account_name: Option<String>, success: Option<i64>, attempt: Option<i64>, duration_ms: Option<i64>, requested_model: Option<String>, upstream_model: Option<String>, price_usd_micros: Option<i64>, price_cny_micros: Option<i64>, price_currency: Option<String>, price_source: Option<String> }`；不要返回原始 `metadata_json`。
- `TrafficReplayPage { events: Vec<TrafficReplayEvent>, next_cursor: Option<TrafficReplayCursor> }`；TS 另增 `RecordedCharge { amount_micros: number; currency: "usd" | "cny" }`。
- Repository `list_traffic_replay_events(pool: &SqlitePool, since: &str, until: &str, cursor: Option<&TrafficReplayCursor>, limit: i64) -> Result<TrafficReplayPage, AppError>` 以 `(created_at, id)` 升序 keyset 分页，只选 `metric_type='request'`；core `get_traffic_replay_events_core(pool: &SqlitePool, since: String, until: String, cursor: Option<TrafficReplayCursor>, limit: Option<i64>) -> Result<TrafficReplayPage, AppError>` 校验 RFC 3339、归一化为 UTC 后 `since < until`，将页大小限制到 1..=500。
- Web/JS 命令名：`get_traffic_replay_events`；TS `getTrafficReplayEvents(input: { since: string; until: string; cursor: TrafficReplayCursor | null; limit: number }): Promise<TrafficReplayPage>`，浏览器端每次读取一页，直到 `next_cursor = null`。

- [x] **Step 1: 写 SQLite repository 失败测试**：半开端点、同时间不同 ID 稳定顺序、跨页不重不漏、只含 request 指标、已删除/归档账号名回退 metadata、老行模型缺失为空、响应不含完整配置/metadata。
- [x] **Step 2: 运行测试确认失败。**
  Run: `cargo test --manifest-path native/Cargo.toml traffic_replay_page -- --nocapture`
  Expected: 查询方法/DTO 尚不存在导致测试失败。
- [x] **Step 3: 实现回放 DTO 与 SQL 游标查询**：SQL 使用 `created_at >= since AND created_at < until`，since/until 在 core 统一归一为 UTC RFC 3339；cursor 条件为时间更晚或时间相同且 ID 更大；查询 `limit + 1` 判断是否有下一页，返回稳定 next cursor。
- [x] **Step 4: 写 core 与 web dispatcher 失败测试**：无效/相等/倒置日期范围报验证错误；页大小小于 1 或大于 500 被安全归一；命令返回指定时间范围的安全页。
- [x] **Step 5: 实现 core 校验和 `get_traffic_replay_events` 命令，并在 `src/lib/api/types.ts`/`client.ts` 对齐接口。**
- [x] **Step 6: 运行 repository/core/handler 定向测试确认通过。**
  Run: `cargo test --manifest-path native/Cargo.toml traffic_replay -- --nocapture`
  Expected: 时间过滤、游标边界、安全 DTO 与命令输入测试全部通过。

## Task 3: 可取消的回放加载与时间调度纯逻辑

**Interfaces:**
- 新建 `type TrafficReplayPageLoader = (input: { since: string; until: string; cursor: TrafficReplayCursor | null; limit: number }) => Promise<TrafficReplayPage>`。`loadTrafficReplayEvents(fetchPage: TrafficReplayPageLoader, since: string, until: string, onProgress?: (loaded: number) => void, isCancelled?: () => boolean): Promise<{ status: "complete" | "cancelled"; events: TrafficReplayEvent[] }>` 顺序读取所有页；取消后不再请求下一页，也不把部分数据标记为完整。
- 新建 `buildTrafficReplaySchedule(events: TrafficReplayEvent[], speed: 0.5 | 1 | 2 | 4): Array<{ event: TrafficReplayEvent; delay_ms: number }>`：先按 `(created_at, id)` 排序；将相邻记录间隔除以 speed 后再限制为最多 3000ms（0.5/1/2/4）；每条记录在时间轴保留原始记录时间。
- 新建 `getRecordedCharge(event: TrafficReplayEvent): RecordedCharge | null`：仅 upstream 且对应币种的微单位字段为有效正数时产生动画金额。

- [x] **Step 1: 为分页取消、跨页顺序、重复时间戳、空记录和 next cursor 结束条件编写 `tests/lib/trafficReplay.test.ts`，先验证失败。**
- [x] **Step 2: 实现 `src/lib/trafficReplay.ts` 的页加载纯函数并通过上述测试。**
- [x] **Step 3: 为 0.5/1/2/4 倍速、长空档压缩、相同时间先后稳定及 upstream/estimated/缺失金额写测试。**
- [x] **Step 4: 实现 schedule 与费用纯函数；运行 `npm run test:run -- tests/lib/trafficReplay.test.ts`。**
  Expected: 新增纯逻辑测试通过；取消状态不会返回“完整”数据集。

## Task 4: 在拓扑中接入实时标签与历史播放器

**Interfaces:**
- `useTrafficActivity()` 返回 `{ snapshot, error, refresh, recentFinishes }`；`recentFinishes` 只收录按 epoch/sequence 确认接受的 finished 事件，去重并最多保留最近 32 条。`TrafficScreen` 有独立 `mode: "live" | "replay"`；live 使用最新快照，replay 使用播放器生成的活动 attempts。模式切换后不复用对方的数据源。
- 回放 UI 提供本地 datetime 起止、加载/取消、播放/暂停、按事件定位的进度条、0.5×/1×/2×/4×倍速；初始时间范围默认为最近 1 小时但需用户主动加载，默认 live。播放结束保持最后位置，重新播放从头开始。
- 活动账号节点显示当前活动的 `upstream_model`；同账号多条活动按模型去重并显示多个标签/计数。未知模型显示本地化占位文本。
- 完成事件/回放事件的有效费用使用对应账号节点的短暂红色 `−金额` 动画；若实时完成事件的账号已不在当前目录，按事件中的账号名临时构造节点以完成动画。新费用动画使用可清理的超时/animationend 生命周期，不覆盖余额 badge。
- Replay catalog 由查询事件的 `client_key` 补齐客户端，并由历史账号字段补齐账号；不存在的账号使用历史名称。进入 replay 会停止本地模拟模式，隐藏当前 balance badge；live 保持当前余额和模拟模式行为。

- [x] **Step 1: 在 `tests/lib/trafficState.test.ts` 添加重复/过期 finished 序号不被再次接受的测试；在 `tests/TrafficScreen.test.tsx` 添加实时模型/多模型/未知模型标签及费用动画测试，estimated/零/缺失费用不得有动画。运行并确认新增断言失败。**
- [x] **Step 2: 为播放器 UI 编写测试**：切换模式查询、日期无效不请求、分页 loading/cancel、播放/暂停、快进速度变化、进度定位、无记录状态、回放隐藏余额、缺失账号使用历史名，以及切回实时态不串数据；确认先失败。为实时费用事件增加去重验证，同一 attempt 的重复/过期序号只动画一次。
- [x] **Step 3: 在 `TrafficScreen.tsx` 增加回放读取/播放器状态，调用 Task 3 函数并转换每个历史 row 为拓扑活动事件；为异步查询/定时器加 generation/cleanup，防止过时响应与组件卸载污染状态。**
- [x] **Step 4: 添加模型标签和费用动画组件/样式，更新 `src/lib/i18n.tsx` 中英文本；遵循 `prefers-reduced-motion`，并在窄屏与账号溢出弹窗中不挤掉现有余额/并发信息。**
- [x] **Step 5: 运行回放及实时前端测试。**
  Run: `npm run test:run -- tests/TrafficScreen.test.tsx tests/lib/trafficReplay.test.ts tests/lib/trafficState.test.ts tests/lib/trafficLayout.test.ts`
  Expected: 所有新增与相关既有测试通过。

## Task 5: 集成验证与回归

- [x] 运行格式/静态检查：`cargo fmt --manifest-path native/Cargo.toml -- --check` 与 `npm run typecheck`。
- [x] 运行本功能 Rust 测试：`cargo test --manifest-path native/Cargo.toml route_proxy_active_attempts -- --nocapture`、`cargo test --manifest-path native/Cargo.toml traffic_replay -- --nocapture` 及新增路由服务实际模型测试。
- [x] 运行本功能前端测试：`npm run test:run -- tests/TrafficScreen.test.tsx tests/lib/trafficReplay.test.ts tests/lib/trafficState.test.ts tests/lib/trafficLayout.test.ts`。
- [x] 检查 `git diff --check` 与变更文件清单；确认只改本计划涉及文件，未覆盖或清理开始前既有未提交修改。
- [x] 若全量测试失败，区分本次回归与工作区已有失败；修复本次引入的问题，并向用户报告无关既有失败的文件与测试名。
