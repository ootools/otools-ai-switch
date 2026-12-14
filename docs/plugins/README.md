# AI Switch 插件开发指南

要让用户输入地址后识别供应商、选择余额驱动或查询模型，先看 [Provider 指南](provider-api.md)。可以从纯声明的 [中转站](../../examples/providers/relay-demo/)、[百炼](../../examples/providers/aliyun-model-studio/) 或带回调的 [DeepSeek](../../examples/providers/deepseek/) 开始。需要在同一个包里同时提供请求兼容、余额和模型查询时，参考[星驰 API](../../examples/providers/xingchi/)。

要在网关处理请求、响应或失败恢复，使用下面的 `middleware.js` 指南与示例。两者共享 `plugin.json`，但脚本入口和权限不同。

> **信任边界：** 本地中间件是可执行代码，不是纯配置。宿主能力限制可提交的宿主动作，但不会让钩子输入自动脱敏。特别是 `onRequestHeaders` 的 `after_auth` 阶段会看到当前请求头快照，其中可能包含 Authorization 等认证值。只安装你审阅并信任的插件；不要把密钥写入日志、输出到远端或提交到版本库。

## 文档导航

1. [快速开始：安装并验证第一个插件](quickstart.md)
2. [包清单与描述符格式](package-format.md)
3. [生命周期、钩子和阶段](hooks-and-stages.md)
4. [Provider API v1：供应商声明与专属查询](provider-api.md)
5. [宿主 API 与能力表](host-api.md)
6. [中间件 API v1、组合顺序和诊断](middleware-api.md)
7. [排错与安全检查](troubleshooting.md)

## 中间件源码示例

克隆仓库或下载仓库源码 ZIP 后，进入下列目录，并通过应用的「本地文件夹安装」导入：

| 示例包 | 目录 | 学习点 |
|---|---|---|
| [请求头插件](../../examples/middleware/request-header/) | `examples/middleware/request-header` | `onRequestHeaders` 和请求头变更 |
| [响应内容转换](../../examples/middleware/response-transform/) | `examples/middleware/response-transform` | `onResponse` 和 JSON 变换 |
| [自定义错误重试](../../examples/middleware/retry-on-custom-error/) | `examples/middleware/retry-on-custom-error` | 错误规则、恢复动作与策略预算 |
| [账号故障处理](../../examples/middleware/account-health/) | `examples/middleware/account-health` | `account_failure` 与账号状态动作 |

每个包都包含清单、脚本和自己的安装/验证步骤。仓库内自动校验：`npm run test:middleware-docs`。

## 建议学习顺序

- 先复制一个最接近需求的示例，不要同时实现多个阶段。
- 清单只声明脚本实际使用的 hook 和 capability；不需要的能力不要申请。
- 在测试账号和受控上游上验证，先检查诊断记录，再扩大启用范围。
- 若多个插件能对同一失败提出恢复动作，先了解[首个恢复决定规则](middleware-api.md#确定的执行顺序)。
