/**
 * Orthic Website - Shared Components
 * Navigation, Footer, and Common UI Elements
 */

// Navigation Component
function renderNavigation(activePage = 'home') {
  return `
    <nav class="nav">
      <div class="nav-inner">
        <a href="index.html" class="logo">
          <span class="logo-icon">O</span>
          Orthic
        </a>

        <div class="nav-menu">
          <!-- Product -->
          <div class="nav-item">
            <a href="features.html" class="nav-link ${activePage === 'features' ? 'active' : ''}">
              Product
              <span class="nav-arrow">▼</span>
            </a>
            <div class="dropdown">
              <div class="dropdown-section">
                <a href="features.html" class="dropdown-link">
                  <span class="icon">
                    <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                      <path d="M12 2L2 7l10 5 10-5-10-5z"/>
                      <path d="M2 17l10 5 10-5"/>
                      <path d="M2 12l10 5 10-5"/>
                    </svg>
                  </span>
                  <span class="text">
                    <strong>Features</strong>
                    <span class="desc">All gateway capabilities</span>
                  </span>
                </a>
                <a href="features.html#security" class="dropdown-link">
                  <span class="icon">
                    <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                      <path d="M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10z"/>
                    </svg>
                  </span>
                  <span class="text">
                    <strong>Security</strong>
                    <span class="desc">Enterprise-grade protection</span>
                  </span>
                </a>
                <a href="features.html#observability" class="dropdown-link">
                  <span class="icon">
                    <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                      <path d="M21 12a9 9 0 11-18 0 9 9 0 0118 0z"/>
                      <path d="M9 12l2 2 4-4"/>
                    </svg>
                  </span>
                  <span class="text">
                    <strong>Observability</strong>
                    <span class="desc">Metrics, logs, traces</span>
                  </span>
                </a>
              </div>
              <div class="dropdown-section">
                <a href="features.html#providers" class="dropdown-link">
                  <span class="icon">
                    <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                      <rect x="3" y="3" width="7" height="7"/>
                      <rect x="14" y="3" width="7" height="7"/>
                      <rect x="14" y="14" width="7" height="7"/>
                      <rect x="3" y="14" width="7" height="7"/>
                    </svg>
                  </span>
                  <span class="text">
                    <strong>Providers</strong>
                    <span class="desc">30+ LLM integrations</span>
                  </span>
                </a>
              </div>
            </div>
          </div>

          <!-- Solutions -->
          <div class="nav-item">
            <a href="solutions.html" class="nav-link ${activePage === 'solutions' ? 'active' : ''}">
              Solutions
              <span class="nav-arrow">▼</span>
            </a>
            <div class="dropdown">
              <div class="dropdown-section">
                <div class="dropdown-label">By Use Case</div>
                <a href="solutions.html#enterprise" class="dropdown-link">
                  <span class="text">
                    <strong>Enterprise AI</strong>
                    <span class="desc">Secure AI for large orgs</span>
                  </span>
                </a>
                <a href="solutions.html#fintech" class="dropdown-link">
                  <span class="text">
                    <strong>FinTech</strong>
                    <span class="desc">Compliance & security</span>
                  </span>
                </a>
                <a href="solutions.html#healthcare" class="dropdown-link">
                  <span class="text">
                    <strong>Healthcare</strong>
                    <span class="desc">HIPAA compliant AI</span>
                  </span>
                </a>
              </div>
            </div>
          </div>

          <!-- Pricing -->
          <div class="nav-item">
            <a href="pricing.html" class="nav-link ${activePage === 'pricing' ? 'active' : ''}">
              Pricing
            </a>
          </div>

          <!-- Docs -->
          <div class="nav-item">
            <a href="docs.html" class="nav-link ${activePage === 'docs' ? 'active' : ''}">
              Docs
              <span class="nav-arrow">▼</span>
            </a>
            <div class="dropdown">
              <div class="dropdown-section">
                <a href="docs.html" class="dropdown-link">
                  <span class="icon">
                    <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                      <path d="M2 3h6a4 4 0 014 4v14a3 3 0 00-3-3H2z"/>
                      <path d="M22 3h-6a4 4 0 00-4 4v14a3 3 0 013-3h7z"/>
                    </svg>
                  </span>
                  <span class="text">
                    <strong>Documentation</strong>
                    <span class="desc">Guides & references</span>
                  </span>
                </a>
                <a href="docs.html#quickstart" class="dropdown-link">
                  <span class="icon">
                    <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                      <polygon points="13 2 3 14 12 14 11 22 21 10 12 10 13 2"/>
                    </svg>
                  </span>
                  <span class="text">
                    <strong>Quick Start</strong>
                    <span class="desc">Get started in 5 minutes</span>
                  </span>
                </a>
                <a href="docs.html#api" class="dropdown-link">
                  <span class="icon">
                    <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                      <polyline points="16 18 22 12 16 6"/>
                      <polyline points="8 6 2 12 8 18"/>
                    </svg>
                  </span>
                  <span class="text">
                    <strong>API Reference</strong>
                    <span class="desc">Complete API docs</span>
                  </span>
                </a>
              </div>
            </div>
          </div>

          <!-- Company -->
          <div class="nav-item">
            <a href="about.html" class="nav-link ${activePage === 'about' ? 'active' : ''}">
              Company
              <span class="nav-arrow">▼</span>
            </a>
            <div class="dropdown">
              <div class="dropdown-section">
                <a href="about.html" class="dropdown-link">
                  <span class="text">
                    <strong>About Us</strong>
                    <span class="desc">Our mission & team</span>
                  </span>
                </a>
                <a href="about.html#careers" class="dropdown-link">
                  <span class="text">
                    <strong>Careers</strong>
                    <span class="desc">Join the team</span>
                  </span>
                </a>
                <a href="about.html#contact" class="dropdown-link">
                  <span class="text">
                    <strong>Contact</strong>
                    <span class="desc">Get in touch</span>
                  </span>
                </a>
              </div>
            </div>
          </div>
        </div>

        <a href="https://console.orthic.dev" class="btn-nav-cta">
          Get Started
        </a>

        <button class="nav-toggle" aria-label="Toggle menu">
          <span></span>
          <span></span>
          <span></span>
        </button>
      </div>
    </nav>
  `;
}

// Footer Component
function renderFooter() {
  const currentYear = new Date().getFullYear();
  return `
    <footer class="footer">
      <div class="container">
        <div class="footer-grid">
          <div class="footer-brand">
            <a href="index.html" class="logo">
              <span class="logo-icon">O</span>
              Orthic
            </a>
            <p>Enterprise LLM Gateway. Secure, observable, and compliant AI infrastructure for modern enterprises.</p>
          </div>

          <div>
            <h4>Product</h4>
            <a href="features.html">Features</a>
            <a href="features.html#security">Security</a>
            <a href="features.html#observability">Observability</a>
            <a href="pricing.html">Pricing</a>
          </div>

          <div>
            <h4>Resources</h4>
            <a href="docs.html">Documentation</a>
            <a href="docs.html#api">API Reference</a>
            <a href="docs.html#quickstart">Quick Start</a>
            <a href="https://github.com/orthic-dev/orthic" target="_blank">GitHub</a>
          </div>

          <div>
            <h4>Company</h4>
            <a href="about.html">About</a>
            <a href="about.html#careers">Careers</a>
            <a href="about.html#contact">Contact</a>
            <a href="mailto:sales@orthic.dev">Sales</a>
          </div>
        </div>

        <div class="footer-bottom">
          <span>&copy; ${currentYear} Orthic. All rights reserved.</span>
          <div class="footer-social">
            <a href="https://github.com/orthic-dev" target="_blank" aria-label="GitHub">
              <svg width="20" height="20" viewBox="0 0 24 24" fill="currentColor">
                <path d="M12 0C5.37 0 0 5.37 0 12c0 5.31 3.435 9.795 8.205 11.385.6.105.825-.255.825-.57 0-.285-.015-1.23-.015-2.235-3.015.555-3.795-.735-4.035-1.41-.135-.345-.72-1.41-1.23-1.695-.42-.225-1.02-.78-.015-.795.945-.015 1.62.87 1.845 1.23 1.08 1.815 2.805 1.305 3.495.99.105-.78.42-1.305.765-1.605-2.67-.3-5.46-1.335-5.46-5.925 0-1.305.465-2.385 1.23-3.225-.12-.3-.54-1.53.12-3.18 0 0 1.005-.315 3.3 1.23.96-.27 1.98-.405 3-.405s2.04.135 3 .405c2.295-1.56 3.3-1.23 3.3-1.23.66 1.65.24 2.88.12 3.18.765.84 1.23 1.905 1.23 3.225 0 4.605-2.805 5.625-5.475 5.925.435.375.81 1.095.81 2.22 0 1.605-.015 2.895-.015 3.3 0 .315.225.69.825.57A12.02 12.02 0 0024 12c0-6.63-5.37-12-12-12z"/>
              </svg>
            </a>
            <a href="https://twitter.com/orthic_dev" target="_blank" aria-label="Twitter">
              <svg width="20" height="20" viewBox="0 0 24 24" fill="currentColor">
                <path d="M18.244 2.25h3.308l-7.227 8.26 8.502 11.24H16.17l-5.214-6.817L4.99 21.75H1.68l7.73-8.835L1.254 2.25H8.08l4.713 6.231zm-1.161 17.52h1.833L7.084 4.126H5.117z"/>
              </svg>
            </a>
            <a href="https://linkedin.com/company/orthic" target="_blank" aria-label="LinkedIn">
              <svg width="20" height="20" viewBox="0 0 24 24" fill="currentColor">
                <path d="M20.447 20.452h-3.554v-5.569c0-1.328-.027-3.037-1.852-3.037-1.853 0-2.136 1.445-2.136 2.939v5.667H9.351V9h3.414v1.561h.046c.477-.9 1.637-1.85 3.37-1.85 3.601 0 4.267 2.37 4.267 5.455v6.286zM5.337 7.433c-1.144 0-2.063-.926-2.063-2.065 0-1.138.92-2.063 2.063-2.063 1.14 0 2.064.925 2.064 2.063 0 1.139-.925 2.065-2.064 2.065zm1.782 13.019H3.555V9h3.564v11.452zM22.225 0H1.771C.792 0 0 .774 0 1.729v20.542C0 23.227.792 24 1.771 24h20.451C23.2 24 24 23.227 24 22.271V1.729C24 .774 23.2 0 22.222 0h.003z"/>
              </svg>
            </a>
          </div>
        </div>
      </div>
    </footer>
  `;
}

// Provider Logos Scroll
function renderProviderLogos() {
  const providers = [
    { name: 'OpenAI', icon: 'openai' },
    { name: 'Anthropic', icon: 'anthropic' },
    { name: 'Google AI', icon: 'google' },
    { name: 'Azure', icon: 'azure' },
    { name: 'AWS Bedrock', icon: 'aws' },
    { name: 'Mistral', icon: 'mistral' },
    { name: 'Cohere', icon: 'cohere' },
    { name: 'DeepSeek', icon: 'deepseek' },
    { name: 'Qwen', icon: 'qwen' },
    { name: 'LLaMA', icon: 'llama' },
    { name: 'Gemini', icon: 'gemini' },
    { name: 'Claude', icon: 'claude' },
  ];

  const providerHTML = providers.map(p => `
    <div class="provider-card">
      <span>${p.name}</span>
    </div>
  `).join('');

  return `
    <section class="providers">
      <div class="container">
        <div class="section-header center">
          <h2>30+ LLM Providers Supported</h2>
          <p>One gateway, all models. Switch providers without changing code.</p>
        </div>
      </div>
      <div class="providers-rows">
        <div class="providers-row scroll-left">
          <div class="providers-track">
            ${providerHTML}
            ${providerHTML}
          </div>
        </div>
      </div>
    </section>
  `;
}

// Background Effects
function renderBackgroundEffects() {
  return `
    <div class="grid-bg"></div>
    <div class="orb orb-1"></div>
    <div class="orb orb-2"></div>
    <div class="orb orb-3"></div>
  `;
}

// Initialize reveal animations
function initRevealAnimations() {
  const reveals = document.querySelectorAll('.reveal');

  const observer = new IntersectionObserver((entries) => {
    entries.forEach(entry => {
      if (entry.isIntersecting) {
        entry.target.classList.add('visible');
      }
    });
  }, {
    threshold: 0.1,
    rootMargin: '0px 0px -50px 0px'
  });

  reveals.forEach(el => observer.observe(el));
}

// Initialize mobile menu
function initMobileMenu() {
  const toggle = document.querySelector('.nav-toggle');
  const menu = document.querySelector('.nav-menu');

  if (toggle && menu) {
    toggle.addEventListener('click', () => {
      menu.classList.toggle('active');
      toggle.classList.toggle('active');
    });
  }
}

// Smooth scroll to anchors
function initSmoothScroll() {
  document.querySelectorAll('a[href^="#"]').forEach(anchor => {
    anchor.addEventListener('click', function(e) {
      const target = document.querySelector(this.getAttribute('href'));
      if (target) {
        e.preventDefault();
        target.scrollIntoView({ behavior: 'smooth', block: 'start' });
      }
    });
  });
}

// Initialize all components
function initComponents() {
  initRevealAnimations();
  initMobileMenu();
  initSmoothScroll();
}

// Auto-init on DOM ready
document.addEventListener('DOMContentLoaded', initComponents);

// Export for module usage
if (typeof module !== 'undefined' && module.exports) {
  module.exports = {
    renderNavigation,
    renderFooter,
    renderProviderLogos,
    renderBackgroundEffects,
    initComponents
  };
}
