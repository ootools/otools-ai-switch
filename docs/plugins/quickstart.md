# 快速开始

## 1. 准备最小插件包

插件是一个包含 `plugin.json` 和 `middleware.js` 的目录。最小清单形状见[包格式](package-format.md)。脚本使用全局 `host` SDK，不需要 npm 安装或打包。

```text
my-middleware/
├── plugin.json
└── middleware.js
```

使用应用已知的内置插件逻辑或本指南的[可安装示例](README.md#可下载源码示例)作为起点。仅导入你审阅并信任的脚本。请求头 hook 的 `after_auth` 输入可能包含认证头值，参见[信任边界](README.md#ai-switch-中间件插件开发指南)。

## 2. 导入本地文件夹

1. 在插件设置中选择「本地文件夹安装」。
2. 选择包含 `plugin.json` 的插件目录；不要选择外层仓库根目录。
3. 等待清单与 JavaScript 校验成功，在已安装插件列表确认插件名称。
4. 打开目标账号的处理流程，将插件放到与其职责匹配的链：请求处理、响应处理或失败与中断。
5. 启用后保存配置；多个恢复插件的顺序会影响冲突时的决定。

本地文件夹安装会读取 `plugin.json` 以及清单声明的 `middleware.js`，不需要 GitHub 发布或 `.oplg` 构建。测试结束后可以在插件设置中停用或卸载。

「从 URL 安装」目前仅支持不含中间件脚本的 JSON 清单；含脚本的插件请下载后使用文件夹安装。SHA-256 为可选项：留空会跳过校验，格式无效或内容不匹配只显示安装警告，不阻止安装。清单格式、大小及脚本合法性检查仍会执行。未通过哈希确认的下载不能保证与发布者提供的内容一致，请只安装可信来源的插件。

## 3. 编写一个无副作用 hook

```js
"use strict";

function onResponse(body, ctx) {
  if (!body || typeof body !== "object" || Array.isArray(body)) return null;
  if (!Object.prototype.hasOwnProperty.call(body, "debug")) return null;
  delete body.debug;
  return body;
}
```

将对应描述符声明为 `lane: "response"`、`stage: "response"`、`hooks: ["onResponse"]` 和 `capabilities: ["response.transform"]`。返回 `null` 表示保持原响应不变；返回对象表示新 JSON 响应。实际插件见[响应转换示例](../../examples/middleware/response-transform/)。

## 4. 本地验证

在仓库根目录安装 Node.js 依赖后执行：

```sh
npm run test:middleware-docs
```

该命令检查示例清单、声明的 hook/capability、JavaScript 语法、SDK hook fixture 和本地文档链接。它不是宿主端到端测试；仍要在测试账号和自有 mock 上游验证安装、阶段触发和失败处理。

## 5. 发布前检查

- 每个被加载的 hook 都在描述符的 `hooks` 中。
- 每个变换/宿主动作都有对应 capability。
- 不在脚本、状态、诊断消息或提交中放入令牌、Cookie、用户正文等敏感内容。
- 只在当前事件阶段执行恢复动作；不要以 `onResponse` 代替 `onFailure`。
- 对多个 recovery 插件做顺序和冲突测试，并确认终止错误不会被重试。
