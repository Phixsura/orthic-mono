# Orthic 用户体验与粘性增强设计（第二轮）

**日期:** 2026-03-08
**策略:** 扫雷 + 构建（先清死 UI，再建 Session/Trace）
**前提:** 第一轮已完成基础质量修复（假数据、部署缺陷、测试缺失）

## 背景

第一轮解决了生产质量问题。第二轮从用户视角出发：
- 用户旅程审计发现 **11 个 Critical + 15 个 High** 问题
- 竞品分析（LiteLLM、Portkey、Helicone、Bedrock/AOAI）确认 Session/Trace 可视化是最高粘性特性

## 竞品粘性特性 Top 5

1. 分层成本归因（按 team/key/route 实时追踪）
2. 多步 Session/Trace 可视化（Agent 场景必需）
3. Prompt 版本管理 + 运行时部署
4. 请求级可搜索调试
5. 语义缓存 + 可见的缓存分析

---

## Phase 1: 扫雷 — 清除死 UI 和假功能

原则：每个可点击元素必须有真实功能，否则移除。

### P0 — 死 UI 清除

| # | 问题 | 位置 | 方案 |
|---|---|---|---|
| 1 | 全局搜索栏无功能 | Header.tsx | 移除搜索栏 |
| 2 | Export Report 按钮无 onClick | Header.tsx | 移除按钮 |
| 3 | 通知铃铛永久假红点 | Header.tsx | 移除铃铛 |
| 4 | Sidebar "System Operational" 假文字 | Sidebar.tsx | 接入 /health API 显示真实状态 |
| 5 | OverviewTab 中文硬编码标签 | OverviewTab.tsx | 替换为 i18n key（约 15 处） |
| 6 | Gateway 页 API 错误静默吞掉 | GatewayPage.tsx | 移除 try/catch，显示错误 banner |
| 7 | Alert 删除无确认弹窗 | Alerts.tsx | 添加 ConfirmDialog |

### P1 — 功能修复

| # | 问题 | 位置 | 方案 |
|---|---|---|---|
| 8 | Playground 需手动粘贴 API Key | RealRequest.tsx | 改善提示文案 + 帮助说明 |
| 9 | Logs 搜索标签误导 | Logs.tsx | placeholder 改为 "Search by Log ID..." |
| 10 | AuditLog 搜索标签误导 | AuditLog.tsx | placeholder 改为 "Filter by resource type..." |
| 11 | 暗色模式几乎不生效 | Settings.tsx | 移除暗色模式选项 |
| 12 | Provider 列表 emoji vs SVG | ProvidersContent.tsx | 统一为 SVG 图标 |

---

## Phase 2: Session/Trace 可视化增强

### 目标

让 Sessions 页面达到 Helicone Sessions 级别的可视化能力。

### 后端改动（2 处）

| # | 改动 | 文件 | 原因 |
|---|---|---|---|
| 1 | ChatLogResponse 添加 previous_response_id | orthic-console/src/dto/chat_log.rs | 前端需要画调用链 tree |
| 2 | ChatLogResponse 添加 tool loop 字段 | orthic-console/src/service/chat_log.rs | 从 metadata 提取 tool_iterations, tool_calls_count |

### 前端改动

| # | 改动 | 说明 |
|---|---|---|
| 3 | Sessions 页面增强 | 添加筛选（model, status, 日期范围），统一两套 session 系统 |
| 4 | Session 详情页 | 从 Modal 升级为全页面 /sessions/:id。聚合指标 + Timeline |
| 5 | 调用链 Tree 视图 | 利用 previous_response_id 画 turn 链式关系 |
| 6 | Tool Call 标记 | Timeline 中标记 tool call 请求 |
| 7 | Session 对比 | 复用 TraceComparison 组件 |

### 不做什么（YAGNI）

- 不做分布式 trace tree 渲染（parent_span_id 链路）
- 不做 managed session 消息内容渲染（content blocks）
- 不做实时 session 监控（WebSocket）
- 不新建独立 Trace 页面

### 用户体验流

```
Sessions 列表（带筛选）
  → 点击 Session
    → Session 详情页 /sessions/:id
      ├── 顶部：聚合指标（requests, tokens, cost, latency, duration）
      ├── 中部：Timeline（每请求一行，链式连接，tool call 标记）
      │     └── 点击展开 → PipelineWaterfall + RequestWaterfall + prompt/response
      └── 底部：关联 Logs 链接
```

---

## 优先级总览

```
Phase 1 — 扫雷（1-2 天）:
├── P0: 移除全局搜索栏、Export 按钮、通知铃铛
├── P0: Sidebar 接入真实 health
├── P0: OverviewTab i18n + Gateway 错误处理 + Alert 确认弹窗
└── P1: Playground 提示、搜索标签、暗色模式移除、Provider 图标

Phase 2 — Session/Trace（3-5 天）:
├── 后端: ChatLogResponse 添加 2 个字段
├── 前端: Sessions 列表筛选增强
├── 前端: Session 详情页（全页面 + 聚合指标）
├── 前端: Timeline 视图 + 调用链 Tree
└── 前端: Tool Call 标记 + Session 对比
```

## 成功标准

- Dashboard 中零死 UI（每个可见按钮/输入框都有真实功能）
- Session 详情页能展示多步 Agent 调用的完整 timeline
- 每个请求可展开看 PipelineWaterfall + 详细耗时
- Sessions 列表支持按 model/status/日期筛选
