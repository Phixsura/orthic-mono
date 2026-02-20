---
description: Full codebase review with tracking
---

1. 创建 review 目录:
    - 检查 .code-reviews/ 下今天的最大序号
    - 创建 .code-reviews/$(date +%Y-%m-%d)_NNN/

2. 全面扫描代码，检查:
    - 安全漏洞
    - 性能问题
    - 代码规范
    - 潜在 bug
    - 架构问题

3. 生成 ISSUES.md，按严重程度分类

4. 等待用户确认要修复哪些，然后根据问题生成修复方案， xxx-SOLUTION.md

5. 修复后更新 FIXES.md

6. 生成 SUMMARY.md 包含统计信息