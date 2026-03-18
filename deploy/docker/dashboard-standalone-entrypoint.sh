#!/bin/sh
# Runtime configuration for orthic-dashboard (standalone mode)
# Both IAM and Admin API are served by the same console instance via nginx proxy

set -e

cat > /usr/share/nginx/html/config.js << EOF
// Runtime configuration - standalone mode (generated at container startup)
window.__CONFIG__ = {
  USER_API_URL: '/api/iam',
  CONSOLE_API_URL: '/api/admin',
};
EOF

echo "Generated config.js (standalone mode)"
echo "  USER_API_URL: /api/iam -> console:3200"
echo "  CONSOLE_API_URL: /api/admin -> console:3200"
