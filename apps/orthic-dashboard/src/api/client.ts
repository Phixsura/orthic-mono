import axios, { AxiosError, AxiosInstance, InternalAxiosRequestConfig } from 'axios';
import toast from 'react-hot-toast';
import { useAuthStore } from '@/stores/auth';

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

// API 基础配置 - 优先使用运行时配置，否则使用构建时配置
// 新路由设计：
//   /api/iam/* -> orthic-user (身份认证服务)
//   /api/admin/* -> orthic-console (管理控制台)
const USER_API_URL =
  window.__CONFIG__?.USER_API_URL ||
  import.meta.env.VITE_USER_API_URL ||
  '/api/iam';
const CONSOLE_API_URL =
  window.__CONFIG__?.CONSOLE_API_URL ||
  import.meta.env.VITE_CONSOLE_API_URL ||
  '/api/admin';

// 创建 axios 实例
function createClient(baseURL: string): AxiosInstance {
  const client = axios.create({
    baseURL,
    timeout: 30000,
    headers: {
      'Content-Type': 'application/json',
    },
  });

  // 请求拦截器 - 添加认证 token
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

  // 响应拦截器 - 统一错误处理
  client.interceptors.response.use(
    (response) => response,
    async (error: AxiosError<{ error?: string; message?: string; detail?: string }>) => {
      const status = error.response?.status;
      const errorMessage =
        error.response?.data?.error ||
        error.response?.data?.message ||
        error.response?.data?.detail ||
        error.message ||
        'An unexpected error occurred';

      // 401 - 未授权，清除 token 并跳转登录
      if (status === 401) {
        useAuthStore.getState().logout();
        // 不显示 toast，让路由守卫处理
        return Promise.reject(error);
      }

      // 403 - 禁止访问
      if (status === 403) {
        toast.error('You do not have permission to perform this action');
        return Promise.reject(error);
      }

      // 429 - 请求过多
      if (status === 429) {
        toast.error('Too many requests. Please try again later.');
        return Promise.reject(error);
      }

      // 500+ - 服务器错误
      if (status && status >= 500) {
        toast.error('Server error. Please try again later.');
        return Promise.reject(error);
      }

      // 其他错误显示具体信息
      if (status && status >= 400) {
        toast.error(errorMessage);
      }

      return Promise.reject(error);
    }
  );

  return client;
}

// 导出 API 客户端实例
export const userApi = createClient(USER_API_URL);
export const consoleApi = createClient(CONSOLE_API_URL);

// 类型定义
export interface ApiError {
  error: string;
  message?: string;
  detail?: string;
  code?: string;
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
