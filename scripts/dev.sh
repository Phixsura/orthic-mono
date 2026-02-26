#!/bin/bash
#
# Orthic - Quick Local Development
#
# Starts infrastructure (postgres + redis) in Docker, then runs the specified
# service natively via cargo for the fastest development loop.
#
# Usage:
#   ./scripts/dev.sh                 # Start infra + gateway (default)
#   ./scripts/dev.sh gateway         # Start infra + gateway
#   ./scripts/dev.sh console         # Start infra + console
#   ./scripts/dev.sh user            # Start infra + user-http
#   ./scripts/dev.sh dashboard       # Start infra + dashboard (vite dev)
#   ./scripts/dev.sh all             # Start infra + all services (docker compose)
#   ./scripts/dev.sh infra           # Start only postgres + redis
#   ./scripts/dev.sh down            # Stop all containers
#
# Environment:
#   RELEASE=1    Build/run in release mode
#   LOG=debug    Set log level (default: debug)
#

set -e

# Colors
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m'

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(dirname "$SCRIPT_DIR")"

cd "$PROJECT_ROOT"

SERVICE="${1:-gateway}"
LOG_LEVEL="${LOG:-debug}"
RELEASE_FLAG=""
if [[ "${RELEASE}" == "1" ]]; then
    RELEASE_FLAG="--release"
fi

log_info()  { echo -e "${BLUE}[dev]${NC} $1"; }
log_ok()    { echo -e "${GREEN}[dev]${NC} $1"; }
log_warn()  { echo -e "${YELLOW}[dev]${NC} $1"; }
log_error() { echo -e "${RED}[dev]${NC} $1"; }

# Start infrastructure containers
start_infra() {
    log_info "Starting postgres + redis..."
    docker compose up -d postgres redis
    log_info "Waiting for postgres..."
    until docker compose exec -T postgres pg_isready -U orthic -d orthic &>/dev/null; do
        sleep 1
    done
    log_ok "Infrastructure ready"
}

# Run database migrations
run_migrate() {
    log_info "Running database migrations..."
    DATABASE_URL="postgres://orthic:orthic123@localhost:5432/orthic" \
        cargo run -p orthic-storage --bin orthic-migrate $RELEASE_FLAG 2>&1 || {
        log_warn "Migration binary not found or failed, skipping..."
    }
}

# Export common environment variables
export_env() {
    export RUST_LOG="${LOG_LEVEL}"
    export ORTHIC_DATABASE__URL="postgres://orthic:orthic123@localhost:5432/orthic"
    export ORTHIC_REDIS__URL="redis://localhost:6379"
    export ORTHIC_ENCRYPTION__ENABLED="true"
    export ORTHIC_ENCRYPTION__DEK_STRATEGY="single"
    export ORTHIC_ENCRYPTION__MASTER_KEY_SOURCE="config"
    export ORTHIC_ENCRYPTION__MASTER_KEY="bG9jYWxkZXZlbG9wbWVudG9ubHlrZXkxMjM0NTY3ODk="
    export DATABASE_URL="postgres://orthic:orthic123@localhost:5432/orthic"
    export REDIS_URL="redis://localhost:6379"
    export JWT_SECRET="orthic-dev-jwt-secret-change-in-production-32!"
    export JWT_ISSUER="orthic"
    export JWT_AUDIENCE="orthic"
}

case "$SERVICE" in
    down)
        log_info "Stopping all containers..."
        docker compose down
        log_ok "All containers stopped"
        exit 0
        ;;
    infra)
        start_infra
        run_migrate
        log_ok "Infrastructure running. Postgres: localhost:5432, Redis: localhost:6379"
        exit 0
        ;;
    all)
        log_info "Starting full stack via docker compose..."
        docker compose up -d
        log_ok "Full stack started. Gateway: :8080, User: :3100, Console: :3200, Dashboard: :3300"
        exit 0
        ;;
    gateway)
        start_infra
        run_migrate
        export_env
        export ORTHIC_SERVER__HOST="0.0.0.0"
        export ORTHIC_SERVER__PORT="8080"
        export ORTHIC_METRICS__ENABLED="true"
        export ORTHIC_METRICS__PORT="9091"
        log_ok "Starting gateway on :8080..."
        exec cargo run -p orthic-gateway $RELEASE_FLAG
        ;;
    console)
        start_infra
        run_migrate
        export_env
        export SERVER_PORT="3200"
        export CORS_ORIGINS="http://localhost:3300,http://localhost:3200"
        export ENCRYPTION_KEY="bG9jYWxkZXZlbG9wbWVudG9ubHlrZXkxMjM0NTY3ODk="
        log_ok "Starting console on :3200..."
        exec cargo run -p orthic-console $RELEASE_FLAG
        ;;
    user)
        start_infra
        run_migrate
        export_env
        export SERVER_PORT="3100"
        log_ok "Starting user-http on :3100..."
        exec cargo run -p orthic-user --bin orthic-user-http $RELEASE_FLAG
        ;;
    dashboard)
        log_info "Starting dashboard dev server..."
        cd apps/orthic-dashboard
        if [[ ! -d node_modules ]]; then
            log_info "Installing dependencies..."
            pnpm install
        fi
        log_ok "Starting dashboard on :3300..."
        exec pnpm run dev
        ;;
    *)
        log_error "Unknown service: $SERVICE"
        echo ""
        echo "Usage: $0 [gateway|console|user|dashboard|all|infra|down]"
        exit 1
        ;;
esac
