# FEAT-001: Coze Loop 对比分析 - 功能增强

> **Priority:** P3
> **Category:** Feature
> **Created:** 2026-01-22
> **Source:** Coze Loop (扣子罗盘) 竞品分析

---

## 背景

通过对比 Coze Loop (扣子罗盘) 的功能，识别出 Orthic 可以改进的方向。
Coze Loop 于 2025 年 7 月开源，定位为 LLM 应用开发全流程平台。

---

## 待实现功能

### 1. Prompt Playground (P3)

**描述:** 可视化 Prompt 调试界面

**功能点:**
- 多模型对比测试
- 实时响应预览
- 变量占位符支持
- 历史版本 Diff

**实现位置:** `apps/orthic-dashboard/src/pages/Playground.tsx`

**工作量:** ~2 周

---

### 2. Trace Viewer UI (P3)

**描述:** 内置链路可视化，减少对 Jaeger 的依赖

**功能点:**
- 请求链路瀑布图
- Span 详情查看
- 错误高亮
- 时间线分析

**实现位置:** `apps/orthic-dashboard/src/pages/Traces.tsx`

**依赖:** 需要从 ChatLog 或 OTLP 数据构建

**工作量:** ~2 周

---

### 3. Evaluation/Testing Module (P4)

**描述:** 准确性、简洁性、合规性自动化评测

**功能点:**
- 评测数据集管理
- 批量测试任务
- 准确性评分 (与参考答案比较)
- 简洁性评分 (长度/冗余检测)
- 合规性检查 (安全/敏感词)
- 评测报告导出

**实现位置:**
- `crates/orthic-eval/` (新 crate)
- `apps/orthic-dashboard/src/pages/Evaluation.tsx`

**工作量:** ~4 周

---

### 4. Intelligent Optimization Suggestions (P4)

**描述:** 基于历史数据的智能优化建议

**功能点:**
- Prompt 优化建议 (基于成功率/成本)
- 模型推荐 (性价比分析)
- 缓存策略建议 (命中率分析)
- 异常检测告警

**实现位置:**
- `crates/orthic-analytics/` (新 crate)
- `apps/orthic-dashboard/src/components/Insights.tsx`

**依赖:** 需要足够的历史数据积累

**工作量:** ~4 周

---

## 竞品对比

| 功能 | Coze Loop | Orthic (现状) | Orthic (计划) |
|------|-----------|---------------|---------------|
| Prompt 调试 | ✅ | ❌ | P3 |
| 链路可视化 | ✅ | 依赖 Jaeger | P3 |
| 自动评测 | ✅ | ❌ | P4 |
| 智能建议 | ✅ | ❌ | P4 |
| 多 Provider | ❌ | ✅ | - |
| Budget 控制 | ❌ | ✅ | - |
| API 网关 | ❌ | ✅ | - |

---

## 我们的差异化优势

1. **无侵入集成** - 标准 OpenAI API 兼容，不需要 SDK
2. **多 Provider** - 不绑定单一供应商
3. **企业级特性** - Budget/Quota/Billing/加密
4. **高性能** - Rust 实现，低延迟
5. **自托管** - 完全私有化部署

---

## References

- Coze Loop GitHub: https://github.com/coze-dev/coze-loop
- Coze Loop 文档: https://www.coze.cn/docs/loop
- OpenTelemetry GenAI: https://opentelemetry.io/docs/specs/semconv/gen-ai/

---

_Status: Open_
