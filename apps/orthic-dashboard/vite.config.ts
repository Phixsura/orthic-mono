import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';
import path from 'path';

export default defineConfig({
  plugins: [react()],
  resolve: {
    alias: {
      '@': path.resolve(__dirname, './src'),
      // Force single React instance to prevent "Invalid hook call" errors
      'react': path.resolve(__dirname, './node_modules/react'),
      'react-dom': path.resolve(__dirname, './node_modules/react-dom'),
    },
  },
  server: {
    port: 5173,
    proxy: {
      // =============================================================================
      // 统一 Ingress 路由设计
      // =============================================================================
      // 后端服务已直接接受完整路径，无需 rewrite
      //   /api/iam/*   -> orthic-user (身份认证)
      //   /api/admin/* -> orthic-console (管理控制台)
      //   /v1/*        -> orthic-gateway (LLM API)
      // =============================================================================

      // orthic-user service (身份认证)
      // 通过 OrbStack Ingress 访问，需要设置正确的 Host header
      '/api/iam': {
        target: process.env.ORTHIC_USER_URL || 'http://www.k8s.orb.local:80',
        changeOrigin: true,
        headers: { Host: 'orthic.local' },
      },
      // orthic-console service (管理控制台)
      '/api/admin': {
        target: process.env.ORTHIC_CONSOLE_URL || 'http://www.k8s.orb.local:80',
        changeOrigin: true,
        headers: { Host: 'orthic.local' },
      },
      // orthic-gateway service (LLM API)
      '/v1': {
        target: process.env.ORTHIC_GATEWAY_URL || 'http://www.k8s.orb.local:80',
        changeOrigin: true,
        headers: { Host: 'orthic.local' },
      },
    },
  },
  build: {
    rollupOptions: {
      output: {
        manualChunks: {
          vendor: ['react', 'react-dom', 'react-router-dom'],
          query: ['@tanstack/react-query'],
          charts: ['recharts'],
        },
      },
    },
  },
});
