# Orthic 开发规范

> [English](../CONTRIBUTING.md)

## 核心哲学

**数据结构优先。** 烂程序员操心代码，好程序员操心数据结构及其关系。

**消除特殊情况。** 如果你用 if/else 处理边界情况，说明数据结构设计错了。重新设计，直到特殊情况变成正常情况。

**最多 3 层缩进。** 超过 3 层，你就完蛋了。重写你的程序。

**解决真问题。** 不是臆想的威胁，不是理论上的优雅。如果没有用户会遇到这个问题，别写代码。

## 写代码之前先问自己

1. 这是真问题，还是我在给自己找活干？
2. 有没有更简单的方法？
3. 这会破坏什么？

## 代码规范

**语言：** 所有代码、注释、提交信息、文档必须使用英文。

**函数：** 只做一件事。做好它。保持短小。

**命名：** 精简、斯巴达式。用 `buf`，不用 `buffer_for_incoming_request_data`。

**注释：** 解释为什么，永远不要解释是什么。如果需要解释是什么，说明代码不够清晰。

## 提交规范

```
<type>(<scope>): <subject>

<body>

<footer>
```

**类型：** `feat`, `fix`, `refactor`, `perf`, `test`, `docs`, `chore`

**作用域：** `airlock`, `nexus`, `helix`, `common`, `config`, `telemetry`

**规则：**

- 标题：祈使语气，不加句号，50 字符以内
- 正文：72 字符换行，解释做了什么、为什么（不是怎么做）
- 每个提交只包含一个逻辑变更

**示例：**

```
feat(airlock): add streaming SSE support

perf(airlock): use SIMD for sensitive word matching

fix(nexus): handle workflow timeout correctly

refactor(common): eliminate special case for empty context
```

## PR 检查清单

- [ ] 解决的是真实的、有文档记录的问题
- [ ] 没有无理由增加圈复杂度
- [ ] 没有特殊情况处理（需要的话重新设计）
- [ ] 所有测试通过
- [ ] 基准测试无性能回退（针对热路径）
- [ ] 提交历史干净、逻辑清晰

## 代码审查要问的问题

1. 这解决什么问题？（一句话）
2. 数据流是什么？谁拥有什么？
3. 能不能用一半的代码实现？
4. 合并后会破坏什么？

## 禁止事项

- `// TODO: fix later` 但没有关联 issue
- 注释掉的代码
- 没有 const 的魔法数字
- 非测试代码中没有注释说明的 unwrap
- 没有迁移方案的破坏性变更
