# 生命周期、钩子和阶段

插件可声明下列 hook。清单只应包含脚本实现且确实需要的 hook。变换 hook 返回 `null` / `undefined` 表示不改变输入；需要持久化或恢复动作时，使用允许动作的生命周期 hook，而不是正文变换 hook。

## Hook 一览

| Hook | 输入用途 | 返回约定 | 常用能力 |
|---|---|---|---|
| `onRequest(body, ctx)` | 请求 JSON 正文，在一个或多个请求阶段运行 | 新 JSON 正文，或 `null` | `request.transform` |
| `onRequestHeaders(event, ctx)` | 请求头；`event.phase` 为 `before_auth` 或 `after_auth` | `{ value: { headers: { name: value } } }`；`null` 表示不修改 | `request.transform` |
| `onResponse(body, ctx)` | 已解析的 JSON 响应正文 | 新 JSON 正文，或 `null` | `response.transform` |
| `onResponseHeaders(event, ctx)` | 响应头事件 | `{ value: { headers: { name: value } } }` | `response.transform` |
| `onStreamEvent(event, ctx)` | 一条流式事件 | `{ value: event }` 或 `null` | `stream.transform` |
| `policy(config, ctx)` | 根据配置返回策略字段补丁 | 仅返回 JSON 字段补丁，不返回动作数组 | `policy.configure` |
| `onFailure(event, ctx)` | 失败或恢复阶段的决策事件 | `{ actions: [...] }` 或 `null` | 例如 `retry.request`、`stream.continue`、`account.write` |
| `onComplete(event, ctx)` | 请求完成后的持久动作 | `{ actions: [...] }` 或 `null` | `account.write`、`state.write` |

函数签名和真实上下文因 hook 而异；不要假设所有 hook 都有完整账号、请求或响应字段。

## 正文阶段

请求阶段按账号链的顺序运行，变换结果传给同阶段后面的插件。当前可声明的阶段为：

`perAttempt`、`inlineRemote`、`imageLimit`、`preBridge`、`forceReasoning`、`postBridgeCross`、`postBridgePlaintext`、`postBridgeEncrypted`、`postBridgeReminder`、`wire`、`retryRecovery`。

响应正文使用 `response` 阶段。正文 hook 仅处理宿主已解析的 JSON；无法解析的非 JSON 正文不会作为对象交给 `onRequest` / `onResponse`。

## 失败与恢复阶段

- `policy` 用于配置请求或流策略；使用 `ctx.domain` 判断当前是 `request` 还是 `stream`，只返回允许的策略字段。
- `onFailure` 的 `event.phase` 会标明决策时机。`before_output` 发生在正文输出前；`stream` 表示流式输出阶段，不能假装还有一份完整 HTTP 错误响应；`account_failure` 用于账号健康结算。
- 账号/状态动作必须通过 `actions` 返回，且由宿主验证 capability、参数与目标范围。
- 多个插件冲突时，首个符合当前阶段契约的恢复动作生效；后续动作会被忽略并记录诊断。宿主预算、终止错误和协议规则仍优先。

完整冲突规则见[中间件 API](middleware-api.md)。

## 请求头信任边界

`onRequestHeaders` 的 `after_auth` 事件包含送往上游的当前头快照。该快照可能包含 Authorization、API key 或 Cookie 等秘密。脚本可以读取所获字段，即使没有声明对应的账号读 capability；capability 不是数据脱敏边界。只有导入和启用你已审阅的可信脚本。

另见[宿主 API](host-api.md)与[排错安全清单](troubleshooting.md)。
