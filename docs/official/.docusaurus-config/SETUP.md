# Docusaurus 文档框架设置指南

本目录包含将 Orthic 文档迁移到 Docusaurus 所需的配置文件。

## 快速开始

### 1. 初始化 Docusaurus 项目

```bash
# 在 docs/official 目录下
cd docs/official

# 创建 Docusaurus 项目（使用当前目录）
npx create-docusaurus@latest . classic --typescript

# 或者创建新目录
npx create-docusaurus@latest orthic-docs classic --typescript
```

### 2. 复制配置文件

```bash
# 复制配置
cp .docusaurus-config/docusaurus.config.js ./docusaurus.config.js
cp .docusaurus-config/sidebars.js ./sidebars.js
cp .docusaurus-config/src/css/custom.css ./src/css/custom.css

# 合并 package.json 依赖
```

### 3. 移动文档

```bash
# 将现有 Markdown 文件移动到 docs/ 目录
mv *.md docs/
mv getting-started/ docs/
mv concepts/ docs/
mv features/ docs/
mv guides/ docs/
mv deployment/ docs/
mv api-reference/ docs/
```

### 4. 安装依赖并启动

```bash
npm install
npm start
```

## 配置 Algolia DocSearch

### 申请 DocSearch

1. 访问 [DocSearch 申请页面](https://docsearch.algolia.com/apply/)
2. 填写网站信息
3. 等待审核（通常 1-2 周）

### 自托管 Algolia

如果使用自托管 Algolia：

1. 创建 Algolia 账户
2. 创建应用和索引
3. 获取 API Keys

```js
// docusaurus.config.js
algolia: {
  appId: 'YOUR_APP_ID',
  apiKey: 'YOUR_SEARCH_ONLY_API_KEY',  // 只使用搜索 API Key
  indexName: 'orthic',
},
```

### 配置爬虫

创建 `algolia-config.json`：

```json
{
  "index_name": "orthic",
  "start_urls": ["https://docs.orthic.io/"],
  "selectors": {
    "lvl0": ".menu__link--active",
    "lvl1": "article h1",
    "lvl2": "article h2",
    "lvl3": "article h3",
    "lvl4": "article h4",
    "text": "article p, article li"
  }
}
```

## 添加 API Playground

### 方案 1：使用 Redocly

```bash
npm install @redocly/cli
```

创建 OpenAPI 规范文件，使用 Redocly 生成交互式文档。

### 方案 2：使用 Stoplight Elements

```bash
npm install @stoplight/elements
```

在 React 组件中集成：

```tsx
import { API } from '@stoplight/elements';
import '@stoplight/elements/styles.min.css';

export default function ApiPlayground() {
  return (
    <API
      apiDescriptionUrl="https://raw.githubusercontent.com/your-org/orthic/main/openapi.yaml"
      router="hash"
    />
  );
}
```

### 方案 3：自定义 Playground 组件

参考 `src/components/ApiPlayground.tsx`（需创建）。

## 目录结构

```
docs/official/
├── docs/                    # Markdown 文档
│   ├── getting-started/
│   ├── concepts/
│   ├── features/
│   ├── guides/
│   ├── deployment/
│   └── api-reference/
├── src/
│   ├── components/          # React 组件
│   ├── css/
│   │   └── custom.css       # 自定义样式
│   └── pages/               # 独立页面
├── static/
│   └── img/                 # 静态图片
├── docusaurus.config.js     # Docusaurus 配置
├── sidebars.js              # 侧边栏配置
└── package.json
```

## 自定义组件

### 多语言代码块

创建 `src/components/CodeTabs.tsx`：

```tsx
import Tabs from '@theme/Tabs';
import TabItem from '@theme/TabItem';
import CodeBlock from '@theme/CodeBlock';

interface CodeTabsProps {
  examples: {
    language: string;
    label: string;
    code: string;
  }[];
}

export default function CodeTabs({ examples }: CodeTabsProps) {
  return (
    <Tabs groupId="programming-language">
      {examples.map(({ language, label, code }) => (
        <TabItem key={language} value={language} label={label}>
          <CodeBlock language={language}>{code}</CodeBlock>
        </TabItem>
      ))}
    </Tabs>
  );
}
```

### 使用示例

```mdx
import CodeTabs from '@site/src/components/CodeTabs';

<CodeTabs examples={[
  {
    language: 'python',
    label: 'Python',
    code: `from openai import OpenAI
client = OpenAI(base_url="http://gateway:8080/v1")`,
  },
  {
    language: 'javascript',
    label: 'JavaScript',
    code: `import OpenAI from 'openai';
const client = new OpenAI({ baseURL: 'http://gateway:8080/v1' });`,
  },
]} />
```

## 部署

### GitHub Pages

```bash
npm run build
npm run deploy
```

### Vercel

连接 GitHub 仓库，自动部署。

### Netlify

```bash
npm run build
# 部署 build/ 目录
```

### Docker

```dockerfile
FROM node:18-alpine AS builder
WORKDIR /app
COPY . .
RUN npm install && npm run build

FROM nginx:alpine
COPY --from=builder /app/build /usr/share/nginx/html
EXPOSE 80
```

## 下一步

1. 完成 Docusaurus 初始化
2. 配置 Algolia DocSearch
3. 添加自定义组件
4. 设置 CI/CD 自动部署
