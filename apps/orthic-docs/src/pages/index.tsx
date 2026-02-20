import React from 'react';
import Layout from '@theme/Layout';
import Link from '@docusaurus/Link';
import styles from './index.module.css';

// Icons as inline SVGs
const Icons = {
  zap: (
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
      <polygon points="13 2 3 14 12 14 11 22 21 10 12 10 13 2"/>
    </svg>
  ),
  shield: (
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
      <path d="M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10z"/>
      <path d="m9 12 2 2 4-4"/>
    </svg>
  ),
  chart: (
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
      <path d="M3 3v18h18"/>
      <path d="m19 9-5 5-4-4-3 3"/>
    </svg>
  ),
  dollar: (
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
      <circle cx="12" cy="12" r="10"/>
      <path d="M16 8h-6a2 2 0 1 0 0 4h4a2 2 0 1 1 0 4H8"/>
      <path d="M12 18V6"/>
    </svg>
  ),
  lock: (
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
      <rect width="18" height="11" x="3" y="11" rx="2" ry="2"/>
      <path d="M7 11V7a5 5 0 0 1 10 0v4"/>
    </svg>
  ),
  globe: (
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
      <circle cx="12" cy="12" r="10"/>
      <path d="M2 12h20"/>
      <path d="M12 2a15.3 15.3 0 0 1 4 10 15.3 15.3 0 0 1-4 10 15.3 15.3 0 0 1-4-10 15.3 15.3 0 0 1 4-10z"/>
    </svg>
  ),
  cpu: (
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
      <rect x="4" y="4" width="16" height="16" rx="2"/>
      <rect x="9" y="9" width="6" height="6"/>
      <path d="M9 1v3"/>
      <path d="M15 1v3"/>
      <path d="M9 20v3"/>
      <path d="M15 20v3"/>
      <path d="M20 9h3"/>
      <path d="M20 14h3"/>
      <path d="M1 9h3"/>
      <path d="M1 14h3"/>
    </svg>
  ),
  check: (
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
      <polyline points="20 6 9 17 4 12"/>
    </svg>
  ),
  arrowRight: (
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
      <path d="M5 12h14"/>
      <path d="m12 5 7 7-7 7"/>
    </svg>
  ),
  play: (
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
      <polygon points="5 3 19 12 5 21 5 3"/>
    </svg>
  ),
};

// Metric Card Component
function MetricCard({ label, value, change, trend }: { label: string; value: string; change: string; trend: 'up' | 'down' }) {
  return (
    <div className={styles.metricCard}>
      <div className={styles.metricLabel}>{label}</div>
      <div className={styles.metricValue}>{value}</div>
      <div className={`${styles.metricChange} ${trend === 'up' ? styles.trendUp : styles.trendDown}`}>
        {trend === 'up' ? '↑' : '↓'} {change}
      </div>
    </div>
  );
}

// Feature Card Component
function FeatureCard({ icon, title, description }: { icon: React.ReactNode; title: string; description: string }) {
  return (
    <div className={styles.featureCard}>
      <div className={styles.featureIcon}>{icon}</div>
      <h3 className={styles.featureTitle}>{title}</h3>
      <p className={styles.featureDescription}>{description}</p>
    </div>
  );
}

// Pricing Card Component
function PricingCard({
  title,
  price,
  period,
  description,
  features,
  highlighted = false,
  cta
}: {
  title: string;
  price: string;
  period: string;
  description: string;
  features: string[];
  highlighted?: boolean;
  cta: string;
}) {
  return (
    <div className={`${styles.pricingCard} ${highlighted ? styles.pricingHighlighted : ''}`}>
      {highlighted && <div className={styles.pricingBadge}>Most Popular</div>}
      <h3 className={styles.pricingTitle}>{title}</h3>
      <div className={styles.pricingPrice}>
        <span className={styles.priceAmount}>{price}</span>
        <span className={styles.pricePeriod}>{period}</span>
      </div>
      <p className={styles.pricingDescription}>{description}</p>
      <ul className={styles.pricingFeatures}>
        {features.map((feature, idx) => (
          <li key={idx}>
            <span className={styles.checkIcon}>{Icons.check}</span>
            {feature}
          </li>
        ))}
      </ul>
      <Link to="/getting-started/quickstart" className={`${styles.pricingCta} ${highlighted ? styles.ctaPrimary : styles.ctaSecondary}`}>
        {cta}
      </Link>
    </div>
  );
}

export default function Home(): JSX.Element {
  return (
    <Layout
      title="Enterprise LLM Gateway"
      description="One API to connect all LLMs. Secure, observable, cost-effective AI gateway for enterprise."
    >
      <main className={styles.main}>
        {/* Hero Section */}
        <section className={styles.hero}>
          <div className={styles.heroBackground}>
            <div className={styles.heroGlow} />
            <div className={styles.heroGrid} />
          </div>

          <div className={styles.heroContent}>
            <div className={styles.heroBadge}>
              <span className={styles.badgeDot} />
              Open Source & Self-Hosted
            </div>

            <h1 className={styles.heroTitle}>
              <span className={styles.heroTitleGradient}>One API</span>
              <br />
              All LLM Providers
            </h1>

            <p className={styles.heroSubtitle}>
              Enterprise-grade gateway for AI applications.
              Unified access, security guardrails, real-time observability, and cost control.
            </p>

            <div className={styles.heroCta}>
              <Link to="/getting-started/quickstart" className={styles.ctaPrimary}>
                Get Started
                <span className={styles.ctaIcon}>{Icons.arrowRight}</span>
              </Link>
              <Link to="/concepts/architecture" className={styles.ctaSecondary}>
                <span className={styles.ctaIcon}>{Icons.play}</span>
                View Architecture
              </Link>
            </div>

            {/* Live Metrics Dashboard Preview */}
            <div className={styles.dashboardPreview}>
              <div className={styles.dashboardHeader}>
                <div className={styles.dashboardDots}>
                  <span /><span /><span />
                </div>
                <span className={styles.dashboardTitle}>Real-time Analytics</span>
                <span className={styles.liveIndicator}>
                  <span className={styles.liveDot} />
                  Live
                </span>
              </div>
              <div className={styles.dashboardBody}>
                <div className={styles.metricsGrid}>
                  <MetricCard label="Requests / min" value="12,847" change="23%" trend="up" />
                  <MetricCard label="Avg Latency" value="142ms" change="8%" trend="down" />
                  <MetricCard label="Success Rate" value="99.97%" change="0.2%" trend="up" />
                  <MetricCard label="Cost Saved" value="$2,340" change="15%" trend="up" />
                </div>
                <div className={styles.chartPlaceholder}>
                  <div className={styles.chartBars}>
                    {[65, 45, 80, 55, 90, 70, 85, 60, 95, 75, 88, 72].map((height, i) => (
                      <div key={i} className={styles.chartBar} style={{ height: `${height}%` }} />
                    ))}
                  </div>
                  <div className={styles.chartLabels}>
                    <span>00:00</span>
                    <span>06:00</span>
                    <span>12:00</span>
                    <span>18:00</span>
                    <span>Now</span>
                  </div>
                </div>
              </div>
            </div>
          </div>
        </section>

        {/* Providers Section */}
        <section className={styles.providers}>
          <p className={styles.providersLabel}>Works with all major LLM providers</p>
          <div className={styles.providerLogos}>
            {['OpenAI', 'Anthropic', 'Azure', 'DeepSeek', 'Zhipu', 'Moonshot', 'Ollama'].map((provider) => (
              <div key={provider} className={styles.providerLogo}>{provider}</div>
            ))}
          </div>
        </section>

        {/* Features Section */}
        <section className={styles.features}>
          <div className={styles.sectionHeader}>
            <h2 className={styles.sectionTitle}>Everything you need for production AI</h2>
            <p className={styles.sectionSubtitle}>
              Built for teams that need reliability, security, and visibility into their AI infrastructure.
            </p>
          </div>

          <div className={styles.featuresGrid}>
            <FeatureCard
              icon={Icons.zap}
              title="Unified API"
              description="One API endpoint for all LLM providers. Switch providers without code changes. Full OpenAI SDK compatibility."
            />
            <FeatureCard
              icon={Icons.shield}
              title="Security & Compliance"
              description="PII detection, prompt injection protection, content moderation. AES-256 encrypted key storage."
            />
            <FeatureCard
              icon={Icons.chart}
              title="Real-time Observability"
              description="Token usage, latency, cost per request. Complete audit logs and distributed tracing."
            />
            <FeatureCard
              icon={Icons.dollar}
              title="Cost Management"
              description="Per-route quotas and rate limits. Budget alerts before you overspend."
            />
            <FeatureCard
              icon={Icons.globe}
              title="Multi-Provider Routing"
              description="Load balancing, automatic failover, conditional routing based on request content."
            />
            <FeatureCard
              icon={Icons.cpu}
              title="High Performance"
              description="Built in Rust for minimal latency overhead. Sub-millisecond proxy latency at scale."
            />
          </div>
        </section>

        {/* Code Example Section */}
        <section className={styles.codeSection}>
          <div className={styles.sectionHeader}>
            <h2 className={styles.sectionTitle}>Drop-in replacement for OpenAI</h2>
            <p className={styles.sectionSubtitle}>
              Change two lines of code. Keep everything else the same.
            </p>
          </div>

          <div className={styles.codeContainer}>
            <div className={styles.codeHeader}>
              <span className={styles.codeLang}>Python</span>
              <span className={styles.codeCaption}>Works with any OpenAI-compatible SDK</span>
            </div>
            <pre className={styles.codeBlock}>
              <code>{`from openai import OpenAI

client = OpenAI(
    base_url="https://gateway.your-company.com/v1",  # Your Orthic Gateway
    api_key="sk-air-xxx"                              # Orthic API Key
)

# Everything else stays exactly the same
response = client.chat.completions.create(
    model="gpt4-production",  # Route name, not model name
    messages=[{"role": "user", "content": "Hello!"}]
)

print(response.choices[0].message.content)`}</code>
            </pre>
          </div>
        </section>

        {/* Pricing Section */}
        <section className={styles.pricing}>
          <div className={styles.sectionHeader}>
            <h2 className={styles.sectionTitle}>Simple, transparent pricing</h2>
            <p className={styles.sectionSubtitle}>
              Self-hosted and open source. No per-request fees. No vendor lock-in.
            </p>
          </div>

          <div className={styles.pricingGrid}>
            <PricingCard
              title="Community"
              price="Free"
              period="forever"
              description="Perfect for development and small teams"
              features={[
                'Unlimited requests',
                'All LLM providers',
                'Basic observability',
                'Community support',
                'Docker deployment',
              ]}
              cta="Get Started"
            />
            <PricingCard
              title="Enterprise"
              price="Custom"
              period="contact us"
              description="For organizations with advanced needs"
              features={[
                'Everything in Community',
                'SSO / SAML authentication',
                'Advanced guardrails',
                'Priority support',
                'Custom integrations',
                'SLA guarantees',
              ]}
              highlighted
              cta="Contact Sales"
            />
            <PricingCard
              title="Cloud (Coming Soon)"
              price="Usage"
              period="based"
              description="Managed service, zero maintenance"
              features={[
                'Fully managed',
                'Global edge deployment',
                'Automatic scaling',
                '99.99% SLA',
                'SOC 2 Type II',
              ]}
              cta="Join Waitlist"
            />
          </div>
        </section>

        {/* Trust Section */}
        <section className={styles.trust}>
          <div className={styles.trustGrid}>
            <div className={styles.trustItem}>
              <div className={styles.trustIcon}>{Icons.lock}</div>
              <h4>SOC 2 Ready</h4>
              <p>Built with enterprise security requirements in mind</p>
            </div>
            <div className={styles.trustItem}>
              <div className={styles.trustIcon}>{Icons.globe}</div>
              <h4>Open Source</h4>
              <p>Fully auditable codebase, no black boxes</p>
            </div>
            <div className={styles.trustItem}>
              <div className={styles.trustIcon}>{Icons.cpu}</div>
              <h4>Self-Hosted</h4>
              <p>Your data never leaves your infrastructure</p>
            </div>
            <div className={styles.trustItem}>
              <div className={styles.trustIcon}>{Icons.shield}</div>
              <h4>GDPR Compliant</h4>
              <p>Full control over data residency</p>
            </div>
          </div>
        </section>

        {/* CTA Section */}
        <section className={styles.finalCta}>
          <div className={styles.ctaCard}>
            <h2>Ready to take control of your AI infrastructure?</h2>
            <p>Deploy Orthic in 5 minutes. No credit card required.</p>
            <div className={styles.ctaButtons}>
              <Link to="/getting-started/quickstart" className={styles.ctaPrimary}>
                Start Building
                <span className={styles.ctaIcon}>{Icons.arrowRight}</span>
              </Link>
              <Link to="/concepts/architecture" className={styles.ctaSecondary}>
                Read the Docs
              </Link>
            </div>
          </div>
        </section>
      </main>
    </Layout>
  );
}
