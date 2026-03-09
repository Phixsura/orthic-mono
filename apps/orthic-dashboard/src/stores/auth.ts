import { create } from 'zustand';
import { persist, createJSONStorage } from 'zustand/middleware';
import { authApi, User, Organization, Workspace, AuthResponse, CreateWorkspaceRequest } from '@/api/auth';
import { useDashboardStore } from '@/stores/dashboard';

interface AuthState {
  // State
  user: User | null;
  accessToken: string | null;
  refreshToken: string | null;
  expiresAt: string | null;
  organizations: Organization[];
  currentOrganization: Organization | null;
  workspaces: Workspace[];
  currentWorkspace: Workspace | null;
  currentWorkspaceId: string | null; // Persisted workspace ID for restoring after refresh
  isAuthenticated: boolean;
  isLoading: boolean;
  switchError: string | null; // Error message for workspace switch failures

  // Actions
  setAuth: (auth: AuthResponse) => void;
  setUser: (user: User) => void;
  setOrganizations: (orgs: Organization[]) => void;
  setCurrentOrganization: (org: Organization | null) => void;
  setWorkspaces: (workspaces: Workspace[]) => void;
  setCurrentWorkspace: (workspace: Workspace | null) => void;
  switchWorkspace: (workspaceId: string) => Promise<boolean>;
  createWorkspace: (data: CreateWorkspaceRequest) => Promise<Workspace | null>;
  clearSwitchError: () => void;
  logout: () => void;
  refreshAuth: () => Promise<boolean>;
  initialize: () => Promise<void>;
}

export const useAuthStore = create<AuthState>()(
  persist(
    (set, get) => ({
      // Initial state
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
      isLoading: true,
      switchError: null,

      // Set auth data after login
      setAuth: (auth: AuthResponse) => {
        set({
          user: auth.user,
          accessToken: auth.access_token,
          refreshToken: auth.refresh_token,
          expiresAt: auth.expires_at,
          isAuthenticated: true,
        });
      },

      // Update user data
      setUser: (user: User) => {
        set({ user });
      },

      // Set organizations
      setOrganizations: (orgs: Organization[]) => {
        set({ organizations: orgs });
        // Auto-select first org if none selected
        const current = get().currentOrganization;
        if (!current && orgs.length > 0) {
          set({ currentOrganization: orgs[0] });
        }
      },

      // Set current organization
      setCurrentOrganization: (org: Organization | null) => {
        set({ currentOrganization: org });
      },

      // Set workspaces
      setWorkspaces: (workspaces: Workspace[]) => {
        set({ workspaces });
        // Auto-select first workspace if none selected
        const current = get().currentWorkspace;
        if (!current && workspaces.length > 0) {
          set({ currentWorkspace: workspaces[0] });
        }
      },

      // Set current workspace (local only, no API call)
      setCurrentWorkspace: (workspace: Workspace | null) => {
        set({
          currentWorkspace: workspace,
          currentWorkspaceId: workspace?.id || null,
        });
      },

      // Switch workspace with API call
      switchWorkspace: async (workspaceId: string) => {
        set({ switchError: null });
        try {
          const response = await authApi.switchWorkspace(workspaceId);
          // Update tokens
          set({
            accessToken: response.access_token,
            refreshToken: response.refresh_token,
            expiresAt: response.expires_at,
          });
          // Update current workspace
          const workspace = get().workspaces.find((w) => w.id === workspaceId);
          if (workspace) {
            set({
              currentWorkspace: workspace,
              currentWorkspaceId: workspace.id,
            });
          }
          return true;
        } catch (error) {
          console.error('Switch workspace failed:', error);
          const errorMessage = error instanceof Error ? error.message : 'Failed to switch workspace';
          set({ switchError: errorMessage });
          return false;
        }
      },

      // Clear switch error
      clearSwitchError: () => {
        set({ switchError: null });
      },

      // Create a new workspace
      createWorkspace: async (data: CreateWorkspaceRequest) => {
        try {
          const workspace = await authApi.createWorkspace(data);
          // Add to workspaces list
          const workspaces = [...get().workspaces, workspace];
          set({ workspaces });
          return workspace;
        } catch {
          return null;
        }
      },

      // Logout
      logout: () => {
        set({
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
          switchError: null,
        });
        // Reset other stores to prevent stale data on next login
        useDashboardStore.getState().reset();
      },

      // Refresh auth token
      refreshAuth: async () => {
        const { refreshToken } = get();
        if (!refreshToken) return false;

        try {
          const auth = await authApi.refresh({ refresh_token: refreshToken });
          get().setAuth(auth);
          return true;
        } catch {
          get().logout();
          return false;
        }
      },

      // Initialize auth state on app load
      initialize: async () => {
        const { accessToken, expiresAt, currentWorkspaceId } = get();

        // Check if token exists and not expired
        if (accessToken && expiresAt) {
          const isExpired = new Date(expiresAt) < new Date();

          if (isExpired) {
            // Try to refresh
            const success = await get().refreshAuth();
            if (!success) {
              set({ isLoading: false });
              return;
            }
          }

          // Fetch user, organizations, and workspaces
          try {
            const [user, orgs, workspaces] = await Promise.all([
              authApi.getMe(),
              authApi.getOrganizations(),
              authApi.getWorkspaces(),
            ]);

            // Restore previously selected workspace, or fall back to first
            let selectedWorkspace: Workspace | null = null;
            if (currentWorkspaceId && workspaces.length > 0) {
              selectedWorkspace = workspaces.find((w) => w.id === currentWorkspaceId) || null;
            }
            if (!selectedWorkspace && workspaces.length > 0) {
              selectedWorkspace = workspaces[0];
            }

            set({
              user,
              organizations: orgs,
              currentOrganization: orgs.length > 0 ? orgs[0] : null,
              workspaces,
              currentWorkspace: selectedWorkspace,
              currentWorkspaceId: selectedWorkspace?.id || null,
              isAuthenticated: true,
              isLoading: false,
            });
          } catch {
            get().logout();
            set({ isLoading: false });
          }
        } else {
          set({ isLoading: false });
        }
      },
    }),
    {
      name: 'orthic-auth',
      storage: createJSONStorage(() => sessionStorage),
      partialize: (state) => ({
        accessToken: state.accessToken,
        refreshToken: state.refreshToken,
        expiresAt: state.expiresAt,
        currentWorkspaceId: state.currentWorkspaceId, // Persist workspace selection
      }),
    }
  )
);
