#!/bin/bash
#
# Orthic Platform - Local Kubernetes Deployment
#
# Deploys Orthic to any local Kubernetes cluster using Helm.
# Supports: minikube, kind, docker-desktop, k3s, orbstack, or any K8s context.
#
# Usage: ./scripts/deploy-local.sh [options]
#
# Options:
#   --context NAME    Use specific kubectl context (auto-detect if omitted)
#   --values FILE     Additional values file (default: values-local.yaml)
#   --skip-build      Skip Docker image building
#   --with-dashboard  Build and deploy the frontend dashboard
#   --with-ingress    Deploy with unified Ingress (requires nginx-ingress)
#   --clean           Clean up existing deployment before installing
#   --uninstall       Uninstall the deployment and clean up
#   -h, --help        Show this help message
#

set -e

# Colors
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m'

# Configuration
NAMESPACE="orthic"
RELEASE_NAME="orthic"
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(dirname "$SCRIPT_DIR")"
HELM_DIR="$PROJECT_ROOT/deploy/helm/orthic"
VALUES_FILE="$HELM_DIR/values-local.yaml"

# Options
K8S_CONTEXT=""
SKIP_BUILD=false
WITH_DASHBOARD=false
WITH_INGRESS=false
CLEAN=false
UNINSTALL=false

# Parse arguments
while [[ $# -gt 0 ]]; do
    case $1 in
        --context)      K8S_CONTEXT="$2"; shift 2 ;;
        --values)       VALUES_FILE="$2"; shift 2 ;;
        --skip-build)   SKIP_BUILD=true; shift ;;
        --with-dashboard) WITH_DASHBOARD=true; shift ;;
        --with-ingress) WITH_INGRESS=true; shift ;;
        --clean)        CLEAN=true; shift ;;
        --uninstall)    UNINSTALL=true; shift ;;
        -h|--help)      head -18 "$0" | tail -15; exit 0 ;;
        *)              echo -e "${RED}Unknown option: $1${NC}"; exit 1 ;;
    esac
done

log_info()  { echo -e "${BLUE}[INFO]${NC} $1"; }
log_ok()    { echo -e "${GREEN}[OK]${NC} $1"; }
log_warn()  { echo -e "${YELLOW}[WARN]${NC} $1"; }
log_error() { echo -e "${RED}[ERROR]${NC} $1"; }

# Check required tools
check_deps() {
    local missing=()
    command -v docker &>/dev/null || missing+=(docker)
    command -v kubectl &>/dev/null || missing+=(kubectl)
    command -v helm &>/dev/null || missing+=(helm)

    if [[ ${#missing[@]} -gt 0 ]]; then
        log_error "Missing required tools: ${missing[*]}"
        echo "Install with:"
        echo "  brew install ${missing[*]}    # macOS"
        echo "  or see: https://kubernetes.io/docs/tasks/tools/"
        exit 1
    fi
}

# Detect Kubernetes provider from context
detect_k8s_provider() {
    local context
    if [[ -n "$K8S_CONTEXT" ]]; then
        kubectl config use-context "$K8S_CONTEXT" &>/dev/null || {
            log_error "Context '$K8S_CONTEXT' not found"
            echo "Available contexts:"
            kubectl config get-contexts -o name
            exit 1
        }
        context="$K8S_CONTEXT"
    else
        context=$(kubectl config current-context 2>/dev/null || echo "")
    fi

    if [[ -z "$context" ]]; then
        log_error "No Kubernetes context available."
        echo "Set up a local cluster:"
        echo "  minikube start"
        echo "  kind create cluster"
        echo "  or enable K8s in Docker Desktop"
        exit 1
    fi

    # Detect provider
    case "$context" in
        *minikube*)       K8S_PROVIDER="minikube" ;;
        *kind*)           K8S_PROVIDER="kind" ;;
        *docker-desktop*) K8S_PROVIDER="docker-desktop" ;;
        *orbstack*)       K8S_PROVIDER="orbstack" ;;
        *k3s*|*k3d*)      K8S_PROVIDER="k3s" ;;
        *)                K8S_PROVIDER="generic" ;;
    esac

    log_info "Kubernetes: context=$context provider=$K8S_PROVIDER"
}

# Load images into the K8s cluster
load_images() {
    local images=("orthic/gateway" "orthic/user" "orthic/console" "orthic/migrate" "orthic/decryption-sidecar")
    if [[ "$WITH_DASHBOARD" == true ]]; then
        images+=("orthic/dashboard")
    fi

    case "$K8S_PROVIDER" in
        minikube)
            log_info "Loading images to minikube..."
            for img in "${images[@]}"; do
                minikube image load "$img:latest"
            done
            ;;
        kind)
            log_info "Loading images to kind..."
            for img in "${images[@]}"; do
                kind load docker-image "$img:latest"
            done
            ;;
        docker-desktop|orbstack)
            # These providers share the Docker daemon
            log_ok "Provider shares Docker daemon — no image loading needed"
            ;;
        *)
            log_warn "Unknown provider '$K8S_PROVIDER' — ensure images are accessible"
            ;;
    esac
}

# Build Docker images
build_images() {
    if [[ "$SKIP_BUILD" == true ]]; then
        log_info "Skipping image build"
        return
    fi

    log_info "Building Docker images..."
    cd "$PROJECT_ROOT"

    local targets=(
        "deploy/docker/Dockerfile.gateway:orthic/gateway"
        "deploy/docker/Dockerfile.user:orthic/user"
        "deploy/docker/Dockerfile.console:orthic/console"
        "deploy/docker/Dockerfile.migrate:orthic/migrate"
        "deploy/docker/Dockerfile.sidecar:orthic/decryption-sidecar"
    )
    if [[ "$WITH_DASHBOARD" == true ]]; then
        targets+=("deploy/docker/Dockerfile.dashboard:orthic/dashboard")
    fi

    for target in "${targets[@]}"; do
        local dockerfile="${target%%:*}"
        local image="${target##*:}"
        log_info "Building $image..."
        docker build -f "$dockerfile" -t "$image:latest" . || {
            log_error "Failed to build $image"
            exit 1
        }
    done

    log_ok "All images built"
}

# Deploy with Helm
deploy_helm() {
    log_info "Deploying via Helm..."
    cd "$PROJECT_ROOT"

    kubectl create namespace "$NAMESPACE" 2>/dev/null || true

    # Delete existing migration job (immutable)
    kubectl delete job "${RELEASE_NAME}-migration" -n "$NAMESPACE" 2>/dev/null || true

    # Update Helm dependencies
    helm dependency update "$HELM_DIR"

    # Determine pull policy
    local pull_policy="IfNotPresent"
    if [[ "$K8S_PROVIDER" == "minikube" ]]; then
        pull_policy="Never"
    fi

    # Build helm args
    local helm_args=(
        --namespace "$NAMESPACE"
        -f "$VALUES_FILE"
        --set gateway.image.pullPolicy="$pull_policy"
        --set gateway.sidecar.image.pullPolicy="$pull_policy"
        --set user.http.image.pullPolicy="$pull_policy"
        --set user.grpc.image.pullPolicy="$pull_policy"
        --set console.image.pullPolicy="$pull_policy"
        --set migration.image.pullPolicy="$pull_policy"
    )

    if [[ "$WITH_DASHBOARD" == true ]]; then
        helm_args+=(--set dashboard.enabled=true --set dashboard.image.pullPolicy="$pull_policy")
    fi

    if [[ "$WITH_INGRESS" == true ]]; then
        helm_args+=(--set ingress.enabled=true --set ingress.className=nginx --set ingress.host=api.orthic.local)
    fi

    helm upgrade --install "$RELEASE_NAME" "$HELM_DIR" "${helm_args[@]}"
    log_ok "Helm deployment completed"
}

# Wait for pods
wait_for_pods() {
    log_info "Waiting for pods..."
    local max=60
    local i=0
    while [[ $i -lt $max ]]; do
        local total ready
        total=$(kubectl get pods -n "$NAMESPACE" --no-headers 2>/dev/null | grep -cv "Terminating\|Completed\|Error" || echo 0)
        ready=$(kubectl get pods -n "$NAMESPACE" --no-headers 2>/dev/null | grep -v "Terminating\|Completed\|Error" | grep -c "1/1\|2/2" || echo 0)

        if [[ "$ready" -ge 5 ]]; then
            echo ""
            log_ok "All pods ready ($ready/$total)"
            return 0
        fi
        echo -ne "\r${BLUE}[INFO]${NC} Pods: $ready/$total ready ($((i+1))/$max)"
        sleep 5
        ((i++))
    done
    echo ""
    log_warn "Some pods may not be ready"
    kubectl get pods -n "$NAMESPACE"
}

# Cleanup
cleanup() {
    log_info "Cleaning up..."
    helm uninstall "$RELEASE_NAME" -n "$NAMESPACE" 2>/dev/null || true

    if [[ "$UNINSTALL" == true ]]; then
        kubectl delete pvc --all -n "$NAMESPACE" 2>/dev/null || true
        kubectl delete namespace "$NAMESPACE" 2>/dev/null || true
        log_ok "Cleanup completed"
        exit 0
    fi
}

# Print access info
print_info() {
    echo ""
    echo -e "${GREEN}========================================${NC}"
    echo -e "${GREEN}  Orthic Platform Deployed              ${NC}"
    echo -e "${GREEN}========================================${NC}"
    echo ""

    echo -e "${BLUE}Pods:${NC}"
    kubectl get pods -n "$NAMESPACE" --no-headers | grep -v "Completed\|Error" | while read -r line; do
        echo "  $(echo "$line" | awk '{printf "%-45s %s (%s)\n", $1, $3, $2}')"
    done
    echo ""

    echo -e "${BLUE}Access via port-forward:${NC}"
    echo "  kubectl port-forward -n $NAMESPACE svc/orthic-gateway 8080:8080"
    echo "  kubectl port-forward -n $NAMESPACE svc/orthic-user-http 3100:3100"
    echo "  kubectl port-forward -n $NAMESPACE svc/orthic-console 3200:3200"
    echo ""

    echo -e "${BLUE}Quick test:${NC}"
    echo "  curl http://localhost:8080/health"
    echo ""

    echo -e "${YELLOW}Tips:${NC}"
    echo "  kubectl logs -n $NAMESPACE -l app.kubernetes.io/component=gateway -f"
    echo "  $0 --uninstall    # Remove deployment"
    echo ""
}

# Main
main() {
    echo -e "${BLUE}Orthic Local K8s Deployment${NC}"
    echo ""

    if [[ "$UNINSTALL" == true ]]; then cleanup; exit 0; fi
    if [[ "$CLEAN" == true ]]; then cleanup; fi

    check_deps
    detect_k8s_provider
    build_images
    load_images
    deploy_helm
    wait_for_pods
    print_info
}

main
