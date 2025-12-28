# Orthic Mono Frontend

## 技术栈

| 分类 | 技术 |
|------|------|
| 框架 | Next.js 16 (App Router) |
| UI | shadcn/ui + Tailwind CSS + React Flow |
| 状态管理 | TanStack Query + Zustand |
| 网络 | Axios |
| 表单 | React Hook Form + Zod |
| 可视化 | Recharts + TanStack Table |
| 认证 | better-auth |
| 工程化 | Biome + Playwright + MSW |

## 环境要求

- Node.js 18+
- pnpm 9+

## 安装依赖

```bash
cd apps
pnpm install
```

## 开发命令

| 命令 | 说明 |
|------|------|
| `pnpm dev` | 启动开发服务器 |
| `pnpm build` | 构建生产版本 |
| `pnpm start` | 启动生产服务器 |
| `pnpm lint` | ESLint 检查 |
| `pnpm format` | Biome 格式化 |
| `pnpm check` | Biome 检查 |
| `pnpm test` | Playwright 测试 |

## 项目结构

```
apps/
├── src/
│   ├── app/              # Next.js App Router 页面
│   ├── components/       # React 组件
│   ├── lib/              # 工具函数
│   ├── hooks/            # 自定义 Hooks
│   ├── stores/           # Zustand 状态
│   ├── services/         # API 服务
│   └── types/            # TypeScript 类型
├── public/               # 静态资源
├── biome.json            # Biome 配置
├── components.json       # shadcn/ui 配置
└── tailwind.config.ts    # Tailwind 配置
```

## shadcn/ui 组件使用

添加新组件：

```bash
pnpm dlx shadcn@latest add button
pnpm dlx shadcn@latest add card
pnpm dlx shadcn@latest add dialog
```

## 代码规范

### 格式化

```bash
pnpm format
```

### 检查

```bash
pnpm check
```

### 修复

```bash
pnpm biome check --write
```

## API 服务封装

使用 Axios 封装请求，示例：

```typescript
import { api } from '@/lib/api'

// GET 请求
const { data } = await api.get('/users')

// POST 请求
const { data } = await api.post('/users', { name: 'test' })
```

## 状态管理

### 全局状态 (Zustand)

```typescript
import { useStore } from '@/stores/counter'

function Component() {
  const count = useStore((state) => state.count)
}
```

### 服务器状态 (TanStack Query)

```typescript
import { useQuery } from '@tanstack/react-query'

function useUsers() {
  return useQuery({
    queryKey: ['users'],
    queryFn: () => api.get('/users'),
  })
}
```

## 表单验证

```typescript
import { useForm } from 'react-hook-form'
import { zodResolver } from '@hookform/resolvers/zod'
import { z } from 'zod'

const schema = z.object({
  email: z.string().email(),
  password: z.string().min(8),
})

function LoginForm() {
  const form = useForm({
    resolver: zodResolver(schema),
  })
}
```

## 测试

### 单元测试

```bash
pnpm test
```

### E2E 测试

```bash
pnpm exec playwright install
pnpm test:e2e
```

### Mock 数据 (MSW)

在 `src/mocks/` 目录下定义 Mock 处理器。

## 认证 (better-auth)

```typescript
import { useAuth } from 'better-auth/react'

function UserInfo() {
  const { data: session } = useAuth()
  return <div>{session?.user.name}</div>
}
```
