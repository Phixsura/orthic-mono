.PHONY: all build release test check fmt lint clean run-gateway docker help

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
	@echo "✓ All CI checks passed!"

## Run pre-push checks (fast subset)
pre-push: fmt-check lint check
	@echo "✓ Pre-push checks passed!"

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
# Docker
# =============================================================================

## Build Docker image for Orthic Gateway
docker-gateway:
	docker build -f deploy/docker/Dockerfile.gateway -t orthic/gateway:latest .

## Run Docker compose
docker-up:
	docker-compose -f deploy/docker/docker-compose.yml up -d

## Stop Docker compose
docker-down:
	docker-compose -f deploy/docker/docker-compose.yml down

## View Docker logs
docker-logs:
	docker-compose -f deploy/docker/docker-compose.yml logs -f

# =============================================================================
# Development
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
	@echo "Targets:"
	@grep -E '^## ' $(MAKEFILE_LIST) | sed 's/## /  /'
	@echo ""
	@echo "Examples:"
	@echo "  make build          Build all crates"
	@echo "  make test           Run all tests"
	@echo "  make run-gateway    Run Orthic Gateway"
	@echo "  make docker-up      Start Docker containers"
