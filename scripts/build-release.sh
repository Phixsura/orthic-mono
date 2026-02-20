#!/usr/bin/env bash
# =============================================================================
# Orthic Cross-Platform Release Build Script
# =============================================================================
#
# Usage:
#   ./scripts/build-release.sh [target] [options]
#
# Targets:
#   all                    Build for all supported platforms
#   linux                  Build for Linux (x86_64 + aarch64, glibc)
#   linux-musl             Build for Linux (x86_64 + aarch64, musl/static)
#   macos                  Build for macOS (x86_64 + aarch64)
#   windows                Build for Windows (x86_64)
#   x86_64-unknown-linux-gnu    Specific target
#   aarch64-unknown-linux-gnu   Specific target
#   ...
#
# Options:
#   --use-cross            Use cross-rs for cross-compilation (recommended)
#   --use-zig              Use zig as cross-compiler
#   --package <name>       Build specific package only
#   --output-dir <dir>     Output directory (default: target/release-dist)
#
# Examples:
#   ./scripts/build-release.sh linux --use-cross
#   ./scripts/build-release.sh all --use-cross
#   ./scripts/build-release.sh x86_64-unknown-linux-musl --package decryption-sidecar
#
# =============================================================================

set -euo pipefail

# Colors for output
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m' # No Color

# Configuration
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(dirname "$SCRIPT_DIR")"
OUTPUT_DIR="${PROJECT_ROOT}/target/release-dist"
VERSION="${VERSION:-$(git describe --tags --always --dirty 2>/dev/null || echo "dev")}"

# Supported targets
LINUX_GNU_TARGETS=(
    "x86_64-unknown-linux-gnu"
    "aarch64-unknown-linux-gnu"
)

LINUX_MUSL_TARGETS=(
    "x86_64-unknown-linux-musl"
    "aarch64-unknown-linux-musl"
)

MACOS_TARGETS=(
    "x86_64-apple-darwin"
    "aarch64-apple-darwin"
)

WINDOWS_TARGETS=(
    "x86_64-pc-windows-gnu"
)

# All binaries to build
BINARIES=(
    "orthic-gateway"
    "orthic-user-http"
    "orthic-user-grpc"
    "orthic-console"
    "orthic-migrate"
    "decryption-sidecar"
)

# =============================================================================
# Helper Functions
# =============================================================================

log_info() {
    echo -e "${BLUE}[INFO]${NC} $1"
}

log_success() {
    echo -e "${GREEN}[SUCCESS]${NC} $1"
}

log_warn() {
    echo -e "${YELLOW}[WARN]${NC} $1"
}

log_error() {
    echo -e "${RED}[ERROR]${NC} $1"
}

check_command() {
    if ! command -v "$1" &> /dev/null; then
        log_error "Required command not found: $1"
        return 1
    fi
}

install_rust_target() {
    local target="$1"
    if ! rustup target list --installed | grep -q "$target"; then
        log_info "Installing Rust target: $target"
        rustup target add "$target"
    fi
}

# =============================================================================
# Build Functions
# =============================================================================

build_with_cargo() {
    local target="$1"
    local package="${2:-}"

    install_rust_target "$target"

    local cargo_args=(
        "build"
        "--release"
        "--target" "$target"
    )

    if [[ -n "$package" ]]; then
        cargo_args+=("--package" "$package")
    fi

    log_info "Building for $target with cargo..."
    cargo "${cargo_args[@]}"
}

build_with_cross() {
    local target="$1"
    local package="${2:-}"

    check_command "cross" || {
        log_warn "cross not found, installing..."
        cargo install cross --git https://github.com/cross-rs/cross
    }

    local cross_args=(
        "build"
        "--release"
        "--target" "$target"
    )

    if [[ -n "$package" ]]; then
        cross_args+=("--package" "$package")
    fi

    log_info "Building for $target with cross..."
    cross "${cross_args[@]}"
}

build_with_zig() {
    local target="$1"
    local package="${2:-}"

    check_command "zig" || {
        log_error "zig not found. Install from https://ziglang.org/download/"
        exit 1
    }

    # Convert Rust target to zig target
    local zig_target
    case "$target" in
        x86_64-unknown-linux-gnu)   zig_target="x86_64-linux-gnu" ;;
        aarch64-unknown-linux-gnu)  zig_target="aarch64-linux-gnu" ;;
        x86_64-unknown-linux-musl)  zig_target="x86_64-linux-musl" ;;
        aarch64-unknown-linux-musl) zig_target="aarch64-linux-musl" ;;
        *)
            log_error "Unsupported target for zig: $target"
            exit 1
            ;;
    esac

    install_rust_target "$target"

    # Set up zig as linker
    export CC="zig cc -target $zig_target"
    export CXX="zig c++ -target $zig_target"
    export AR="zig ar"
    export CARGO_TARGET_$(echo "$target" | tr '[:lower:]-' '[:upper:]_')_LINKER="zig cc -target $zig_target"

    local cargo_args=(
        "build"
        "--release"
        "--target" "$target"
    )

    if [[ -n "$package" ]]; then
        cargo_args+=("--package" "$package")
    fi

    log_info "Building for $target with zig..."
    cargo "${cargo_args[@]}"
}

copy_artifacts() {
    local target="$1"
    local target_dir="${PROJECT_ROOT}/target/${target}/release"
    local output_target_dir="${OUTPUT_DIR}/${target}"

    mkdir -p "$output_target_dir"

    for binary in "${BINARIES[@]}"; do
        local src="${target_dir}/${binary}"
        local dest="${output_target_dir}/${binary}"

        # Windows binaries have .exe extension
        if [[ "$target" == *windows* ]]; then
            src="${src}.exe"
            dest="${dest}.exe"
        fi

        if [[ -f "$src" ]]; then
            cp "$src" "$dest"
            log_success "Copied $binary -> ${output_target_dir}/"
        fi
    done

    # Create archive
    local archive_name="orthic-${VERSION}-${target}"
    (
        cd "$OUTPUT_DIR"
        if [[ "$target" == *windows* ]]; then
            zip -r "${archive_name}.zip" "$target"
        else
            tar -czvf "${archive_name}.tar.gz" "$target"
        fi
    )
    log_success "Created archive: ${archive_name}.tar.gz"
}

build_target() {
    local target="$1"
    local package="${2:-}"
    local build_method="${BUILD_METHOD:-cargo}"

    log_info "============================================"
    log_info "Building target: $target"
    log_info "============================================"

    case "$build_method" in
        cross)  build_with_cross "$target" "$package" ;;
        zig)    build_with_zig "$target" "$package" ;;
        cargo)  build_with_cargo "$target" "$package" ;;
        *)
            log_error "Unknown build method: $build_method"
            exit 1
            ;;
    esac

    copy_artifacts "$target"
}

# =============================================================================
# Target Group Functions
# =============================================================================

build_linux() {
    for target in "${LINUX_GNU_TARGETS[@]}"; do
        build_target "$target" "$PACKAGE"
    done
}

build_linux_musl() {
    for target in "${LINUX_MUSL_TARGETS[@]}"; do
        build_target "$target" "$PACKAGE"
    done
}

build_macos() {
    for target in "${MACOS_TARGETS[@]}"; do
        build_target "$target" "$PACKAGE"
    done
}

build_windows() {
    for target in "${WINDOWS_TARGETS[@]}"; do
        build_target "$target" "$PACKAGE"
    done
}

build_all() {
    build_linux
    build_linux_musl
    build_macos
    build_windows
}

# =============================================================================
# Main
# =============================================================================

usage() {
    cat << EOF
Usage: $0 [target] [options]

Targets:
  all                    Build for all supported platforms
  linux                  Build for Linux (x86_64 + aarch64, glibc)
  linux-musl             Build for Linux (x86_64 + aarch64, musl/static)
  macos                  Build for macOS (x86_64 + aarch64)
  windows                Build for Windows (x86_64)
  <specific-target>      e.g., x86_64-unknown-linux-gnu

Options:
  --use-cross            Use cross-rs for cross-compilation (recommended)
  --use-zig              Use zig as cross-compiler
  --package <name>       Build specific package only
  --output-dir <dir>     Output directory (default: target/release-dist)
  --help                 Show this help message

Examples:
  $0 linux --use-cross
  $0 all --use-cross
  $0 x86_64-unknown-linux-musl --package decryption-sidecar

Supported Targets:
  Linux (glibc):
    - x86_64-unknown-linux-gnu     Most cloud servers
    - aarch64-unknown-linux-gnu    AWS Graviton, Huawei Kunpeng, Raspberry Pi

  Linux (musl/static):
    - x86_64-unknown-linux-musl    Alpine containers
    - aarch64-unknown-linux-musl   ARM64 Alpine

  macOS:
    - x86_64-apple-darwin          Intel Mac
    - aarch64-apple-darwin         Apple Silicon (M1/M2/M3)

  Windows:
    - x86_64-pc-windows-gnu        Windows Server

  Chinese Domestic Systems (use standard Linux targets):
    - 麒麟 Kylin V10: x86_64/aarch64-unknown-linux-gnu
    - 统信 UOS: x86_64/aarch64-unknown-linux-gnu
    - 华为 openEuler: x86_64/aarch64-unknown-linux-gnu

EOF
}

main() {
    cd "$PROJECT_ROOT"

    # Parse arguments
    local target=""
    BUILD_METHOD="cargo"
    PACKAGE=""

    while [[ $# -gt 0 ]]; do
        case "$1" in
            --use-cross)
                BUILD_METHOD="cross"
                shift
                ;;
            --use-zig)
                BUILD_METHOD="zig"
                shift
                ;;
            --package)
                PACKAGE="$2"
                shift 2
                ;;
            --output-dir)
                OUTPUT_DIR="$2"
                shift 2
                ;;
            --help|-h)
                usage
                exit 0
                ;;
            *)
                if [[ -z "$target" ]]; then
                    target="$1"
                else
                    log_error "Unknown argument: $1"
                    usage
                    exit 1
                fi
                shift
                ;;
        esac
    done

    if [[ -z "$target" ]]; then
        usage
        exit 1
    fi

    # Create output directory
    mkdir -p "$OUTPUT_DIR"

    log_info "============================================"
    log_info "Orthic Release Build"
    log_info "============================================"
    log_info "Version: $VERSION"
    log_info "Build method: $BUILD_METHOD"
    log_info "Output directory: $OUTPUT_DIR"
    [[ -n "$PACKAGE" ]] && log_info "Package: $PACKAGE"
    log_info ""

    # Build based on target
    case "$target" in
        all)          build_all ;;
        linux)        build_linux ;;
        linux-musl)   build_linux_musl ;;
        macos)        build_macos ;;
        windows)      build_windows ;;
        *)
            # Assume it's a specific target triple
            build_target "$target" "$PACKAGE"
            ;;
    esac

    log_success "============================================"
    log_success "Build completed!"
    log_success "Artifacts available in: $OUTPUT_DIR"
    log_success "============================================"
}

main "$@"
