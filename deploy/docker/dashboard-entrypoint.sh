#!/bin/sh
# Runtime configuration script for orthic-dashboard
# This script runs before nginx starts and generates config.js from environment variables

set -e

# Default values — browser-accessible URLs (not Docker-internal)
USER_API_URL="${USER_API_URL:-http://localhost:3200/api/iam}"
CONSOLE_API_URL="${CONSOLE_API_URL:-http://localhost:3200/api/admin}"
GATEWAY_API_URL="${GATEWAY_API_URL:-http://localhost:8080/v1}"

# Generate runtime config.js
cat > /usr/share/nginx/html/config.js << EOF
// Runtime configuration - generated at container startup
window.__CONFIG__ = {
  USER_API_URL: '${USER_API_URL}',
  CONSOLE_API_URL: '${CONSOLE_API_URL}',
  GATEWAY_API_URL: '${GATEWAY_API_URL}',
};
EOF

echo "Generated config.js with:"
echo "  USER_API_URL: ${USER_API_URL}"
echo "  CONSOLE_API_URL: ${CONSOLE_API_URL}"
echo "  GATEWAY_API_URL: ${GATEWAY_API_URL}"
