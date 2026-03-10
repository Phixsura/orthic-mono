import { describe, it, expect, beforeEach, vi } from 'vitest';
import { useAuthStore } from '@/stores/auth';
import { useDashboardStore } from '@/stores/dashboard';

// Mock the auth API to avoid real HTTP calls
vi.mock('@/api/auth', () => ({
  authApi: {
    refresh: vi.fn(),
    getMe: vi.fn(),
    getOrganizations: vi.fn(),
    getWorkspaces: vi.fn(),
    createWorkspace: vi.fn(),
  },
}));

// Mock the dashboard API
vi.mock('@/api/console', () => ({
  dashboardsApi: {
    list: vi.fn().mockResolvedValue([]),
    create: vi.fn(),
  },
  projectsApi: {
    list: vi.fn().mockResolvedValue([]),
  },
}));

describe('Auth Store', () => {
  beforeEach(() => {
    // Reset stores to initial state before each test
    useAuthStore.setState({
      user: null,
      accessToken: null,
      refreshToken: null,
      expiresAt: null,
      organizations: [],
      currentOrganization: null,
      workspaces: [],
      currentWorkspace: null,
      currentWorkspaceId: null,
      isAuthenticated: false,
      isLoading: false,
      switchError: null,
    });
    useDashboardStore.getState().reset();
  });

  describe('logout', () => {
    it('clears all auth state', () => {
      // Setup: simulate logged-in state
      useAuthStore.setState({
        user: { id: 'user-1', email: 'test@example.com' } as any,
        accessToken: 'token-123',
        refreshToken: 'refresh-456',
        expiresAt: '2026-12-31T00:00:00Z',
        organizations: [{ id: 'org-1', name: 'Test Org' } as any],
        currentOrganization: { id: 'org-1', name: 'Test Org' } as any,
        workspaces: [{ id: 'ws-1', name: 'Test Workspace' } as any],
        currentWorkspace: { id: 'ws-1', name: 'Test Workspace' } as any,
        currentWorkspaceId: 'ws-1',
        isAuthenticated: true,
      });

      // Act
      useAuthStore.getState().logout();

      // Assert: all state should be cleared
      const state = useAuthStore.getState();
      expect(state.user).toBeNull();
      expect(state.accessToken).toBeNull();
      expect(state.refreshToken).toBeNull();
      expect(state.expiresAt).toBeNull();
      expect(state.organizations).toEqual([]);
      expect(state.currentOrganization).toBeNull();
      expect(state.workspaces).toEqual([]);
      expect(state.currentWorkspace).toBeNull();
      expect(state.currentWorkspaceId).toBeNull();
      expect(state.isAuthenticated).toBe(false);
      expect(state.switchError).toBeNull();
    });

    it('resets dashboard store on logout', () => {
      // Setup: populate dashboard state
      useDashboardStore.setState({
        projects: [{ id: 'proj-1', name: 'Test' } as any],
        dashboards: [{ id: 'dash-1', title: 'Dashboard 1' } as any],
        currentDashboardId: 'dash-1',
        currentProjectId: 'proj-1',
      });

      // Act
      useAuthStore.getState().logout();

      // Assert: dashboard store should be reset
      const dashState = useDashboardStore.getState();
      expect(dashState.projects).toEqual([]);
      expect(dashState.dashboards).toEqual([]);
      expect(dashState.currentDashboardId).toBeNull();
      expect(dashState.currentProjectId).toBeNull();
    });

    it('prevents stale data across users', () => {
      // Simulate user A login
      useAuthStore.setState({
        user: { id: 'user-a', email: 'a@example.com' } as any,
        accessToken: 'token-a',
        isAuthenticated: true,
      });
      useDashboardStore.setState({
        projects: [{ id: 'proj-a', name: 'Project A' } as any],
      });

      // Logout
      useAuthStore.getState().logout();

      // Simulate user B login
      useAuthStore.setState({
        user: { id: 'user-b', email: 'b@example.com' } as any,
        accessToken: 'token-b',
        isAuthenticated: true,
      });

      // Verify: no data from user A visible
      const dashState = useDashboardStore.getState();
      expect(dashState.projects).toEqual([]);
    });
  });

  describe('setAuth', () => {
    it('sets auth data from login response', () => {
      const authResponse = {
        user: { id: 'user-1', email: 'test@example.com' },
        access_token: 'access-123',
        refresh_token: 'refresh-456',
        expires_at: '2026-12-31T00:00:00Z',
      } as any;

      useAuthStore.getState().setAuth(authResponse);

      const state = useAuthStore.getState();
      expect(state.accessToken).toBe('access-123');
      expect(state.refreshToken).toBe('refresh-456');
      expect(state.isAuthenticated).toBe(true);
    });
  });

  describe('setOrganizations', () => {
    it('auto-selects first org when none selected', () => {
      const orgs = [
        { id: 'org-1', name: 'Org 1' } as any,
        { id: 'org-2', name: 'Org 2' } as any,
      ];

      useAuthStore.getState().setOrganizations(orgs);

      const state = useAuthStore.getState();
      expect(state.organizations).toHaveLength(2);
      expect(state.currentOrganization?.id).toBe('org-1');
    });

    it('keeps current org if already selected', () => {
      // Pre-select org-2
      useAuthStore.setState({
        currentOrganization: { id: 'org-2', name: 'Org 2' } as any,
      });

      useAuthStore.getState().setOrganizations([
        { id: 'org-1', name: 'Org 1' } as any,
        { id: 'org-2', name: 'Org 2' } as any,
      ]);

      // Should keep org-2
      expect(useAuthStore.getState().currentOrganization?.id).toBe('org-2');
    });
  });
});
