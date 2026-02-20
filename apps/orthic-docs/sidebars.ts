import type {SidebarsConfig} from '@docusaurus/plugin-content-docs';

const sidebars: SidebarsConfig = {
  docs: [
    {
      type: 'doc',
      id: 'index',
      label: '概览',
    },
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
    {
      type: 'category',
      label: 'AI Gateway',
      items: [
        'features/gateway/routing',
        'features/gateway/load-balancing',
        'features/gateway/retry-fallback',
        'features/gateway/caching',
        'features/gateway/webhooks',
      ],
    },
    {
      type: 'category',
      label: '安全 & 合规',
      items: [
        'features/security/authentication',
        'features/security/encryption',
        'features/security/guardrails',
      ],
    },
    {
      type: 'category',
      label: '可观测性',
      collapsed: false,
      link: {
        type: 'doc',
        id: 'features/observability/index',
      },
      items: [
        'features/observability/logging',
        'features/observability/tracing',
        'features/observability/metrics',
        'features/observability/budget',
      ],
    },
    {
      type: 'category',
      label: '成本管理',
      items: [
        'features/billing/quota',
        'features/billing/usage',
      ],
    },
    {
      type: 'category',
      label: '集成',
      items: [
        'integrations/providers',
      ],
    },
    {
      type: 'category',
      label: '使用指南',
      items: [
        'guides/multi-provider',
        'guides/rate-limiting',
        'guides/pii-detection',
        'guides/integration-examples',
        'guides/security-best-practices',
      ],
    },
    {
      type: 'category',
      label: 'API 参考',
      items: [
        'api-reference/gateway-api',
        'api-reference/sdk-reference',
        'api-reference/error-codes',
        'api-reference/playground',
      ],
    },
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
        'guides/troubleshooting',
      ],
    },
    {
      type: 'category',
      label: '更多',
      items: [
        'changelog',
        'faq',
        'support',
      ],
    },
  ],
};

export default sidebars;
