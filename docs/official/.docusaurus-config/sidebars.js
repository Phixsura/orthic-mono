// @ts-check
// 侧边栏配置
// 文档：https://docusaurus.io/docs/sidebar

/** @type {import('@docusaurus/plugin-content-docs').SidebarsConfig} */
const sidebars = {
  docs: [
    // 首页
    {
      type: 'doc',
      id: 'README',
      label: '概览',
    },

    // 快速开始
    {
      type: 'category',
      label: '快速开始',
      collapsed: false,
      items: [
        'getting-started/quickstart',
        'getting-started/installation',
        'getting-started/first-request',
      ],
    },

    // 核心概念
    {
      type: 'category',
      label: '核心概念',
      items: [
        'concepts/architecture',
        'concepts/request-flow',
        'concepts/route-config',
        'concepts/route-protocol',
        'concepts/sidecar',
      ],
    },

    // 功能
    {
      type: 'category',
      label: '功能',
      items: [
        {
          type: 'category',
          label: 'Gateway',
          items: [
            'features/gateway/routing',
            'features/gateway/load-balancing',
            'features/gateway/retry-fallback',
            'features/gateway/webhooks',
          ],
        },
        {
          type: 'category',
          label: '安全',
          items: [
            'features/security/authentication',
            'features/security/encryption',
            'features/security/guardrails',
          ],
        },
        {
          type: 'category',
          label: '可观测性',
          items: [
            'features/observability/metrics',
            'features/observability/logging',
            'features/observability/tracing',
          ],
        },
        {
          type: 'category',
          label: '计费',
          items: [
            'features/billing/quota',
            'features/billing/usage',
          ],
        },
      ],
    },

    // 使用指南
    {
      type: 'category',
      label: '使用指南',
      items: [
        'guides/multi-provider',
        'guides/rate-limiting',
        'guides/pii-detection',
        'guides/integration-examples',
      ],
    },

    // API 参考
    {
      type: 'category',
      label: 'API 参考',
      items: [
        'api-reference/gateway-api',
        'api-reference/sdk-reference',
        'api-reference/error-codes',
      ],
    },

    // 部署运维
    {
      type: 'category',
      label: '部署运维',
      items: [
        'deployment/docker',
        'deployment/kubernetes',
        'deployment/configuration',
        'guides/operations',
        'guides/capacity-planning',
        'guides/upgrade-migration',
        'guides/security-best-practices',
        'guides/troubleshooting',
      ],
    },

    // 更多资源
    {
      type: 'category',
      label: '更多资源',
      items: [
        'changelog',
        'faq',
        'support',
      ],
    },
  ],
};

module.exports = sidebars;
