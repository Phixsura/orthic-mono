.PHONY: all build release test check fmt lint clean help
.PHONY: dev dev-infra dev-gateway dev-console dev-user dev-dashboard dev-full dev-down
.PHONY: docker-build docker-up docker-down docker-logs
.PHONY: k8s-install k8s-install-gateway k8s-install-console k8s-preview k8s-uninstall

# Default target
all: check build test

# =============================================================================
# Build
# =============================================================================

## Build all crates in debug mode
build:
	cargo build

## Build all crates in release mode
release:
	cargo build --release

## Build specific crate
build-%:
	cargo build -p $*

# =============================================================================
# Test
# =============================================================================

## Run all tests
test:
	cargo test

## Run tests with output
test-verbose:
	cargo test -- --nocapture

## Run tests for specific crate
test-%:
	cargo test -p $*

## Run integration tests
test-integration:
	cargo test --test '*' -- --ignored

# =============================================================================
# Code Quality
# =============================================================================

## Type check without building
check:
	cargo check

## Format code
fmt:
	cargo fmt

## Check formatting
fmt-check:
	cargo fmt -- --check

## Run clippy lints
lint:
	cargo clippy -- -D warnings

## Run clippy with fixes
lint-fix:
	cargo clippy --fix --allow-dirty

## Run all checks (format, lint, test)
ci: fmt-check lint test

## Run full CI checks locally (mirrors GitHub Actions)
ci-full: fmt-check lint check test doc
	@echo "All CI checks passed!"

## Run pre-push checks (fast subset)
pre-push: fmt-check lint check
	@echo "Pre-push checks passed!"

# =============================================================================
# Run
# =============================================================================

## Run Orthic Gateway
run-gateway:
	cargo run -p orthic-gateway

## Run Orthic Gateway in release mode
run-gateway-release:
	cargo run --release -p orthic-gateway

## Run with specific config
run-gateway-config:
	ORTHIC__ENV=production cargo run -p orthic-gateway

# =============================================================================
# Local Development (Docker Compose)
# =============================================================================

## Start full stack (all services)
dev:
	docker compose up -d

## Start only postgres + redis
dev-infra:
	docker compose up -d postgres redis

## Start infra + gateway natively (fastest dev loop)
dev-gateway:
	./scripts/dev.sh gateway

## Start infra + console natively
dev-console:
	./scripts/dev.sh console

## Start infra + user-http natively
dev-user:
	./scripts/dev.sh user

## Start dashboard dev server
dev-dashboard:
	./scripts/dev.sh dashboard

## Start backend services in Docker + frontend via Vite hot-reload
dev-full:
	docker compose up -d postgres redis migrate gateway user-http user-grpc console
	@echo "Waiting for backend services..."
	@sleep 5
	@echo "Backend ready. Gateway: :8080, User: :3100, Console: :3200"
	@echo "Starting dashboard with hot-reload on :3300..."
	cd apps/orthic-dashboard && pnpm install --frozen-lockfile 2>/dev/null; pnpm run dev

## Stop all dev containers
dev-down:
	docker compose down

## View dev logs
dev-logs:
	docker compose logs -f

# =============================================================================
# Docker Images
# =============================================================================

## Build all Docker images
docker-build:
	docker build -f deploy/docker/Dockerfile.gateway -t orthic/gateway:latest .
	docker build -f deploy/docker/Dockerfile.user -t orthic/user:latest .
	docker build -f deploy/docker/Dockerfile.console -t orthic/console:latest .
	docker build -f deploy/docker/Dockerfile.migrate -t orthic/migrate:latest .
	docker build -f deploy/docker/Dockerfile.sidecar -t orthic/decryption-sidecar:latest .

## Build specific Docker image (gateway, user, console, migrate, sidecar, dashboard)
docker-build-gateway:
	docker build -f deploy/docker/Dockerfile.gateway -t orthic/gateway:latest .
docker-build-user:
	docker build -f deploy/docker/Dockerfile.user -t orthic/user:latest .
docker-build-console:
	docker build -f deploy/docker/Dockerfile.console -t orthic/console:latest .
docker-build-migrate:
	docker build -f deploy/docker/Dockerfile.migrate -t orthic/migrate:latest .
docker-build-sidecar:
	docker build -f deploy/docker/Dockerfile.sidecar -t orthic/decryption-sidecar:latest .
docker-build-dashboard:
	docker build -f deploy/docker/Dockerfile.dashboard -t orthic/dashboard:latest .

## Start full stack via Docker Compose
docker-up:
	docker compose up -d

## Stop Docker Compose
docker-down:
	docker compose down

## View Docker Compose logs
docker-logs:
	docker compose logs -f

# =============================================================================
# Kubernetes (Helm)
# =============================================================================

HELM_DIR := deploy/helm/orthic
NAMESPACE := orthic

## Deploy full stack to local K8s
k8s-install:
	helm dependency update $(HELM_DIR)
	helm upgrade --install orthic $(HELM_DIR) -f $(HELM_DIR)/values-local.yaml --namespace $(NAMESPACE) --create-namespace

## Deploy gateway only to K8s
k8s-install-gateway:
	helm dependency update $(HELM_DIR)
	helm upgrade --install orthic $(HELM_DIR) -f $(HELM_DIR)/values-gateway-only.yaml --namespace $(NAMESPACE) --create-namespace --set secrets.jwt.value=dev --set secrets.encryption.masterKey=dev --set postgresql.auth.postgresPassword=postgres123 --set postgresql.auth.password=orthic123

## Deploy console only to K8s
k8s-install-console:
	helm dependency update $(HELM_DIR)
	helm upgrade --install orthic $(HELM_DIR) -f $(HELM_DIR)/values-console-only.yaml --namespace $(NAMESPACE) --create-namespace --set secrets.jwt.value=dev --set secrets.encryption.masterKey=dev --set postgresql.auth.postgresPassword=postgres123 --set postgresql.auth.password=orthic123

## Deploy preview environment (usage: make k8s-preview PR=123)
k8s-preview:
	helm dependency update $(HELM_DIR)
	helm upgrade --install preview-pr-$(PR) $(HELM_DIR) -f $(HELM_DIR)/values-preview.yaml --namespace preview-pr-$(PR) --create-namespace --set ingress.host=pr-$(PR).preview.orthic.local --set secrets.jwt.value=dev --set secrets.encryption.masterKey=dev

## Uninstall from K8s
k8s-uninstall:
	helm uninstall orthic --namespace $(NAMESPACE) 2>/dev/null || true

## Full local K8s deployment (build images + helm install)
k8s-deploy: docker-build
	./scripts/deploy-local.sh --skip-build

# =============================================================================
# Development Utilities
# =============================================================================

## Watch and rebuild on changes
watch:
	cargo watch -x check -x test

## Generate documentation
doc:
	cargo doc --no-deps --open

## Clean build artifacts
clean:
	cargo clean

## Update dependencies
update:
	cargo update

## Check for outdated dependencies
outdated:
	cargo outdated

## Security audit
audit:
	cargo audit

# =============================================================================
# Benchmarks
# =============================================================================

## Run benchmarks
bench:
	cargo bench

## Run specific benchmark
bench-%:
	cargo bench --bench $*

# =============================================================================
# Release
# =============================================================================

## Create release build and strip symbols
dist: release
	strip target/release/orthic-gateway

## Package release artifacts
package: dist
	mkdir -p dist
	cp target/release/orthic-gateway dist/
	tar -czvf dist/orthic-$(shell git describe --tags --always).tar.gz -C dist orthic-gateway

# =============================================================================
# Python SDK
# =============================================================================

## Install Python SDK in dev mode
py-install:
	cd python/orthic && pip install -e .

## Run Python tests
py-test:
	cd python/orthic && pytest

## Build Python wheel
py-build:
	cd python/orthic && python -m build

# =============================================================================
# Help
# =============================================================================

## Show this help
help:
	@echo "Orthic Makefile"
	@echo ""
	@echo "Usage: make [target]"
	@echo ""
	@echo "Local Development:"
	@echo "  dev                Start full stack (docker compose)"
	@echo "  dev-infra          Start only postgres + redis"
	@echo "  dev-gateway        Start infra + gateway natively"
	@echo "  dev-console        Start infra + console natively"
	@echo "  dev-dashboard      Start dashboard dev server"
	@echo "  dev-full           Backend in Docker + frontend hot-reload"
	@echo "  dev-down           Stop all containers"
	@echo ""
	@echo "Docker:"
	@echo "  docker-build       Build all Docker images"
	@echo "  docker-up          Start full stack (docker compose)"
	@echo "  docker-down        Stop Docker compose"
	@echo ""
	@echo "Kubernetes:"
	@echo "  k8s-install        Deploy full stack to local K8s"
	@echo "  k8s-install-gateway Deploy gateway only"
	@echo "  k8s-install-console Deploy console only"
	@echo "  k8s-preview PR=123 Deploy preview environment"
	@echo "  k8s-uninstall      Remove deployment"
	@echo ""
	@echo "Build & Test:"
	@echo "  build              Build all crates (debug)"
	@echo "  release            Build all crates (release)"
	@echo "  test               Run all tests"
	@echo "  ci                 Run format, lint, test"
	@echo "  ci-full            Full CI checks locally"
	@echo ""
