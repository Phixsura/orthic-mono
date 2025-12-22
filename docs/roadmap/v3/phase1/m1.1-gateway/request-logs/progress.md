# Request Logs 实现进度

> Phase 1 / Milestone 1.1 / 请求日志查询与保留

## 状态：🔸 设计完成，待实现

## 任务清单

| # | 任务 | 状态 | 预估 | 实际 |
|---|------|------|------|------|
| 1 | 创建 `request_logs` 表迁移 | ⏳ | 1h | - |
| 2 | 实现 `RequestLogStore` | ⏳ | 2h | - |
| 3 | 实现 `RequestLogWriter` | ⏳ | 1h | - |
| 4 | 实现查询 API handlers | ⏳ | 2h | - |
| 5 | 实现聚合统计 API | ⏳ | 2h | - |
| 6 | 实现保留策略清理 | ⏳ | 1h | - |
| 7 | 集成和测试 | ⏳ | 2h | - |

**总计：约 11 小时**

## 进度日志

### 2024-12-22

- ✅ 完成设计文档 (`design.md`)
- ✅ 确定方案：新建 `request_logs` 表
- ⏳ 待开始实现

---

## 验收标准

- [ ] `GET /api/v1/logs` 支持多条件查询
- [ ] `GET /api/v1/logs/{request_id}` 单条查询
- [ ] `GET /api/v1/logs/stats` 聚合统计
- [ ] 7 天自动清理过期日志
- [ ] 查询响应时间 < 100ms (1000 条)
- [ ] 单元测试覆盖
- [ ] 集成测试通过

---

## 相关文件

**新增：**
- `migrations/XXXXXX_create_request_logs.sql`
- `crates/orthic-storage/src/request_log.rs`
- `crates/airlock-gateway/src/api/handlers/logs.rs`
- `crates/airlock-gateway/src/retention/mod.rs`

**修改：**
- `crates/airlock-gateway/src/audit/writer.rs` - 添加 RequestLogWriter
- `crates/airlock-gateway/src/api/handlers.rs` - 注册路由
- `crates/orthic-config/src/lib.rs` - 添加保留策略配置

---

*最后更新: 2024-12-22*
