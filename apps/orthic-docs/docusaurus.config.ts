import {themes as prismThemes} from 'prism-react-renderer';
import type {Config} from '@docusaurus/types';
import type * as Preset from '@docusaurus/preset-classic';

const config: Config = {
  title: 'Orthic',
  tagline: '企业级 LLM Gateway',
  favicon: 'img/favicon.ico',

  url: 'https://docs.orthic.io',
  baseUrl: '/',

  organizationName: 'orthic',
  projectName: 'orthic',

  onBrokenLinks: 'warn',
  onBrokenMarkdownLinks: 'warn',

  i18n: {
    defaultLocale: 'zh-Hans',
    locales: ['zh-Hans'],
  },

  markdown: {
    mermaid: true,
  },

  themes: ['@docusaurus/theme-mermaid'],

  presets: [
    [
      'classic',
      {
        docs: {
          routeBasePath: '/docs',
          sidebarPath: './sidebars.ts',
          showLastUpdateTime: true,
        },
        blog: false,
        theme: {
          customCss: './src/css/custom.css',
        },
      } satisfies Preset.Options,
    ],
  ],

  themeConfig: {
    image: 'img/orthic-social-card.png',
    navbar: {
      title: 'Orthic',
      logo: {
        alt: 'Orthic Logo',
        src: 'img/logo.svg',
      },
      items: [
        {
          type: 'docSidebar',
          sidebarId: 'docs',
          position: 'left',
          label: '文档',
        },
        {
          to: '/docs/api-reference/gateway-api',
          label: 'API',
          position: 'left',
        },
        {
          to: '/docs/changelog',
          label: '更新日志',
          position: 'left',
        },
      ],
    },
    footer: {
      style: 'dark',
      links: [
        {
          title: '文档',
          items: [
            {label: '快速开始', to: '/docs/getting-started/quickstart'},
            {label: 'API 参考', to: '/docs/api-reference/gateway-api'},
            {label: '部署指南', to: '/docs/deployment/docker'},
          ],
        },
        {
          title: '社区',
          items: [
            {label: 'Slack', href: 'https://orthic-community.slack.com'},
          ],
        },
        {
          title: '更多',
          items: [
            {label: '更新日志', to: '/docs/changelog'},
          ],
        },
      ],
      copyright: `Copyright © ${new Date().getFullYear()} Orthic. Built with Docusaurus.`,
    },
    prism: {
      theme: prismThemes.github,
      darkTheme: prismThemes.dracula,
      additionalLanguages: ['bash', 'rust', 'go', 'java', 'yaml', 'toml', 'json'],
    },
    colorMode: {
      defaultMode: 'light',
      disableSwitch: false,
      respectPrefersColorScheme: true,
    },
    tableOfContents: {
      minHeadingLevel: 2,
      maxHeadingLevel: 4,
    },
    docs: {
      sidebar: {
        hideable: true,
        autoCollapseCategories: true,
      },
    },
  } satisfies Preset.ThemeConfig,
};

export default config;
