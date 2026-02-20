// Runtime configuration - can be replaced at deployment time
// This file is loaded before the app and sets window.__CONFIG__
//
// 统一 Ingress 路由设计:
//   /api/iam/*   -> orthic-user (身份认证)
//   /api/admin/* -> orthic-console (管理控制台)
//   /v1/*        -> orthic-gateway (LLM API)
//
window.__CONFIG__ = {
  // API URLs - override these for different environments
  // Empty string means use VITE_*_API_URL from build, or defaults from client.ts
  USER_API_URL: '',     // Default: /api/iam
  CONSOLE_API_URL: '',  // Default: /api/admin
  GATEWAY_API_URL: '',  // Default: /v1
};
