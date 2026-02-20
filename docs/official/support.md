# 支持与资源

获取帮助、报告问题、参与社区。

---

## 服务状态

### 状态页面

访问 [status.orthic.io](https://status.orthic.io)（示例）查看：

- 各服务实时状态
- 历史可用性记录
- 计划维护通知
- 故障事件时间线

### 订阅状态更新

- **邮件通知**：在状态页面订阅邮件
- **Slack 集成**：`/orthic-status` 命令
- **Webhook**：配置状态变更通知

### 状态指标

| 状态 | 含义 |
|------|------|
| 🟢 Operational | 所有系统正常 |
| 🟡 Degraded | 部分功能受影响 |
| 🔴 Outage | 服务中断 |
| 🔵 Maintenance | 计划维护中 |

---

## 获取帮助

### 1. 查阅文档

大多数问题可以在文档中找到答案：

| 问题类型 | 参考文档 |
|----------|----------|
| 快速上手 | [快速开始](./getting-started/quickstart.md) |
| 部署问题 | [Docker 部署](./deployment/docker.md)、[K8s 部署](./deployment/kubernetes.md) |
| 配置问题 | [配置参考](./deployment/configuration.md) |
| API 使用 | [Gateway API](./api-reference/gateway-api.md) |
| 错误排查 | [故障排查](./guides/troubleshooting.md)、[错误码](./api-reference/error-codes.md) |
| 常见问题 | [FAQ](./faq.md) |

### 2. 社区支持

#### GitHub Discussions

适合：功能讨论、使用经验分享、非紧急问题

- 💬 [讨论区](https://github.com/your-org/orthic/discussions)
- 📣 [公告](https://github.com/your-org/orthic/discussions/categories/announcements)
- 💡 [功能建议](https://github.com/your-org/orthic/discussions/categories/ideas)
- ❓ [问答](https://github.com/your-org/orthic/discussions/categories/q-a)

#### Slack 社区

适合：实时交流、快速问答

- 加入 [Orthic Community Slack](https://orthic-community.slack.com)（示例）
- 频道：
  - `#general` - 通用讨论
  - `#help` - 技术支持
  - `#announcements` - 官方公告
  - `#dev` - 开发者讨论

### 3. 企业支持

适合：生产环境问题、SLA 保障、定制需求

| 支持等级 | 响应时间 | 渠道 |
|----------|----------|------|
| 紧急 (P1) | < 1 小时 | 电话、Slack |
| 高优先 (P2) | < 4 小时 | 邮件、Slack |
| 标准 (P3) | < 1 工作日 | 邮件、工单 |
| 低优先 (P4) | < 3 工作日 | 邮件、工单 |

**联系方式**：
- 企业支持邮箱：enterprise-support@orthic.io
- 工单系统：[support.orthic.io](https://support.orthic.io)（示例）

---

## 报告问题

### Bug 报告

在 [GitHub Issues](https://github.com/your-org/orthic/issues) 提交 Bug：

**必需信息**：
- Orthic 版本
- 部署方式（Docker/K8s）
- 复现步骤
- 预期行为 vs 实际行为
- 相关日志（脱敏后）

**模板**：
```markdown
## 环境
- Orthic 版本：v1.0.0
- 部署方式：Kubernetes
- 操作系统：Ubuntu 22.04

## 问题描述
[简要描述问题]

## 复现步骤
1.
2.
3.

## 预期行为
[描述期望的结果]

## 实际行为
[描述实际发生的情况]

## 日志
```
[相关日志，注意脱敏]
```

## 附加信息
[任何其他有助于定位问题的信息]
```

### 安全漏洞

**不要在公开 Issue 中报告安全漏洞。**

请发送邮件至：security@orthic.io

包含：
- 漏洞描述
- 复现步骤
- 影响范围评估
- 你的联系方式

我们会在 48 小时内回复，并在修复后公开致谢（如你同意）。

---

## 功能请求

在 [GitHub Discussions - Ideas](https://github.com/your-org/orthic/discussions/categories/ideas) 提交功能建议：

**好的功能请求**：
- 清晰描述使用场景
- 解释为什么现有方案不满足需求
- 提供可能的实现思路（可选）

**示例**：
```markdown
## 功能：支持 Google Gemini Provider

### 使用场景
我们团队希望使用 Google Gemini 模型，但目前 Orthic 不支持。

### 当前限制
现在只能通过 OpenAI 和 Anthropic，无法使用 Gemini 的特定功能。

### 建议的解决方案
添加 Gemini Provider 支持，类似现有的 OpenAI 适配器。

### 替代方案考虑
使用 LiteLLM 作为中间层，但增加了架构复杂度。
```

---

## 贡献指南

### 贡献类型

| 类型 | 说明 |
|------|------|
| 🐛 Bug 修复 | 修复已知问题 |
| ✨ 新功能 | 添加新功能 |
| 📝 文档 | 改进文档 |
| 🧪 测试 | 增加测试覆盖 |
| 🔧 维护 | 依赖更新、代码清理 |

### 提交 PR

1. Fork 仓库
2. 创建分支：`git checkout -b feat/my-feature`
3. 提交更改：`git commit -m "feat: add my feature"`
4. 推送分支：`git push origin feat/my-feature`
5. 创建 Pull Request

**PR 规范**：
- 遵循 [Commit 规范](./CLAUDE.md#commit-convention)
- 添加必要的测试
- 更新相关文档
- 通过 CI 检查

---

## 资源链接

### 官方资源

| 资源 | 链接 |
|------|------|
| 文档 | [docs.orthic.io](https://docs.orthic.io) |
| GitHub | [github.com/your-org/orthic](https://github.com/your-org/orthic) |
| Docker Hub | [hub.docker.com/r/orthic/gateway](https://hub.docker.com/r/orthic/gateway) |
| Helm Charts | [artifacthub.io/packages/helm/orthic](https://artifacthub.io/packages/helm/orthic) |

### 社区资源

| 资源 | 链接 |
|------|------|
| Slack | [orthic-community.slack.com](https://orthic-community.slack.com) |
| Twitter/X | [@OrthicGateway](https://twitter.com/OrthicGateway) |
| 博客 | [blog.orthic.io](https://blog.orthic.io) |

### 学习资源

| 资源 | 描述 |
|------|------|
| [快速开始教程](./getting-started/quickstart.md) | 5 分钟上手 |
| [架构总览](./concepts/architecture.md) | 理解系统设计 |
| [最佳实践](./guides/security-best-practices.md) | 生产环境建议 |

---

## 更新订阅

### 产品更新

- **GitHub Releases**：Watch 仓库获取 Release 通知
- **Changelog**：[更新日志](./changelog.md)
- **邮件列表**：订阅产品更新邮件

### 安全公告

- **GitHub Security Advisories**
- **安全邮件列表**：security-announce@orthic.io

---

## 反馈

我们重视您的反馈！

- 📝 **文档反馈**：每页底部的 "Was this helpful?"
- 💡 **产品反馈**：[GitHub Discussions](https://github.com/your-org/orthic/discussions)
- 📧 **直接联系**：feedback@orthic.io

---

## 下一步

- [快速开始](./getting-started/quickstart.md) - 开始使用
- [FAQ](./faq.md) - 常见问题
- [故障排查](./guides/troubleshooting.md) - 问题诊断
