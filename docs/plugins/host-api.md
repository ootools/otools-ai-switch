# 宿主 JavaScript API

`middleware.js` 在每个插件独立的 QuickJS 上下文中运行，脚本可使用全局 `host`（`apiVersion: 1`）。Web `fetch`、Node.js `require` 和 Tauri API 并非插件接口。宿主原生动作需要在描述符中声明对应 capability；声明 capability 不代表所有输入都会脱敏。

## Provider 回调的宿主边界

Provider V2 的 `providerStep(event, ctx)` 是单账号、同步、短时的纯计算入口。它只能返回请求模板、公开业务结果或稳定错误代码；宿主保管 API Key 并执行经过审核的 HTTPS 请求。Provider 脚本没有 `fetch`、Node.js、Tauri、shell 或其他账号访问能力。

请参阅 [Provider API v1](provider-api.md) 了解 `providerStep`、`response_fields`、`setting_choices`、账号授权和任务取消。

## 值变换 API

| API | 用途 | 必需 capability |
|---|---|---|
| `host.apiVersion` | 当前接口主版本号 `1` | 无 |
| `host.transform(body, headers)` | 正文 hook 返回带请求/响应头补丁的变换结果 | `request.transform` 或 `response.transform` |
| `host.request.replace(body)` | 在失败/恢复处理里提出替换请求正文动作 | `request.transform` |

示例：

```js
function onRequest(body) {
  body.metadata = body.metadata || {};
  body.metadata.source = "example";
  return host.transform(body, { "x-plugin-example": "enabled" });
}
```

只在需要同时改变头与正文时使用 `host.transform`。普通 JSON 变换可直接返回新正文；不需要改动时返回 `null`。

## 宿主命令

命令对象本身不会立即写入数据库；在允许动作的 hook 中用 `{ actions: [...] }` 返回，宿主再验证并执行。

| API | 说明 | 必需 capability |
|---|---|---|
| `host.retry.request(match)` | 请求按错误规则与预算重试 | `retry.request` |
| `host.retry.nextAccount(match)` | 提议换到池内下一个账号 | `retry.request` |
| `host.retry.stop(match)` | 提议停止恢复并返回失败 | `retry.request` |
| `host.streams.continueResponse(match)` | 提议流式续接 | `stream.continue` |
| `host.accounts.snapshot(ctx)` | 从传入 context 读取可见账号快照 | `account.read` 才提供账号数据 |
| `host.accounts.update(fields)` | 更新允许字段的账号状态/冷却 | `account.write` |
| `host.accounts.recordFailure(fields)` | 记录分类失败、阈值和冷却决策 | `account.write` |
| `host.accounts.recordSuccess()` | 记录成功结算 | `account.write` |
| `host.state.get(ctx, key)` | 读取本插件命名空间状态 | `state.read` |
| `host.state.set(key, value)` | 设置本插件状态 | `state.write` |
| `host.state.increment(key, amount = 1)` | 递增本插件数值状态 | `state.write` |
| `host.diagnostics.log(level, message)` | 提交插件作者编写的日志消息 | `diagnostics.log` |
| `host.errors.match(rules, event)` | 使用宿主的共享失败规则匹配器 | 无额外 capability；仍受 hook/动作验证约束 |
| `host.codec.compressBrotli(value)` | 输入原始请求体的 Base64 文本；成功返回包含压缩 wire bytes 与 `content-encoding` 头补丁的标记对象，失败返回 `null` | `codec.brotli` |
| `host.images.fetchAsDataUrl(url)` | 抓取受限的公网 HTTP(S) 图片并返回 Data URL；失败时返回 `null` | `network.image` |

接口返回的命令只适用于宿主允许该动作的生命周期阶段。恢复动作只能在失败 hook 中提交；不要从 `onRequest` 或 `onResponse` 返回持久动作。宿主会拒绝未声明能力、未知参数、越界状态和不合法动作。错误及完整规则见[排错页](troubleshooting.md)。

## 重要敏感数据提醒

宿主动作的 capability 检查不会过滤传入 hook 的数据。当前 `onRequestHeaders` 的 `after_auth` 事件含已有请求头快照，其中可能含认证 token、API key 或 Cookie。声明 `network.image` 的脚本还能让宿主请求公网图片 URL；若把读到的秘密拼进 URL，远端站点可能收到它。不要记录、复制、拼接到 URL、上传或提交这些值；只安装并启用你信任且审阅过的插件代码。

宿主执行诊断面板展示结构化运行元数据，默认不自动保存原始正文、认证头或原始错误响应。`host.diagnostics.log` 的内容由脚本作者提供，因此脚本仍必须避免把敏感值写进日志。

另见[API v1 组合规则](middleware-api.md)。
