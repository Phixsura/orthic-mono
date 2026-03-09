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
    port: 3300,
    proxy: {
      // Unified Ingress routing:
      //   /api/iam/*   -> orthic-user   (IAM)
      //   /api/admin/* -> orthic-console (Admin)
      //   /v1/*        -> orthic-gateway (LLM API)

      '/api/iam': {
        target: process.env.ORTHIC_USER_URL || 'http://localhost:3100',
        changeOrigin: true,
      },
      '/api/admin': {
        target: process.env.ORTHIC_CONSOLE_URL || 'http://localhost:3200',
        changeOrigin: true,
      },
      '/v1': {
        target: process.env.ORTHIC_GATEWAY_URL || 'http://localhost:8080',
        changeOrigin: true,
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
          uplot: ['uplot'],
        },
      },
    },
  },
});
