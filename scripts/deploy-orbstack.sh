#!/bin/bash
set -e

echo "=== Orthic Dashboard Elements Migration Deployment ==="
echo ""

# Configuration
NAMESPACE="orthic"
CONTEXT="orbstack"
HELM_RELEASE="orthic"

# Colors
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
NC='\033[0m' # No Color

# Check if kubectl is configured for OrbStack
echo -e "${YELLOW}Checking kubectl context...${NC}"
current_context=$(kubectl config current-context)
if [[ "$current_context" != *"orbstack"* ]]; then
    echo -e "${RED}Error: Current context is $current_context${NC}"
    echo "Please switch to OrbStack context first:"
    echo "  kubectl config use-context orbstack"
    exit 1
fi
echo -e "${GREEN}✓ Using context: $current_context${NC}"
echo ""

# Build frontend
echo -e "${YELLOW}Building frontend...${NC}"
cd apps/orthic-dashboard
npm run build:fast
cd ../..
echo -e "${GREEN}✓ Frontend built${NC}"
echo ""

# Build Rust backend
echo -e "${YELLOW}Building Rust backend...${NC}"
cargo build --release -p orthic-console
echo -e "${GREEN}✓ Backend built${NC}"
echo ""

# Build Docker image for console
echo -e "${YELLOW}Building console Docker image...${NC}"
docker build -t orthic-console:latest -f deploy/docker/Dockerfile.console .
echo -e "${GREEN}✓ Console image built${NC}"
echo ""

# Load image to OrbStack
echo -e "${YELLOW}Loading image to OrbStack...${NC}"
docker tag orthic-console:latest localhost:5000/orthic-console:latest
docker push localhost:5000/orthic-console:latest || echo "Using local image"
echo -e "${GREEN}✓ Image loaded${NC}"
echo ""

# Upgrade Helm release
echo -e "${YELLOW}Upgrading Helm release...${NC}"
helm upgrade --install $HELM_RELEASE ./deploy/helm/orthic \
    --namespace $NAMESPACE \
    --create-namespace \
    --set console.image.repository=localhost:5000/orthic-console \
    --set console.image.tag=latest \
    --set console.image.pullPolicy=Always \
    --wait \
    --timeout=5m

echo -e "${GREEN}✓ Helm release upgraded${NC}"
echo ""

# Wait for migration job to complete
echo -e "${YELLOW}Waiting for migration job to complete...${NC}"
echo "Looking for migration job..."

# Wait a bit for the job to be created
sleep 5

# Find the migration job
JOB_NAME=$(kubectl get jobs -n $NAMESPACE -l app.kubernetes.io/component=migration --sort-by=.metadata.creationTimestamp | tail -1 | awk '{print $1}')

if [ -z "$JOB_NAME" ]; then
    echo -e "${RED}No migration job found. It may have already completed or failed.${NC}"
else
    echo "Found job: $JOB_NAME"
    echo "Watching job status..."

    # Watch the job until it completes or fails
    kubectl wait --for=condition=complete --timeout=5m job/$JOB_NAME -n $NAMESPACE || {
        echo -e "${RED}Migration job failed or timed out${NC}"
        echo "Job logs:"
        kubectl logs -n $NAMESPACE job/$JOB_NAME
        exit 1
    }

    echo -e "${GREEN}✓ Migration job completed successfully${NC}"
    echo ""
    echo "Migration logs:"
    kubectl logs -n $NAMESPACE job/$JOB_NAME
fi

echo ""
echo -e "${GREEN}=== Deployment completed successfully ===${NC}"
echo ""
echo "Next steps:"
echo "1. Check the console pods:"
echo "   kubectl get pods -n $NAMESPACE -l app.kubernetes.io/component=console"
echo ""
echo "2. View console logs:"
echo "   kubectl logs -n $NAMESPACE -l app.kubernetes.io/component=console -f"
echo ""
echo "3. Port-forward to access the console:"
echo "   kubectl port-forward -n $NAMESPACE svc/orthic-console 8081:8081"
echo ""
echo "4. Access the dashboard:"
echo "   http://localhost:8081"
