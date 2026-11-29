# 中间件示例包

这些是可独立导入的本地文件夹示例，不依赖额外 SDK 包：

| 示例 | 说明 | 包目录 |
|---|---|---|
| 请求头 | 对代理请求增加无敏感信息的标记头 | [request-header](request-header/) |
| 响应转换 | 从 JSON 响应移除一个示例调试字段 | [response-transform](response-transform/) |
| 自定义重试 | 按错误码匹配并提出受预算约束的重试建议 | [retry-on-custom-error](retry-on-custom-error/) |
| 账号健康 | 记录失败并按配置冷却或标记异常 | [account-health](account-health/) |

每个文件夹都包含 `plugin.json`、`middleware.js` 和安装/验证说明。可克隆仓库，或下载仓库源码 ZIP 后单独选择目标示例文件夹，通过 OTools AI Switch 的「本地文件夹安装」导入；无需提交或发布构建 ZIP。

- [开发快速开始](../../docs/plugins/quickstart.md)
- [完整示例和宿主 API 索引](../../docs/plugins/README.md)
- 自动检查：在仓库根目录执行 `npm run test:middleware-docs`。
