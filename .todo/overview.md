# Orthic TODO Overview

> 待办事项总览，按优先级分类管理

## Priority Definitions

| Priority | Description | SLA |
|----------|-------------|-----|
| **P0** | 紧急/阻塞性问题 | 24h |
| **P1** | 高优先级，影响核心功能 | 1 week |
| **P2** | 中优先级，需要近期处理 | 2 weeks |
| **P3** | 低优先级，可延后处理 | 1 month |
| **P4** | 待定/长期规划 | Backlog |

---

## Summary

| Priority | Pending | Completed |
|----------|---------|-----------|
| P0 | 0 | 0 |
| P1 | 0 | 0 |
| P2 | 4 | 0 |
| P3 | 1 | 27 |
| P4 | 0 | 0 |
| **Total** | **5** | **27** |

---

## Pending Tasks

### P0 - Critical (0)
_None_

### P1 - High (0)
_None_

### P2 - Medium (4)

| ID | Title | Category | File |
|----|-------|----------|------|
| LOW-003 | Prompt Injection Detection Enhancement | Security | [LOW-003.md](./pending/LOW-003.md) |
| ARCH-H003 | Storage Layer God Object | Architecture | [ARCH-H003.md](./pending/ARCH-H003.md) |
| ARCH-H004 | Handler-to-Infrastructure Coupling | Architecture | [ARCH-H004.md](./pending/ARCH-H004.md) |
| ARCH-H005 | No Handler Mock Infrastructure | Architecture | [ARCH-H005.md](./pending/ARCH-H005.md) |

### P3 - Low (1)

| ID | Title | Category | File |
|----|-------|----------|------|
| FEAT-001 | Coze Loop 对比分析 - 功能增强 | Feature | [FEAT-001.md](./pending/FEAT-001.md) |

### P4 - Backlog (0)
_None_

---

## Recently Completed

See [completed/](./completed/) folder for details.

### Code Review 002 (2026-01-19)

| ID | Title | Priority |
|----|-------|----------|
| SEC-H001 | Header Injection in Webhooks | P1 |
| PERF-H001 | Unbounded Audit Channel | P1 |
| PERF-H002 | N+1 Query in Fallback | P1 |
| QUAL-H001 | Native Roots Loading | P1 |
| QUAL-H002 | Integer Overflow in Token Casting | P1 |
| QUAL-H003 | Response Builder Panics | P1 |
| QUAL-H004 | Unsafe Blocks Safety Comments | P1 |
| ARCH-H001 | PipelineContext Clone Overhead | P1 |
| ARCH-H002 | EnterpriseHooks God Class | P1 |

### Security Audit (2026-01-19)

| ID | Title | Priority |
|----|-------|----------|
| CRIT-001 | Negative Token Injection | P0 |
| CRIT-002 | SSRF in Webhooks | P0 |
| CRIT-003 | Credit Double-Spend | P0 |
| CRIT-004 | Refresh Token Double-Spend | P0 |
| HIGH-001 | Integer Overflow | P1 |
| HIGH-002 | JWT Claims Staleness | P1 |
| HIGH-003 | Unsalted API Key Hash | P1 |
| HIGH-004 | Negative Quota Injection | P1 |
| HIGH-005 | ReDoS in PII Regex | P1 |
| HIGH-006 | Non-atomic Cost Updates | P1 |
| MED-001 | Nonce Cache Fails Open | P2 |
| MED-002 | Database Error Leakage | P2 |
| MED-003 | User Enumeration | P2 |
| MED-004 | Cache Invalidation TOCTOU | P2 |
| MED-005 | Session Limit Bypass | P2 |
| LOW-001 | RNG Compliance | P3 |
| LOW-002 | PII False Positives | P3 |
| LOW-004 | IBAN Validator Edge Cases | P3 |

---

## Directory Structure

```
.todo/
├── overview.md          # This file - summary and navigation
├── pending/             # Active tasks
│   └── LOW-003.md
└── completed/           # Archived completed tasks
    └── security-audit-2026-01-19.md
```

---

_Last updated: 2026-01-22_
