# 可视化账号余额显示实施计划

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task.

**Goal:** 在可视化账号节点及完整账号列表中展示已保存的中转余额，且没有余额数据时不显示。

**Architecture:** 保留现有安全账号摘要边界。后端从 `config_json.relay_balance_snapshot` 派生最小余额 DTO，前端在两个账号展示位置格式化同一 DTO。

**Tech Stack:** Rust / SQLx / serde_json；React / TypeScript / Vitest。

**Spec:** `docs/superpowers/specs/2026-11-29-traffic-account-balances-design.md`

## Global Constraints
- 不把完整 `config_json`、凭据或密钥返回给可视化。
- 只读已保存余额；没有有效 `remaining` 或 `unlimited` 时不显示徽标。
- 主图节点和完整账号列表保持一致。

## Review Focus
- 零余额仍应显示（零是有效读数）。
- 无限额无数字时显示本地化的“不限”。
- 缺失、非有限金额或错误格式不能误显示为 `$0.00`。

---

### Task 1: 账号摘要安全提供余额

**Files:**
- Modify: `native/src/models/route_credential.rs`
- Modify: `native/src/database/repositories/route_credential_repository.rs`
- Test: `native/src/database/repositories/route_credential_repository.rs`
- Modify: `src/lib/api/types.ts`

**Interfaces:**
- `RouteProxyAccountSummary.balance?: { remaining: number | null; unit: string; unlimited: boolean } | null`
- 从数据库投影读取 `config_json`，仅派生上述余额对象，不序列化原始配置。

- [x] 先添加数据库摘要集成测试：有限额 `$12.34`/`USD` 与无限额读数会出现在相应摘要中；无读数账号没有余额；响应不包含 `config_json` 或 secret 字段。
- [x] 运行该 Rust 测试，确认因摘要 DTO/映射尚未实现而失败。
- [x] 实现最小安全 DTO 与 `relay_balance_snapshot` 解析，并让摘要查询投影 `config_json` 后立即丢弃原值。
- [x] 重跑定向 Rust 测试并确认通过。

### Task 2: 可视化的两个账号列表展示余额

**Files:**
- Modify: `src/screens/TrafficScreen.tsx`
- Modify: `src/screens/TrafficScreen.css`
- Modify: `src/lib/i18n.tsx`
- Test: `tests/TrafficScreen.test.tsx`

**Interfaces:**
- 两处账号渲染使用相同安全 `balance` DTO；有限额值按现有账号余额徽标规则格式化，不限额文字走 `traffic` 翻译键。

- [x] 添加测试：有限额及无限额账号在主图和“全部账号”弹窗均显示；缺少余额的账号两处都不显示余额。
- [x] 运行定向 Vitest 并确认新断言按预期失败。
- [x] 实现共享显示逻辑、轻量徽标样式和中英文标签；保持账号名称和并发计数布局不变。
- [x] 运行定向 Vitest（24 项通过）、全量 `npm run test:run`（2 个未触及的既有测试文件共 4 项失败）、`npm run typecheck` 与 Rust 定向测试（通过）。
