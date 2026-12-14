# 包清单与描述符格式

OTools AI Switch 插件清单为 UTF-8 JSON。顶层清单对未知字段采取严格解析；中间件描述符应只使用宿主定义的字段。中间件入口脚本名固定为 `middleware.js`。

## Provider V2 包

`schema_version: 2` 可在 `contributes.providers[]` 中注册一个或多个 API Provider；V1 中间件和 `provider_presets` 继续兼容。完整字段、账号开关、请求模板和 `providerStep` 见 [Provider API v1](provider-api.md)。

Provider 包只支持本地文件夹安装。使用专属查询或操作的包必须在清单中声明 `provider_script.file: "provider.js"` 和 `api_version: 1`；脚本不能使用 Node/npm、任意网络请求或宿主私有接口。

## 最小中间件包

```json
{
  "schema_version": 1,
  "id": "response-transform-example",
  "version": "1.0.0",
  "name": "响应转换示例",
  "description": "移除 JSON 响应的 debug 字段",
  "author": "Example Author",
  "license": "MIT",
  "contributes": {
    "middleware": {
      "file": "middleware.js",
      "descriptor": {
        "id": "response-transform-example",
        "name": "响应转换示例",
        "description": "只处理 JSON 响应",
        "lane": "response",
        "kind": "transform",
        "stage": "response",
        "api_version": 1,
        "defaults": {},
        "config_fields": [],
        "hooks": ["onResponse"],
        "capabilities": ["response.transform"]
      }
    }
  }
}
```

## 字段说明

### 顶层字段

| 字段 | 说明 |
|---|---|
| `schema_version` | V1 中间件或预设用 `1`；注册供应商用 `2`。 |
| `id` | 包的稳定唯一标识；应使用小写字母、数字和连字符。 |
| `version` | 包版本字符串。升级脚本行为时请同步更新。 |
| `name` / `description` | 插件列表和账号链中的展示名称与说明。 |
| `author` / `license` | 作者和许可证信息。 |
| `contributes.middleware.file` | 固定使用 `middleware.js`。 |
| `contributes.middleware.descriptor` | 描述插件身份、执行阶段、配置、hooks 与 capabilities。 |

### 描述符字段

- `id`、`name`、`description` 应与包意图一致；目录安装时宿主以包标识绑定插件。
- `lane` 为 `request`、`response`、`recovery` 或 `both`；用户仍需把插件加到对应账号链中。
- `kind` 为 `transform` 或 `schedule`。
- `stage` 是默认执行阶段；可用值：`policy`、`perAttempt`、`inlineRemote`、`imageLimit`、`preBridge`、`forceReasoning`、`postBridgeCross`、`postBridgePlaintext`、`postBridgeEncrypted`、`postBridgeReminder`、`wire`、`retryRecovery`、`response`。`stages` 可额外声明多个正文变换阶段。
- `api_version` 当前为 `1`。
- `defaults` 是 JSON 对象；`config_fields` 声明可见配置编辑字段。常用 `kind` 有 `bool`、`number`、`select`、`textarea`、`userAgent`、`headers`；`number` 可带 `min` / `max`，字段可带 `default` 和 `help`。
- `hooks` 和 `capabilities` 应按[hook 与能力表](hooks-and-stages.md)最小化声明。
- `policy_domain` 可为 `retry`、`stream`、`health` 或空值；`rule_editor` 支持相同的编辑器类别。只有实际提供规则配置时才声明。

## 宿主边界

- 单个 `middleware.js` 最大 256 KiB；脚本在 QuickJS 中加载。hook 有时间预算，超时或异常按失败开放处理。
- 插件的宿主动作由 capability 检查；不能在动作参数里指定其他账号或插件作为目标。
- capability 不是输入数据脱敏承诺。`onRequestHeaders` 的 `after_auth` 阶段会把现有请求头作为 hook 输入，可能含认证值；只安装审阅过的可信代码。
- 诊断面板最多保留运行时最近 256 条结构化记录；插件作者主动写入的日志内容由脚本负责，切勿记录令牌、Cookie、请求正文或错误响应正文。

更多实际清单见[四个示例包](../../examples/middleware/README.md)。
