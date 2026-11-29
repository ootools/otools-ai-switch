# 账号故障处理示例

**用途：** 记录账号失败；依据插件设置执行短时冷却或标记账号异常。它不负责重发请求或续接已中断的输出。

- 清单：[`plugin.json`](plugin.json)
- 脚本：[`middleware.js`](middleware.js)（与内置账号故障处理共享实现）
- 安装与验证：按[快速开始](../../../docs/plugins/quickstart.md)导入本文件夹，将它放入「响应与异常 → 失败与中断」的健康处理链。先移除同一账号中重复配置的内置账号健康插件，再用测试账号制造可恢复的分类失败；检查诊断面板中的 account_failure 记录和插件配置效果。
- 自动校验：在仓库根目录运行 `npm run test:middleware-docs`。

[返回示例目录](../README.md) · [生命周期与恢复边界](../../../docs/plugins/hooks-and-stages.md)
