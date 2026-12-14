# 排错与安全检查

遇到中间件未加载或没有触发时，按下面顺序检查。先在测试账号上复现，不要在日志或报告里贴 token、Cookie、完整请求正文或上游错误响应。

## Provider 已识别但没有请求

识别只产生当前账号的供应商建议，不会自动获得网络权限。确认账号已保存正确的 Provider，功能开关已打开；专属功能还需在功能面板逐项授权；最后手动点击查询或执行。冲突域名会要求手动选择，缺失或禁用的包不会静默换绑。

若查询失败，先查看任务中的目标域名、功能、状态和错误代码。认证失败、超时、取消和“结果待确认”都不会被写成余额 0，也不会自动重复执行 action。余额接口不存在时不要把账单、套餐或模型额度声明为余额；应删除该 feature 或单独声明 `usage` 并按实际情况使用 `metric: billing`。

Provider 的安全边界、安装升级行为和请求字段见 [Provider API v1](provider-api.md)。

## V1 中间件安装失败或插件不在列表

- 选择的目录应直接包含 `plugin.json`；中间件入口必须是同一目录下的 `middleware.js`。
- 检查 JSON 语法、必需顶层字段、`schema_version: 1`、唯一 `id`，以及描述符中的 `api_version: 1`。
- `contributes.middleware.file` 必须写 `middleware.js`。清单错误字段不会被当作自定义配置接受。
- 确认脚本不超过 256 KiB，并能在 JavaScript 引擎解析；脚本外层加载有时间限制。
- 详细字段见[包格式](package-format.md)。

## Hook 没有执行

1. 插件已安装、已启用，并已添加到当前账号对应的链。
2. `lane` 与使用入口一致；请求、响应、失败恢复是不同链，添加到列表不会自动启用。
3. `hooks` 包含正确函数名，且 `capabilities` 覆盖变换或动作所需能力。
4. `stage` 与当前执行阶段匹配；多个阶段通过 `stages` 声明。
5. 请求/响应流程没有被设为直通；正文 hook 收到的是 JSON，而非任意二进制正文。
6. 函数在不变更场景返回 `null`，且没有把诊断面板里的脚本日志误认为执行失败。

hook 名称和时机见[生命周期说明](hooks-and-stages.md)。

## 恢复动作无效

- `onFailure` 应先判断 `event.phase`。在 `before_output` 采取的动作不等于流中断后的续接；网络连接类失败也不一定有 HTTP 响应。
- 使用 `host.errors.match(rules, event)` 返回的结构化决定，避免手写不完整分类。
- `policy` 决定宿主重试预算，`onFailure` 提议本次动作；即使插件提出重试，宿主次数/时限预算、终止错误及协议约束仍然优先。
- 同一事件上首个有效恢复决定生效。若链上已存在其他恢复插件，请调整顺序或合并策略，不要预期把不同插件的冷却、阈值拼在一起。
- 账号失败结算需要正确的 `account_failure` 阶段和 `account.write` capability；普通响应转换无法更新账号状态。

## 查看诊断

在账号处理流程中打开「插件执行诊断」，按需手动刷新。面板显示当前运行时跨账号共享的最近 256 条记录；按已安装插件筛选不等于账号筛选。常见 outcome 包括 `selected`、`ignored`、`rejected`、`failed`、`transformed`、`unchanged`、`committed`、`duplicate` 与 `overrode`。

面板日志不是完整 HTTP trace，也不会替脚本作者清洗消息：避免把敏感值写进 `host.diagnostics.log`。默认隐藏原始日志有助于避免误展示，不代表脚本日志本身没有敏感内容。

## 安全自查

- [ ] 从来源获取脚本并逐行审阅；清单只声明必要 capability。
- [ ] 特别审阅 `onRequestHeaders`：`after_auth` 可收到含认证值的请求头快照。
- [ ] 搜索 `host.diagnostics.log`、URL 拼接和任何数据外传路径，不记录秘密。
- [ ] 不将认证头、请求正文、Cookie、用户数据或原始错误响应写入持久状态、日志、截图或提交。
- [ ] 用受控 mock 上游检查请求头、返回 JSON、重试次数和无响应连接错误。
- [ ] 与其他插件同时启用时检查首个恢复决定规则与错误优先级。

若需进一步隔离敏感输入，应先修正宿主的 hook context 数据暴露策略；仅修改插件 manifest 的 capability 列表不能替代脱敏。
