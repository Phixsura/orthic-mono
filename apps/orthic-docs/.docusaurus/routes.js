import React from 'react';
import ComponentCreator from '@docusaurus/ComponentCreator';

export default [
  {
    path: '/',
    component: ComponentCreator('/', '553'),
    routes: [
      {
        path: '/',
        component: ComponentCreator('/', 'e41'),
        routes: [
          {
            path: '/',
            component: ComponentCreator('/', '364'),
            routes: [
              {
                path: '/api-reference/error-codes',
                component: ComponentCreator('/api-reference/error-codes', 'f24'),
                exact: true,
                sidebar: "docs"
              },
              {
                path: '/api-reference/gateway-api',
                component: ComponentCreator('/api-reference/gateway-api', '73d'),
                exact: true,
                sidebar: "docs"
              },
              {
                path: '/api-reference/playground',
                component: ComponentCreator('/api-reference/playground', '4bd'),
                exact: true,
                sidebar: "docs"
              },
              {
                path: '/api-reference/sdk-reference',
                component: ComponentCreator('/api-reference/sdk-reference', 'f3d'),
                exact: true,
                sidebar: "docs"
              },
              {
                path: '/changelog',
                component: ComponentCreator('/changelog', '0e7'),
                exact: true,
                sidebar: "docs"
              },
              {
                path: '/concepts/architecture',
                component: ComponentCreator('/concepts/architecture', '623'),
                exact: true,
                sidebar: "docs"
              },
              {
                path: '/concepts/request-flow',
                component: ComponentCreator('/concepts/request-flow', '88f'),
                exact: true,
                sidebar: "docs"
              },
              {
                path: '/concepts/route-config',
                component: ComponentCreator('/concepts/route-config', '50c'),
                exact: true,
                sidebar: "docs"
              },
              {
                path: '/concepts/route-protocol',
                component: ComponentCreator('/concepts/route-protocol', 'b11'),
                exact: true,
                sidebar: "docs"
              },
              {
                path: '/concepts/sidecar',
                component: ComponentCreator('/concepts/sidecar', '19d'),
                exact: true,
                sidebar: "docs"
              },
              {
                path: '/deployment/configuration',
                component: ComponentCreator('/deployment/configuration', '687'),
                exact: true,
                sidebar: "docs"
              },
              {
                path: '/deployment/docker',
                component: ComponentCreator('/deployment/docker', 'dcb'),
                exact: true,
                sidebar: "docs"
              },
              {
                path: '/deployment/kubernetes',
                component: ComponentCreator('/deployment/kubernetes', '777'),
                exact: true,
                sidebar: "docs"
              },
              {
                path: '/faq',
                component: ComponentCreator('/faq', 'a17'),
                exact: true,
                sidebar: "docs"
              },
              {
                path: '/features/billing/quota',
                component: ComponentCreator('/features/billing/quota', '81a'),
                exact: true,
                sidebar: "docs"
              },
              {
                path: '/features/billing/usage',
                component: ComponentCreator('/features/billing/usage', 'acf'),
                exact: true,
                sidebar: "docs"
              },
              {
                path: '/features/gateway/caching',
                component: ComponentCreator('/features/gateway/caching', '683'),
                exact: true,
                sidebar: "docs"
              },
              {
                path: '/features/gateway/load-balancing',
                component: ComponentCreator('/features/gateway/load-balancing', '967'),
                exact: true,
                sidebar: "docs"
              },
              {
                path: '/features/gateway/retry-fallback',
                component: ComponentCreator('/features/gateway/retry-fallback', 'dbb'),
                exact: true,
                sidebar: "docs"
              },
              {
                path: '/features/gateway/routing',
                component: ComponentCreator('/features/gateway/routing', '25e'),
                exact: true,
                sidebar: "docs"
              },
              {
                path: '/features/gateway/webhooks',
                component: ComponentCreator('/features/gateway/webhooks', 'c2d'),
                exact: true,
                sidebar: "docs"
              },
              {
                path: '/features/observability',
                component: ComponentCreator('/features/observability', '3ab'),
                exact: true,
                sidebar: "docs"
              },
              {
                path: '/features/observability/budget',
                component: ComponentCreator('/features/observability/budget', '66c'),
                exact: true,
                sidebar: "docs"
              },
              {
                path: '/features/observability/logging',
                component: ComponentCreator('/features/observability/logging', 'eba'),
                exact: true,
                sidebar: "docs"
              },
              {
                path: '/features/observability/metrics',
                component: ComponentCreator('/features/observability/metrics', '8cb'),
                exact: true,
                sidebar: "docs"
              },
              {
                path: '/features/observability/tracing',
                component: ComponentCreator('/features/observability/tracing', '54e'),
                exact: true,
                sidebar: "docs"
              },
              {
                path: '/features/security/authentication',
                component: ComponentCreator('/features/security/authentication', '322'),
                exact: true,
                sidebar: "docs"
              },
              {
                path: '/features/security/encryption',
                component: ComponentCreator('/features/security/encryption', 'aba'),
                exact: true,
                sidebar: "docs"
              },
              {
                path: '/features/security/guardrails',
                component: ComponentCreator('/features/security/guardrails', '1ed'),
                exact: true,
                sidebar: "docs"
              },
              {
                path: '/getting-started/first-request',
                component: ComponentCreator('/getting-started/first-request', '4a2'),
                exact: true,
                sidebar: "docs"
              },
              {
                path: '/getting-started/installation',
                component: ComponentCreator('/getting-started/installation', '5eb'),
                exact: true,
                sidebar: "docs"
              },
              {
                path: '/getting-started/quickstart',
                component: ComponentCreator('/getting-started/quickstart', '9e0'),
                exact: true,
                sidebar: "docs"
              },
              {
                path: '/guides/capacity-planning',
                component: ComponentCreator('/guides/capacity-planning', 'b1e'),
                exact: true,
                sidebar: "docs"
              },
              {
                path: '/guides/integration-examples',
                component: ComponentCreator('/guides/integration-examples', '203'),
                exact: true,
                sidebar: "docs"
              },
              {
                path: '/guides/multi-provider',
                component: ComponentCreator('/guides/multi-provider', '3eb'),
                exact: true,
                sidebar: "docs"
              },
              {
                path: '/guides/operations',
                component: ComponentCreator('/guides/operations', '817'),
                exact: true,
                sidebar: "docs"
              },
              {
                path: '/guides/pii-detection',
                component: ComponentCreator('/guides/pii-detection', 'd66'),
                exact: true,
                sidebar: "docs"
              },
              {
                path: '/guides/rate-limiting',
                component: ComponentCreator('/guides/rate-limiting', '877'),
                exact: true,
                sidebar: "docs"
              },
              {
                path: '/guides/security-best-practices',
                component: ComponentCreator('/guides/security-best-practices', '3d1'),
                exact: true,
                sidebar: "docs"
              },
              {
                path: '/guides/troubleshooting',
                component: ComponentCreator('/guides/troubleshooting', 'c26'),
                exact: true,
                sidebar: "docs"
              },
              {
                path: '/guides/upgrade-migration',
                component: ComponentCreator('/guides/upgrade-migration', '3b2'),
                exact: true,
                sidebar: "docs"
              },
              {
                path: '/integrations/providers',
                component: ComponentCreator('/integrations/providers', '5bf'),
                exact: true,
                sidebar: "docs"
              },
              {
                path: '/support',
                component: ComponentCreator('/support', '93f'),
                exact: true,
                sidebar: "docs"
              },
              {
                path: '/',
                component: ComponentCreator('/', '552'),
                exact: true,
                sidebar: "docs"
              }
            ]
          }
        ]
      }
    ]
  },
  {
    path: '*',
    component: ComponentCreator('*'),
  },
];
