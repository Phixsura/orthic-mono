// @ts-check
// Docusaurus 配置文件
// 文档：https://docusaurus.io/docs/configuration

const lightCodeTheme = require('prism-react-renderer/themes/github');
const darkCodeTheme = require('prism-react-renderer/themes/dracula');

/** @type {import('@docusaurus/types').Config} */
const config = {
  title: 'Orthic Documentation',
  tagline: '企业级 LLM Gateway',
  favicon: 'img/favicon.ico',

  // 生产 URL
  url: 'https://docs.orthic.io',
  baseUrl: '/',

  // GitHub Pages 配置（如果使用）
  organizationName: 'your-org',
  projectName: 'orthic',

  onBrokenLinks: 'throw',
  onBrokenMarkdownLinks: 'warn',

  i18n: {
    defaultLocale: 'zh-Hans',
    locales: ['zh-Hans', 'en'],
  },

  presets: [
    [
      'classic',
      /** @type {import('@docusaurus/preset-classic').Options} */
      ({
        docs: {
          routeBasePath: '/', // 文档作为首页
          sidebarPath: require.resolve('./sidebars.js'),
          editUrl: 'https://github.com/your-org/orthic/tree/main/docs/official/',
          showLastUpdateTime: true,
          showLastUpdateAuthor: true,
        },
        blog: false, // 禁用博客
        theme: {
          customCss: require.resolve('./src/css/custom.css'),
        },
      }),
    ],
  ],

  themeConfig:
    /** @type {import('@docusaurus/preset-classic').ThemeConfig} */
    ({
      // 社交卡片
      image: 'img/orthic-social-card.png',

      // 导航栏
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
            to: '/api-reference/gateway-api',
            label: 'API',
            position: 'left',
          },
          {
            to: '/changelog',
            label: '更新日志',
            position: 'left',
          },
          // 右侧
          {
            href: 'https://github.com/your-org/orthic',
            label: 'GitHub',
            position: 'right',
          },
          {
            type: 'localeDropdown',
            position: 'right',
          },
          {
            type: 'search',
            position: 'right',
          },
        ],
      },

      // 页脚
      footer: {
        style: 'dark',
        links: [
          {
            title: '文档',
            items: [
              { label: '快速开始', to: '/getting-started/quickstart' },
              { label: 'API 参考', to: '/api-reference/gateway-api' },
              { label: '部署指南', to: '/deployment/docker' },
            ],
          },
          {
            title: '社区',
            items: [
              { label: 'GitHub Discussions', href: 'https://github.com/your-org/orthic/discussions' },
              { label: 'Slack', href: 'https://orthic-community.slack.com' },
              { label: 'Twitter', href: 'https://twitter.com/OrthicGateway' },
            ],
          },
          {
            title: '更多',
            items: [
              { label: '更新日志', to: '/changelog' },
              { label: '状态页面', href: 'https://status.orthic.io' },
              { label: 'GitHub', href: 'https://github.com/your-org/orthic' },
            ],
          },
        ],
        copyright: `Copyright © ${new Date().getFullYear()} Orthic. Built with Docusaurus.`,
      },

      // 代码高亮
      prism: {
        theme: lightCodeTheme,
        darkTheme: darkCodeTheme,
        additionalLanguages: ['bash', 'rust', 'go', 'java', 'csharp', 'yaml', 'toml'],
      },

      // Algolia 搜索
      algolia: {
        appId: 'YOUR_APP_ID',
        apiKey: 'YOUR_SEARCH_API_KEY',
        indexName: 'orthic',
        contextualSearch: true,
        searchPagePath: 'search',
      },

      // 公告栏
      announcementBar: {
        id: 'v1_release',
        content:
          '🎉 Orthic v1.0 正式发布！<a href="/changelog">查看更新日志</a>',
        backgroundColor: '#3578e5',
        textColor: '#fff',
        isCloseable: true,
      },

      // 目录配置
      tableOfContents: {
        minHeadingLevel: 2,
        maxHeadingLevel: 4,
      },

      // 颜色模式
      colorMode: {
        defaultMode: 'light',
        disableSwitch: false,
        respectPrefersColorScheme: true,
      },
    }),

  // 插件
  plugins: [
    // 代码块复制按钮已内置

    // OpenAPI 文档生成（可选）
    // [
    //   'docusaurus-plugin-openapi-docs',
    //   {
    //     id: 'openapi',
    //     docsPluginId: 'classic',
    //     config: {
    //       gateway: {
    //         specPath: 'openapi/gateway.yaml',
    //         outputDir: 'docs/api-reference/generated',
    //       },
    //     },
    //   },
    // ],
  ],

  // 自定义脚本
  scripts: [
    // 分析脚本等
  ],

  // Markdown 配置
  markdown: {
    mermaid: true,
  },

  themes: ['@docusaurus/theme-mermaid'],
};

module.exports = config;
