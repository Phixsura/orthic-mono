#!/bin/sh
# Runtime configuration script for orthic-dashboard
# This script runs before nginx starts and generates config.js from environment variables

set -e

# Default values - use the unified ingress paths
API_BASE_URL="${API_BASE_URL:-}"

# Generate runtime config.js
cat > /usr/share/nginx/html/config.js << EOF
// Runtime configuration - generated at container startup
window.__CONFIG__ = {
  API_BASE_URL: '${API_BASE_URL}',
};
EOF

echo "Generated config.js with:"
echo "  API_BASE_URL: ${API_BASE_URL}"
