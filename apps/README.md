# Orthic Dashboard

Unified control center for Airlock, Nexus, and Helix.

## Tech Stack

- **Framework**: Next.js 16 (App Router)
- **UI**: shadcn/ui, Tailwind CSS, React Flow
- **State & Data**: TanStack Query, Zustand, Axios
- **Forms & Schema**: React Hook Form, Zod
- **Visualization**: Recharts, ECharts, TanStack Table
- **Auth**: better-auth
- **Engineering**: Biome, Playwright, MSW

## Getting Started

### Prerequisites

- Node.js 18+
- pnpm 8+

### Installation

```bash
# Install dependencies
pnpm install
```

### Development

```bash
# Start development server
pnpm dev
```

Open [http://localhost:3000](http://localhost:3000) in your browser.

### Build

```bash
# Build for production
pnpm build

# Start production server
pnpm start
```

### Code Quality

```bash
# Format code
pnpm format

# Check code
pnpm check

# Lint
pnpm lint
```

### Testing

```bash
# Run tests
pnpm test

# Run tests with UI
pnpm test:ui
```

## Project Structure

```
apps/dashboard/
├── src/
│   ├── app/              # Next.js App Router
│   ├── components/       # React components
│   ├── lib/              # Utility functions
│   ├── hooks/            # Custom hooks
│   ├── store/            # Zustand stores
│   └── types/            # TypeScript types
├── tests/                # Playwright tests
└── public/               # Static assets
```

## Environment Variables

Copy `.env.example` to `.env.local` and configure:

```bash
cp .env.example .env.local
```

## License

BSL-1.1 (Business Source License)
