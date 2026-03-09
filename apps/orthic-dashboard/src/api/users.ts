import { consoleApi, PaginatedResponse, PaginationParams } from './client';

// ==================== Generated Types ====================
// Types are derived from Rust DTOs via OpenAPI → openapi-typescript.
// Run `pnpm run generate-api` to regenerate after backend DTO changes.
// DO NOT hand-write types that exist in the OpenAPI schema.
import type { components } from './types/console';

// Frontend-only type aliases (derived from UserItem fields)
export type UserRole = 'admin' | 'editor' | 'viewer';
export type UserStatus = 'active' | 'inactive' | 'pending';

export type UserItem = components['schemas']['UserResponse'];
export type InviteUserRequest = components['schemas']['InviteUserRequest'];
export type InviteUserResponse = components['schemas']['InviteUserResponse'];
export type UpdateUserRoleRequest = components['schemas']['UpdateUserRoleRequest'];
export type UpdateUserStatusRequest = components['schemas']['UpdateUserStatusRequest'];
export type UserActionResponse = components['schemas']['UserActionResponse'];

// Backend response format for user list
interface UserListResponse {
  users: UserItem[];
  total: number;
  page: number;
  per_page: number;
  total_pages: number;
}

// ==================== API ====================

export const usersApi = {
  list: async (
    params?: PaginationParams & { search?: string; role?: string; status?: string }
  ): Promise<PaginatedResponse<UserItem>> => {
    const response = await consoleApi.get<UserListResponse>('/users', { params });
    const { users, ...pagination } = response.data;
    return { data: users, ...pagination };
  },

  invite: async (data: InviteUserRequest): Promise<InviteUserResponse> => {
    const response = await consoleApi.post<InviteUserResponse>('/users/invite', data);
    return response.data;
  },

  updateRole: async (id: string, data: UpdateUserRoleRequest) => {
    const response = await consoleApi.patch<UserActionResponse>(`/users/${id}/role`, data);
    return response.data;
  },

  updateStatus: async (id: string, data: UpdateUserStatusRequest) => {
    const response = await consoleApi.patch<UserActionResponse>(`/users/${id}/status`, data);
    return response.data;
  },
};
