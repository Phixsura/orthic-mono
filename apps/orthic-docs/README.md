# Orthic Docs

Orthic 官方文档站点，基于 [Docusaurus](https://docusaurus.io/) 构建。

## 项目主旨

为企业级 LLM Gateway 提供清晰、专业的技术文档，帮助开发者快速上手并深入理解 Orthic 的核心功能：

- **快速入门** - 5 分钟内完成部署
- **API 参考** - 完整的接口文档
- **架构指南** - 深入理解系统设计
- **最佳实践** - 生产环境部署建议

## 主题色

采用深青色为主色调，传达专业、可信赖的技术形象。

| 用途 | 颜色 | HEX |
|------|------|-----|
| 主色 (Light) | 深青色 | `#0F766E` |
| 主色 (Dark) | 亮青色 | `#2DD4BF` |
| 背景 (Light) | 奶油白 | `#FAF9F7` |
| 背景 (Dark) | 暖灰黑 | `#1C1917` |
| 文字 (Light) | 暖黑 | `#1C1917` |
| 文字次要 | 暖灰 | `#78716C` |

### 色阶

```
深青色色阶 (Light Mode):
#0D3D3A → #134E4A → #115E59 → #0F766E → #0D9488 → #14B8A6 → #2DD4BF
darkest    darker     dark      PRIMARY    light      lighter    lightest
```

### 设计特点

- **磨砂玻璃效果** - 导航栏和侧边栏采用 `backdrop-filter: blur()` 实现
- **细腻噪点纹理** - 背景添加微妙的噪点增强质感
- **暖色调文字** - 使用 Stone 色系而非纯黑，减少视觉疲劳
- **响应式布局** - 支持亮色/暗色模式自动切换

## 开发

```bash
# 安装依赖
npm install

# 启动开发服务器
npm run start

# 构建生产版本
npm run build

# 预览构建结果
npm run serve
```

## 目录结构

```
orthic-docs/
├── docs/                 # 文档内容 (Markdown)
│   ├── getting-started/  # 快速入门
│   ├── concepts/         # 核心概念
│   ├── api-reference/    # API 参考
│   └── deployment/       # 部署指南
├── src/
│   ├── css/
│   │   └── custom.css    # 主题样式定义
│   └── theme/            # 组件覆盖
├── static/               # 静态资源
├── docusaurus.config.ts  # 站点配置
└── sidebars.ts           # 侧边栏配置
```

## 部署

文档站点部署到 `https://docs.orthic.io`。

```bash
# 构建
npm run build

# 部署 (根据实际部署方式调整)
npm run deploy
```
