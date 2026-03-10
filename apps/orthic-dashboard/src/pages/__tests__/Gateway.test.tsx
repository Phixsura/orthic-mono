import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen, fireEvent } from '@testing-library/react';
import { MemoryRouter } from 'react-router-dom';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { ThemeProvider } from '@/contexts/ThemeContext';
import { GatewayPage } from '@/pages/Gateway';
import { useAuthStore } from '@/stores/auth';
import '@/i18n';

// Mock navigate
const mockNavigate = vi.fn();
vi.mock('react-router-dom', async () => {
  const actual = await vi.importActual('react-router-dom');
  return {
    ...actual,
    useNavigate: () => mockNavigate,
  };
});

// Mock API — all data inline to avoid hoisting issues
vi.mock('@/api/console', () => ({
  apiKeysApi: {
    list: vi.fn().mockResolvedValue({
      data: [
        {
          id: 'ak_001',
          name: 'Production Key',
          key_prefix: 'sk-air-prod',
          enabled: true,
          rpm_limit: 60,
          tpm_limit: 100000,
          created_at: '2026-01-01T00:00:00Z',
          updated_at: '2026-01-01T00:00:00Z',
        },
        {
          id: 'ak_002',
          name: 'Dev Key',
          key_prefix: 'sk-air-dev',
          enabled: false,
          rpm_limit: null,
          tpm_limit: null,
          created_at: '2026-02-01T00:00:00Z',
          updated_at: '2026-02-01T00:00:00Z',
        },
      ],
    }),
    delete: vi.fn().mockResolvedValue({}),
    update: vi.fn().mockResolvedValue({}),
    rotate: vi.fn().mockResolvedValue({ secret: 'sk-air-new-secret' }),
  },
  providersApi: {
    list: vi.fn().mockResolvedValue({
      data: [
        {
          id: 'prov_001',
          name: 'OpenAI',
          provider_type: 'openai',
          enabled: true,
          created_at: '2026-01-01T00:00:00Z',
        },
      ],
    }),
  },
  routesApi: {
    list: vi.fn().mockResolvedValue({
      data: [
        {
          id: 'rt_001',
          name: 'finance-bot',
          enabled: true,
          created_at: '2026-01-01T00:00:00Z',
        },
      ],
    }),
  },
  dashboardsApi: { list: vi.fn().mockResolvedValue([]) },
  projectsApi: { list: vi.fn().mockResolvedValue([]) },
}));

vi.mock('react-hot-toast', () => ({
  default: {
    success: vi.fn(),
    error: vi.fn(),
  },
}));

function createTestQueryClient() {
  return new QueryClient({
    defaultOptions: {
      queries: { retry: false },
      mutations: { retry: false },
    },
  });
}

function renderGateway(initialTab?: string) {
  const queryClient = createTestQueryClient();
  const entry = initialTab ? `/gateway?tab=${initialTab}` : '/gateway';
  return render(
    <QueryClientProvider client={queryClient}>
      <ThemeProvider>
        <MemoryRouter initialEntries={[entry]}>
          <GatewayPage />
        </MemoryRouter>
      </ThemeProvider>
    </QueryClientProvider>
  );
}

describe('GatewayPage', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    // ProvidersContent conditionally enables query on isAuthenticated
    useAuthStore.setState({ isAuthenticated: true });
  });

  it('renders tab section with key/provider/route tabs', async () => {
    renderGateway();

    // Wait for page to load
    await screen.findByText('Production Key');

    const bodyText = document.body.textContent || '';
    expect(bodyText).toMatch(/api.?key|key/i);
    expect(bodyText).toMatch(/provider/i);
    expect(bodyText).toMatch(/route/i);
  });

  it('shows API keys tab content by default', async () => {
    renderGateway();

    const keyName = await screen.findByText('Production Key');
    expect(keyName).toBeInTheDocument();
  });

  it('displays API key prefix', async () => {
    renderGateway();

    await screen.findByText('Production Key');
    expect(screen.getByText(/sk-air-prod/)).toBeInTheDocument();
  });

  it('shows both enabled and disabled keys', async () => {
    renderGateway();

    await screen.findByText('Production Key');
    expect(screen.getByText('Dev Key')).toBeInTheDocument();
  });

  it('can switch to providers tab via URL param', async () => {
    renderGateway('providers');

    // Provider content should load — multiple "OpenAI" elements expected (type label + name)
    const providerElements = await screen.findAllByText('OpenAI');
    expect(providerElements.length).toBeGreaterThanOrEqual(1);
  });

  it('can switch to routes tab via URL param', async () => {
    renderGateway('routes');

    const routeName = await screen.findByText('finance-bot');
    expect(routeName).toBeInTheDocument();
  });
});
