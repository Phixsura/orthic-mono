#!/bin/bash
#
# Orthic Platform - Local Kubernetes Deployment Script
#
# This script automates the deployment of Orthic platform on a local Kubernetes cluster.
# Supports macOS (Intel/Apple Silicon) and Linux.
#
# Usage: ./scripts/deploy-local.sh [options]
#
# Options:
#   --skip-deps       Skip dependency installation
#   --skip-build      Skip Docker image building
#   --with-dashboard  Build and deploy the frontend dashboard
#   --with-ingress    Deploy with unified Ingress (requires nginx-ingress)
#   --clean           Clean up existing deployment before installing
#   --uninstall       Uninstall the deployment and clean up
#   -h, --help        Show this help message
#
# Unified Ingress Routes:
#   /v1/*        -> gateway (LLM API)
#   /api/iam/*   -> user-http (Identity & Access Management)
#   /api/admin/* -> console (Administration)
#   /health      -> gateway (health check)
#

set -e

# Colors for output
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m' # No Color

# Configuration
NAMESPACE="orthic"
RELEASE_NAME="orthic"
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(dirname "$SCRIPT_DIR")"
INGRESS_HOST="api.orthic.local"

# Default options
SKIP_DEPS=false
SKIP_BUILD=false
WITH_DASHBOARD=false
WITH_INGRESS=false
CLEAN=false
UNINSTALL=false

# Parse arguments
while [[ $# -gt 0 ]]; do
    case $1 in
        --skip-deps)
            SKIP_DEPS=true
            shift
            ;;
        --skip-build)
            SKIP_BUILD=true
            shift
            ;;
        --with-dashboard)
            WITH_DASHBOARD=true
            shift
            ;;
        --with-ingress)
            WITH_INGRESS=true
            shift
            ;;
        --clean)
            CLEAN=true
            shift
            ;;
        --uninstall)
            UNINSTALL=true
            shift
            ;;
        -h|--help)
            head -30 "$0" | tail -25
            exit 0
            ;;
        *)
            echo -e "${RED}Unknown option: $1${NC}"
            exit 1
            ;;
    esac
done

# Helper functions
log_info() {
    echo -e "${BLUE}[INFO]${NC} $1"
}

log_success() {
    echo -e "${GREEN}[OK]${NC} $1"
}

log_warn() {
    echo -e "${YELLOW}[WARN]${NC} $1"
}

log_error() {
    echo -e "${RED}[ERROR]${NC} $1"
}

check_command() {
    command -v "$1" &> /dev/null
}

detect_os() {
    case "$(uname -s)" in
        Darwin*)
            OS="macos"
            ARCH="$(uname -m)"
            ;;
        Linux*)
            OS="linux"
            ARCH="$(uname -m)"
            ;;
        *)
            log_error "Unsupported operating system: $(uname -s)"
            exit 1
            ;;
    esac
    log_info "Detected OS: $OS ($ARCH)"
}

# Install dependencies
install_homebrew() {
    if [[ "$OS" == "macos" ]] && ! check_command brew; then
        log_info "Installing Homebrew..."
        /bin/bash -c "$(curl -fsSL https://raw.githubusercontent.com/Homebrew/install/HEAD/install.sh)"

        # Add to PATH for Apple Silicon
        if [[ "$ARCH" == "arm64" ]]; then
            eval "$(/opt/homebrew/bin/brew shellenv)"
        fi
    fi
}

install_docker() {
    if check_command docker; then
        log_success "Docker is already installed"
        return
    fi

    log_info "Installing Docker..."

    if [[ "$OS" == "macos" ]]; then
        # Try OrbStack first (lighter weight)
        if ! check_command orb; then
            log_info "Installing OrbStack (lightweight Docker for macOS)..."
            brew install orbstack
        fi
        # Start OrbStack
        open -a OrbStack
        log_info "Waiting for OrbStack to start..."
        sleep 10
    elif [[ "$OS" == "linux" ]]; then
        # Install Docker on Linux
        curl -fsSL https://get.docker.com | sh
        sudo usermod -aG docker "$USER"
        sudo systemctl start docker
        sudo systemctl enable docker
        log_warn "You may need to log out and back in for Docker permissions to take effect"
    fi
}

install_minikube() {
    if check_command minikube; then
        log_success "minikube is already installed"
        return
    fi

    log_info "Installing minikube..."

    if [[ "$OS" == "macos" ]]; then
        brew install minikube
    elif [[ "$OS" == "linux" ]]; then
        curl -LO https://storage.googleapis.com/minikube/releases/latest/minikube-linux-amd64
        sudo install minikube-linux-amd64 /usr/local/bin/minikube
        rm minikube-linux-amd64
    fi
}

install_kubectl() {
    if check_command kubectl; then
        log_success "kubectl is already installed"
        return
    fi

    log_info "Installing kubectl..."

    if [[ "$OS" == "macos" ]]; then
        brew install kubectl
    elif [[ "$OS" == "linux" ]]; then
        curl -LO "https://dl.k8s.io/release/$(curl -L -s https://dl.k8s.io/release/stable.txt)/bin/linux/amd64/kubectl"
        sudo install kubectl /usr/local/bin/kubectl
        rm kubectl
    fi
}

install_helm() {
    if check_command helm; then
        log_success "Helm is already installed"
        return
    fi

    log_info "Installing Helm..."

    if [[ "$OS" == "macos" ]]; then
        brew install helm
    elif [[ "$OS" == "linux" ]]; then
        curl https://raw.githubusercontent.com/helm/helm/main/scripts/get-helm-3 | bash
    fi
}

install_dependencies() {
    if [[ "$SKIP_DEPS" == true ]]; then
        log_info "Skipping dependency installation"
        return
    fi

    log_info "Checking and installing dependencies..."

    detect_os

    if [[ "$OS" == "macos" ]]; then
        install_homebrew
    fi

    install_docker
    install_minikube
    install_kubectl
    install_helm

    log_success "All dependencies installed"
}

# Setup Kubernetes cluster (OrbStack on macOS, minikube on Linux)
setup_kubernetes() {
    log_info "Setting up Kubernetes cluster..."

    if [[ "$OS" == "macos" ]]; then
        # Use OrbStack's built-in Kubernetes on macOS
        if kubectl config get-contexts orbstack &> /dev/null; then
            kubectl config use-context orbstack
            log_success "Using OrbStack Kubernetes"
        else
            log_error "OrbStack Kubernetes not found. Please enable Kubernetes in OrbStack settings."
            exit 1
        fi
    else
        # Use minikube on Linux
        if minikube status &> /dev/null; then
            log_success "minikube is already running"
        else
            log_info "Starting minikube cluster..."
            minikube start --memory=4096 --cpus=2 --driver=docker
        fi
        kubectl config use-context minikube
        log_success "minikube cluster is ready"
    fi
}

# Install nginx ingress controller
install_ingress_controller() {
    if [[ "$WITH_INGRESS" != true ]]; then
        return
    fi

    log_info "Setting up nginx ingress controller..."

    # Check if already installed
    if kubectl get deployment -n ingress-nginx ingress-nginx-controller &> /dev/null; then
        log_success "nginx ingress controller already installed"
        return
    fi

    # Add helm repo
    helm repo add ingress-nginx https://kubernetes.github.io/ingress-nginx 2>/dev/null || true
    helm repo update

    # Install
    helm install ingress-nginx ingress-nginx/ingress-nginx \
        --namespace ingress-nginx \
        --create-namespace \
        --wait

    log_success "nginx ingress controller installed"

    # Wait for controller to be ready
    log_info "Waiting for ingress controller to be ready..."
    kubectl rollout status deployment -n ingress-nginx ingress-nginx-controller --timeout=120s
}

# Build Docker images
build_images() {
    if [[ "$SKIP_BUILD" == true ]]; then
        log_info "Skipping image build"
        return
    fi

    log_info "Building Docker images..."
    cd "$PROJECT_ROOT"

    # Create .dockerignore if not exists
    if [[ ! -f .dockerignore ]]; then
        cat > .dockerignore << 'EOF'
target/
.git/
.github/
*.md
*.log
.env*
.DS_Store
sdk/python/
docs/
apps/*/node_modules/
apps/*/dist/
EOF
    fi

    # Build gateway
    log_info "Building gateway image..."
    docker build -f deploy/docker/Dockerfile.gateway -t orthic/gateway:latest . || {
        log_error "Failed to build gateway image"
        exit 1
    }

    # Build user service
    log_info "Building user service image..."
    docker build -f deploy/docker/Dockerfile.user -t orthic/user:latest . || {
        log_error "Failed to build user image"
        exit 1
    }

    # Build console
    log_info "Building console image..."
    docker build -f deploy/docker/Dockerfile.console -t orthic/console:latest . || {
        log_error "Failed to build console image"
        exit 1
    }

    # Build migration
    log_info "Building migration image..."
    docker build -f deploy/docker/Dockerfile.migrate -t orthic/migrate:latest . || {
        log_error "Failed to build migrate image"
        exit 1
    }

    # Build decryption sidecar
    log_info "Building decryption-sidecar image..."
    docker build -f deploy/docker/Dockerfile.sidecar -t orthic/decryption-sidecar:latest . || {
        log_error "Failed to build decryption-sidecar image"
        exit 1
    }

    # Build dashboard if requested
    if [[ "$WITH_DASHBOARD" == true ]]; then
        log_info "Building dashboard image..."
        docker build -f deploy/docker/Dockerfile.dashboard -t orthic/dashboard:latest . || {
            log_error "Failed to build dashboard image"
            exit 1
        }
    fi

    log_success "All images built successfully"
}

# Load images (only needed for minikube, OrbStack shares Docker daemon)
load_images() {
    # Pull dependency images (needed for both OrbStack and minikube)
    log_info "Pulling dependency images..."
    docker pull bitnami/postgresql:latest || {
        log_error "Failed to pull postgresql image"
        exit 1
    }
    docker pull bitnami/redis:latest || {
        log_error "Failed to pull redis image"
        exit 1
    }
    docker pull busybox:1.36 || {
        log_error "Failed to pull busybox image"
        exit 1
    }
    log_success "Dependency images pulled"

    # Load images to minikube if on Linux (OrbStack shares Docker daemon directly)
    if [[ "$OS" == "linux" ]]; then
        log_info "Loading images to minikube..."
        minikube image load orthic/gateway:latest
        minikube image load orthic/user:latest
        minikube image load orthic/console:latest
        minikube image load orthic/migrate:latest
        minikube image load orthic/decryption-sidecar:latest
        minikube image load bitnami/postgresql:latest
        minikube image load bitnami/redis:latest
        minikube image load busybox:1.36
        if [[ "$WITH_DASHBOARD" == true ]]; then
            minikube image load orthic/dashboard:latest
        fi
        log_success "All images loaded to minikube"
    else
        log_success "OrbStack shares Docker daemon - no image loading needed"
    fi
}

# Deploy with Helm
deploy_helm() {
    log_info "Deploying Orthic platform..."
    cd "$PROJECT_ROOT"

    # Create namespace
    kubectl create namespace "$NAMESPACE" 2>/dev/null || true

    # Delete existing migration job if exists (it's immutable)
    kubectl delete job "${RELEASE_NAME}-migration" -n "$NAMESPACE" 2>/dev/null || true

    # Update Helm dependencies
    helm dependency update deploy/helm/orthic

    # Set image pull policy based on platform
    if [[ "$OS" == "linux" ]]; then
        IMAGE_PULL_POLICY="Never"  # minikube uses pre-loaded images
    else
        IMAGE_PULL_POLICY="IfNotPresent"  # OrbStack shares Docker daemon
    fi

    # Build helm arguments
    HELM_ARGS=(
        --namespace "$NAMESPACE"
        --set gateway.enabled=true
        --set gateway.replicaCount=1
        --set gateway.image.pullPolicy="$IMAGE_PULL_POLICY"
        --set gateway.sidecar.enabled=true
        --set gateway.sidecar.image.pullPolicy="$IMAGE_PULL_POLICY"
        --set user.enabled=true
        --set user.http.enabled=true
        --set user.http.replicaCount=1
        --set user.http.image.pullPolicy="$IMAGE_PULL_POLICY"
        --set user.http.service.port=3000
        --set user.grpc.enabled=true
        --set user.grpc.replicaCount=1
        --set user.grpc.image.pullPolicy="$IMAGE_PULL_POLICY"
        --set console.enabled=true
        --set console.replicaCount=1
        --set console.image.pullPolicy="$IMAGE_PULL_POLICY"
        --set migration.image.pullPolicy="$IMAGE_PULL_POLICY"
        --set postgresql.enabled=true
        --set postgresql.auth.postgresPassword=postgres123
        --set postgresql.auth.password=orthic123
        --set postgresql.image.tag=latest
        --set redis.enabled=true
        --set redis.image.tag=latest
        --set secrets.jwt.value="orthic-jwt-secret-change-in-production-32!"
        --set secrets.encryption.masterKey="dGVzdC1lbmNyeXB0aW9uLWtleS0zMi1ieXRlcy0xMjM="
    )

    # Add ingress configuration if requested
    if [[ "$WITH_INGRESS" == true ]]; then
        HELM_ARGS+=(
            --set ingress.enabled=true
            --set ingress.className=nginx
            --set ingress.host="$INGRESS_HOST"
        )
    else
        HELM_ARGS+=(
            --set ingress.enabled=false
        )
    fi

    # Deploy
    helm upgrade --install "$RELEASE_NAME" deploy/helm/orthic "${HELM_ARGS[@]}"

    log_success "Helm deployment completed"
}

# Wait for pods to be ready
wait_for_pods() {
    log_info "Waiting for pods to be ready..."

    local max_attempts=60
    local attempt=0

    while [[ $attempt -lt $max_attempts ]]; do
        # Exclude terminating pods and completed jobs
        local total=$(kubectl get pods -n "$NAMESPACE" --no-headers 2>/dev/null | grep -v "Terminating\|Completed\|Error" | wc -l | tr -d ' ')
        local ready=$(kubectl get pods -n "$NAMESPACE" --no-headers 2>/dev/null | grep -v "Terminating\|Completed\|Error" | grep -c "1/1\|2/2" || echo 0)

        if [[ "$ready" -ge 6 ]]; then
            echo ""
            log_success "All pods are ready ($ready/$total)"
            return 0
        fi

        echo -ne "\r${BLUE}[INFO]${NC} Waiting for pods... ($ready/$total ready) - attempt $((attempt+1))/$max_attempts"
        sleep 5
        ((attempt++))
    done

    echo ""
    log_warn "Some pods may not be ready. Continuing..."
    kubectl get pods -n "$NAMESPACE"
}

# Clean up deployment
cleanup() {
    log_info "Cleaning up existing deployment..."

    helm uninstall "$RELEASE_NAME" -n "$NAMESPACE" 2>/dev/null || true

    if [[ "$UNINSTALL" == true ]]; then
        log_info "Deleting PVCs..."
        kubectl delete pvc --all -n "$NAMESPACE" 2>/dev/null || true
        kubectl delete namespace "$NAMESPACE" 2>/dev/null || true

        # Uninstall ingress controller
        helm uninstall ingress-nginx -n ingress-nginx 2>/dev/null || true

        log_success "Cleanup completed"
        exit 0
    fi
}

# Get ingress IP
get_ingress_ip() {
    if [[ "$WITH_INGRESS" == true ]]; then
        local ingress_ip=$(kubectl get svc -n ingress-nginx ingress-nginx-controller -o jsonpath='{.status.loadBalancer.ingress[0].ip}' 2>/dev/null)
        if [[ -z "$ingress_ip" ]]; then
            ingress_ip=$(kubectl get svc -n ingress-nginx ingress-nginx-controller -o jsonpath='{.spec.clusterIP}' 2>/dev/null)
        fi
        echo "$ingress_ip"
    fi
}

# Print access information
print_access_info() {
    echo ""
    echo -e "${GREEN}========================================${NC}"
    echo -e "${GREEN}  Orthic Platform Deployed Successfully ${NC}"
    echo -e "${GREEN}========================================${NC}"
    echo ""

    echo -e "${BLUE}Pod Status:${NC}"
    kubectl get pods -n "$NAMESPACE" --no-headers | grep -v "Completed\|Error" | while read -r line; do
        name=$(echo "$line" | awk '{print $1}')
        status=$(echo "$line" | awk '{print $3}')
        ready=$(echo "$line" | awk '{print $2}')
        echo "  - $name: $status ($ready)"
    done
    echo ""

    if [[ "$WITH_INGRESS" == true ]]; then
        local ingress_ip=$(get_ingress_ip)
        echo -e "${BLUE}Unified Ingress Access:${NC}"
        echo ""
        echo "  Ingress IP: $ingress_ip"
        echo "  Host: $INGRESS_HOST"
        echo ""
        echo "  Add to /etc/hosts:"
        echo "    $ingress_ip $INGRESS_HOST"
        echo ""
        echo -e "${BLUE}API Routes:${NC}"
        echo "  - LLM API:    http://$INGRESS_HOST/v1/chat/completions"
        echo "  - IAM API:    http://$INGRESS_HOST/api/iam/auth/login"
        echo "  - Admin API:  http://$INGRESS_HOST/api/admin/providers"
        echo "  - Health:     http://$INGRESS_HOST/health"
        echo ""
        echo -e "${BLUE}Test with curl (using Host header):${NC}"
        echo ""
        echo "  # Health check"
        echo "  curl -H 'Host: $INGRESS_HOST' http://$ingress_ip/health"
        echo ""
        echo "  # Login"
        echo "  curl -X POST -H 'Host: $INGRESS_HOST' -H 'Content-Type: application/json' \\"
        echo "    http://$ingress_ip/api/iam/auth/login \\"
        echo "    -d '{\"email\":\"admin@orthic.local\",\"password\":\"AdminPass123\"}'"
        echo ""
    else
        echo -e "${BLUE}Services:${NC}"
        kubectl get svc -n "$NAMESPACE" --no-headers | while read -r line; do
            name=$(echo "$line" | awk '{print $1}')
            port=$(echo "$line" | awk '{print $5}' | cut -d'/' -f1)
            echo "  - $name: $port"
        done
        echo ""
        echo -e "${BLUE}Access Services (run in separate terminals):${NC}"
        echo ""
        echo "  # Gateway (LLM API)"
        echo "  kubectl port-forward -n $NAMESPACE svc/orthic-gateway 8080:8080"
        echo "  # Access: http://localhost:8080/health"
        echo ""
        echo "  # User Service (IAM API)"
        echo "  kubectl port-forward -n $NAMESPACE svc/orthic-user-http 3000:3000"
        echo "  # Access: http://localhost:3000/api/iam/auth/login"
        echo ""
        echo "  # Console (Admin API)"
        echo "  kubectl port-forward -n $NAMESPACE svc/orthic-console 3002:3002"
        echo "  # Access: http://localhost:3002/api/admin/providers"
        echo ""
    fi

    echo -e "${YELLOW}Tips:${NC}"
    echo "  - Run 'kubectl logs -n $NAMESPACE <pod-name>' to view logs"
    echo "  - Run 'kubectl get ingress -n $NAMESPACE' to see ingress status"
    echo "  - Run '$0 --uninstall' to remove the deployment"
    echo ""
}

# Main execution
main() {
    echo ""
    echo -e "${BLUE}╔═══════════════════════════════════════╗${NC}"
    echo -e "${BLUE}║   Orthic Platform Local Deployment    ║${NC}"
    echo -e "${BLUE}╚═══════════════════════════════════════╝${NC}"
    echo ""

    # Handle uninstall
    if [[ "$UNINSTALL" == true ]]; then
        cleanup
        exit 0
    fi

    # Clean if requested
    if [[ "$CLEAN" == true ]]; then
        cleanup
    fi

    # Run deployment steps
    detect_os
    install_dependencies
    setup_kubernetes
    install_ingress_controller
    build_images
    load_images
    deploy_helm
    wait_for_pods
    print_access_info
}

# Run main
main
