# Orthic 开发路线图

本目录包含 Orthic 项目的开发路线图文档。

## 当前版本

**[v3 开发计划](./v3/README.md)** - 基于产品规格文档的实现进度跟踪

### v3 文档结构

```
v3/
├── README.md           # 总览与快速状态
├── progress.md         # 详细进度（按模块）
├── next-steps.md       # 下一步计划
├── changelog.md        # 变更日志
└── phase1/             # Phase 1 详细文档
    ├── m1.1-gateway/
    ├── m1.2-pii-detection/
    ├── m1.3-settings/
    └── m1.4-user/
```

### 快速链接

| 文档 | 描述 |
|------|------|
| [v3 总览](./v3/README.md) | 当前开发状态概览 |
| [详细进度](./v3/progress.md) | 各模块实现进度 |
| [下一步计划](./v3/next-steps.md) | 优先级排序的待办事项 |
| [产品规格](./v3.md) | 完整产品需求文档 |

## Phase 概览

| Phase | 名称 | 目标 | 状态 |
|-------|------|------|------|
| Phase 1 | Foundation | 基础网关、输入防护、成本控制 | 🔸 进行中 |
| Phase 2 | Risk Shield | 输出防护、策略引擎、成本熔断 | ⏳ 待开始 |
| Phase 3 | Enterprise | Prompt 安全、合规审计、多租户 | ⏳ 待开始 |
| Phase 4 | Intelligence | 智能路由、会话管理、质量闭环 | ⏳ 待开始 |

## 相关文档

- [CLAUDE.md](../../CLAUDE.md) - 开发指南与代码规范
- [CONTRIBUTING.md](../../CONTRIBUTING.md) - 贡献指南
