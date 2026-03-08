import { userApi } from './client';

// Request types
export interface LoginRequest {
  email: string;
  password: string;
  organization_id?: string;
}

export interface RegisterRequest {
  email: string;
  password: string;
  display_name?: string;
}

export interface RefreshTokenRequest {
  refresh_token: string;
}

export interface ResetPasswordRequest {
  email: string;
}

export interface ConfirmResetPasswordRequest {
  token: string;
  new_password: string;
}

export interface MfaVerifyRequest {
  mfa_token: string;
  code: string;
}

// Response types
export interface User {
  id: string;
  email: string;
  display_name: string | null;
  avatar_url: string | null;
  mfa_enabled: boolean;
  locale: string;
  created_at: string;
  updated_at: string;
}

export interface AuthResponse {
  access_token: string;
  refresh_token: string;
  expires_at: string;
  user: User;
}

export interface MfaRequiredResponse {
  mfa_required: true;
  mfa_token: string;
}

export interface MfaSetupResponse {
  secret: string;
  qr_code_url: string;
  recovery_codes: string[];
}

export interface Organization {
  id: string;
  name: string;
  description: string | null;
  created_at: string;
  role: 'owner' | 'admin' | 'member';
}

export interface Workspace {
  id: string;
  organization_id: string;
  name: string;
  description: string | null;
  workspace_type: 'personal' | 'team' | 'project';
  created_at: string;
  updated_at: string;
  role?: 'owner' | 'admin' | 'member';
}

export interface SwitchWorkspaceResponse {
  access_token: string;
  refresh_token: string;
  expires_at: string;
  workspace_id: string;
}

export interface CreateWorkspaceRequest {
  name: string;
  slug: string;
  description?: string;
  workspace_type?: 'team' | 'project';
  environment?: string;
}

// API functions
export const authApi = {
  // Register
  register: async (data: RegisterRequest) => {
    const response = await userApi.post<{ success: boolean; user_id: string; message: string }>(
      '/auth/register',
      data
    );
    return response.data;
  },

  // Login
  login: async (data: LoginRequest) => {
    const response = await userApi.post<AuthResponse | MfaRequiredResponse>('/auth/login', data);
    return response.data;
  },

  // Logout
  logout: async (allDevices = false) => {
    await userApi.post('/auth/logout', { all_devices: allDevices });
  },

  // Refresh token
  refresh: async (data: RefreshTokenRequest) => {
    const response = await userApi.post<AuthResponse>('/auth/refresh', data);
    return response.data;
  },

  // Request password reset
  resetPassword: async (data: ResetPasswordRequest) => {
    await userApi.post('/auth/password/reset', data);
  },

  // Confirm password reset
  confirmResetPassword: async (data: ConfirmResetPasswordRequest) => {
    await userApi.post('/auth/password/reset/confirm', data);
  },

  // Enable MFA
  enableMfa: async () => {
    const response = await userApi.post<MfaSetupResponse>('/auth/mfa/enable');
    return response.data;
  },

  // Disable MFA
  disableMfa: async (password: string) => {
    await userApi.post('/auth/mfa/disable', { password });
  },

  // Verify MFA
  verifyMfa: async (data: MfaVerifyRequest) => {
    const response = await userApi.post<AuthResponse>('/auth/mfa/verify', data);
    return response.data;
  },

  // Get current user
  getMe: async () => {
    const response = await userApi.get<User>('/users/me');
    return response.data;
  },

  // Update user profile
  updateMe: async (data: Partial<Pick<User, 'display_name' | 'avatar_url' | 'locale'>>) => {
    const response = await userApi.put<User>('/users/me', data);
    return response.data;
  },

  // Change password
  changePassword: async (currentPassword: string, newPassword: string) => {
    await userApi.put('/users/me/password', {
      current_password: currentPassword,
      new_password: newPassword,
    });
  },

  // Get user organizations
  getOrganizations: async () => {
    const response = await userApi.get<Organization[]>('/organizations');
    return response.data;
  },

  // Switch organization
  switchOrganization: async (organizationId: string) => {
    const response = await userApi.post<AuthResponse>('/organizations/switch', {
      organization_id: organizationId,
    });
    return response.data;
  },

  // Get user workspaces
  getWorkspaces: async () => {
    const response = await userApi.get<{ workspaces: Workspace[] }>('/workspaces');
    return response.data.workspaces;
  },

  // Switch workspace
  switchWorkspace: async (workspaceId: string) => {
    const response = await userApi.post<SwitchWorkspaceResponse>('/workspaces/switch', {
      workspace_id: workspaceId,
    });
    return response.data;
  },

  // Create workspace
  createWorkspace: async (data: CreateWorkspaceRequest) => {
    const response = await userApi.post<Workspace>('/workspaces', data);
    return response.data;
  },
};
