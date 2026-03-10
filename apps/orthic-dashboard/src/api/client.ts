import axios, { AxiosError, AxiosInstance, InternalAxiosRequestConfig } from 'axios';
import toast from 'react-hot-toast';
import { useAuthStore } from '@/stores/auth';
import i18n from '@/i18n';

// Runtime config from window.__CONFIG__ (set in public/config.js)
declare global {
  interface Window {
    __CONFIG__?: {
      USER_API_URL?: string;
      CONSOLE_API_URL?: string;
      GATEWAY_API_URL?: string;
    };
  }
}

// API base config - prefer runtime config, fall back to build-time config
// Route design:
//   /api/iam/* -> orthic-user (identity service)
//   /api/admin/* -> orthic-console (admin console)
const USER_API_URL =
  window.__CONFIG__?.USER_API_URL ||
  import.meta.env.VITE_USER_API_URL ||
  '/api/iam';
const CONSOLE_API_URL =
  window.__CONFIG__?.CONSOLE_API_URL ||
  import.meta.env.VITE_CONSOLE_API_URL ||
  '/api/admin';

// Module-scope refresh lock
let refreshPromise: Promise<boolean> | null = null;

// Auth endpoints that should NOT trigger refresh
const AUTH_PATHS = ['/auth/login', '/auth/refresh', '/auth/register', '/auth/forgot-password'];

// Create axios instance
function createClient(baseURL: string): AxiosInstance {
  const client = axios.create({
    baseURL,
    timeout: 30000,
    headers: {
      'Content-Type': 'application/json',
    },
  });

  // Request interceptor - add auth token
  client.interceptors.request.use(
    (config: InternalAxiosRequestConfig) => {
      const token = useAuthStore.getState().accessToken;
      if (token) {
        config.headers.Authorization = `Bearer ${token}`;
      }
      return config;
    },
    (error) => Promise.reject(error)
  );

  // Response interceptor - unified error handling
  client.interceptors.response.use(
    (response) => response,
    async (error: AxiosError<{ error?: { code: number; message: string }; message?: string }>) => {
      const status = error.response?.status;
      const errorData = error.response?.data;
      const errorMessage =
        (typeof errorData?.error === 'object' ? errorData.error.message : errorData?.error) ||
        errorData?.message ||
        error.message ||
        i18n.t('errors.unexpected');

      // 401 - Attempt token refresh before logging out
      if (status === 401) {
        const originalRequest = error.config;
        // Don't retry auth endpoints
        if (originalRequest && AUTH_PATHS.some(p => originalRequest.url?.includes(p))) {
          return Promise.reject(error);
        }

        // Attempt token refresh (with lock to prevent concurrent refreshes)
        if (!refreshPromise) {
          refreshPromise = useAuthStore.getState().refreshAuth().finally(() => {
            refreshPromise = null;
          });
        }

        try {
          const success = await refreshPromise;
          if (success && originalRequest) {
            // Retry with new token
            const newToken = useAuthStore.getState().accessToken;
            originalRequest.headers.Authorization = `Bearer ${newToken}`;
            return axios(originalRequest);
          }
        } catch {
          // Refresh failed
        }

        // Refresh failed or no config to retry
        useAuthStore.getState().logout();
        return Promise.reject(error);
      }

      // 403 - Forbidden
      if (status === 403) {
        toast.error(i18n.t('errors.forbidden'));
        return Promise.reject(error);
      }

      // 429 - Too many requests
      if (status === 429) {
        toast.error(i18n.t('errors.tooManyRequests'));
        return Promise.reject(error);
      }

      // 500+ - Server error
      if (status && status >= 500) {
        toast.error(i18n.t('errors.serverError'));
        return Promise.reject(error);
      }

      // Other errors show specific message
      if (status && status >= 400) {
        toast.error(errorMessage);
      }

      return Promise.reject(error);
    }
  );

  return client;
}

// Export API client instances
export const userApi = createClient(USER_API_URL);
export const consoleApi = createClient(CONSOLE_API_URL);

// Type definitions
export interface ApiError {
  error: {
    code: number;
    message: string;
  };
}

export interface PaginatedResponse<T> {
  data: T[];
  total: number;
  page: number;
  per_page: number;
  total_pages: number;
}

export interface PaginationParams {
  page?: number;
  per_page?: number;
}
