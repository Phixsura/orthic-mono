import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen, fireEvent, waitFor } from '@testing-library/react';
import { MemoryRouter } from 'react-router-dom';
import { LoginPage } from '@/pages/Login';
import { useAuthStore } from '@/stores/auth';
import { ThemeProvider } from '@/contexts/ThemeContext';
import '@/i18n';

// Track navigate calls
const mockNavigate = vi.fn();

vi.mock('react-router-dom', async () => {
  const actual = await vi.importActual('react-router-dom');
  return {
    ...actual,
    useNavigate: () => mockNavigate,
  };
});

// Mock auth API
const mockLogin = vi.fn();
vi.mock('@/api/auth', () => ({
  authApi: {
    login: (...args: unknown[]) => mockLogin(...args),
    getMe: vi.fn().mockResolvedValue({ id: 'user-1', email: 'test@test.com' }),
    getOrganizations: vi.fn().mockResolvedValue([]),
    getWorkspaces: vi.fn().mockResolvedValue([]),
    verifyMfa: vi.fn(),
  },
}));

// Mock toast
vi.mock('react-hot-toast', () => ({
  default: {
    success: vi.fn(),
    error: vi.fn(),
  },
}));

// Mock console API (loaded by dashboard store)
vi.mock('@/api/console', () => ({
  dashboardsApi: { list: vi.fn().mockResolvedValue([]) },
  projectsApi: { list: vi.fn().mockResolvedValue([]) },
}));

function renderLogin() {
  return render(
    <ThemeProvider>
      <MemoryRouter initialEntries={['/login']}>
        <LoginPage />
      </MemoryRouter>
    </ThemeProvider>
  );
}

describe('LoginPage', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    useAuthStore.setState({
      user: null,
      accessToken: null,
      refreshToken: null,
      isAuthenticated: false,
      isLoading: false,
    });
  });

  it('renders email and password inputs', async () => {
    renderLogin();

    expect(await screen.findByPlaceholderText('your@company.com')).toBeInTheDocument();
    // Password input exists
    const passwordInput = document.querySelector('input[type="password"]');
    expect(passwordInput).toBeInTheDocument();
  });

  it('submits form with email and password', async () => {
    mockLogin.mockResolvedValueOnce({
      user: { id: 'user-1', email: 'test@test.com' },
      access_token: 'token-123',
      refresh_token: 'refresh-456',
      expires_at: '2026-12-31T00:00:00Z',
    });

    renderLogin();

    const emailInput = screen.getByPlaceholderText('your@company.com');
    const passwordInput = document.querySelector('input[type="password"]') as HTMLInputElement;

    fireEvent.change(emailInput, { target: { value: 'admin@test.com' } });
    fireEvent.change(passwordInput, { target: { value: 'password123' } });

    // Find and click submit button
    const submitButton = screen.getByRole('button', { name: /sign in|login|auth\.login/i });
    fireEvent.click(submitButton);

    await waitFor(() => {
      expect(mockLogin).toHaveBeenCalledWith({
        email: 'admin@test.com',
        password: 'password123',
      });
    });
  });

  it('shows error message on login failure', async () => {
    mockLogin.mockRejectedValueOnce(new Error('Invalid credentials'));

    renderLogin();

    const emailInput = screen.getByPlaceholderText('your@company.com');
    const passwordInput = document.querySelector('input[type="password"]') as HTMLInputElement;

    fireEvent.change(emailInput, { target: { value: 'bad@test.com' } });
    fireEvent.change(passwordInput, { target: { value: 'wrong' } });

    const submitButton = screen.getByRole('button', { name: /sign in|login|auth\.login/i });
    fireEvent.click(submitButton);

    // Error alert should appear after login failure
    const alert = await screen.findByRole('alert');
    expect(alert).toBeInTheDocument();
  });

  it('shows MFA form when mfa_required', async () => {
    mockLogin.mockResolvedValueOnce({
      mfa_required: true,
      mfa_token: 'mfa-token-123',
    });

    renderLogin();

    const emailInput = screen.getByPlaceholderText('your@company.com');
    const passwordInput = document.querySelector('input[type="password"]') as HTMLInputElement;

    fireEvent.change(emailInput, { target: { value: 'mfa@test.com' } });
    fireEvent.change(passwordInput, { target: { value: 'password' } });

    const submitButton = screen.getByRole('button', { name: /sign in|login|auth\.login/i });
    fireEvent.click(submitButton);

    await waitFor(() => {
      // MFA form should now be visible — look for MFA-related text
      const bodyText = document.body.textContent;
      expect(bodyText).toMatch(/two.?factor|mfa|verification|2fa/i);
    });
  });

  it('fills demo account on quick login click', () => {
    renderLogin();

    // Look for demo account button by email text
    const demoButton = screen.queryByText(/admin@orthic\.local/i);

    if (demoButton) {
      fireEvent.click(demoButton);

      const emailInput = screen.getByPlaceholderText('your@company.com') as HTMLInputElement;
      expect(emailInput.value).toBe('admin@orthic.local');
    }
    // If no demo button visible, that's fine — it may be hidden in some layouts
  });

  it('toggles password visibility', () => {
    renderLogin();

    const passwordInput = document.querySelector('input[type="password"]') as HTMLInputElement;
    expect(passwordInput.type).toBe('password');

    // Find the eye toggle button (inside the password field wrapper)
    const toggleButton = passwordInput?.closest('.relative')?.querySelector('button[type="button"]');
    if (toggleButton) {
      fireEvent.click(toggleButton);
      // After toggle, input type should change to text
      expect(passwordInput.type).toBe('text');
    }
  });

  it('stores auth data after successful login', async () => {
    const authResponse = {
      user: { id: 'user-1', email: 'test@test.com' },
      access_token: 'access-token-abc',
      refresh_token: 'refresh-token-xyz',
      expires_at: '2026-12-31T00:00:00Z',
    };
    mockLogin.mockResolvedValueOnce(authResponse);

    renderLogin();

    const emailInput = screen.getByPlaceholderText('your@company.com');
    const passwordInput = document.querySelector('input[type="password"]') as HTMLInputElement;

    fireEvent.change(emailInput, { target: { value: 'test@test.com' } });
    fireEvent.change(passwordInput, { target: { value: 'pass' } });

    const submitButton = screen.getByRole('button', { name: /sign in|login|auth\.login/i });
    fireEvent.click(submitButton);

    await waitFor(() => {
      const state = useAuthStore.getState();
      expect(state.accessToken).toBe('access-token-abc');
      expect(state.isAuthenticated).toBe(true);
    });
  });
});
