#!/bin/bash
#
# Smoke Test for Orthic Gateway Metrics System
#
# This script validates that the metrics system is working correctly by:
# 1. Capturing baseline metrics
# 2. Starting synthetic traffic
# 3. Waiting for requests to be generated
# 4. Stopping synthetic traffic
# 5. Validating metric changes
#
# Usage:
#   ./scripts/smoke-test-metrics.sh
#
# Environment variables:
#   GATEWAY_URL   - Gateway URL (default: http://localhost:8080)
#   CONSOLE_URL   - Console URL (default: http://localhost:3002)
#   TOKEN         - Auth token (required)
#   DURATION      - Test duration in seconds (default: 60)
#

set -e

# Configuration
GATEWAY_URL="${GATEWAY_URL:-http://localhost:8080}"
CONSOLE_URL="${CONSOLE_URL:-http://localhost:3002}"
DURATION="${DURATION:-60}"

# Colors for output
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
NC='\033[0m' # No Color

# Helper functions
log_info() {
    echo -e "${GREEN}[INFO]${NC} $1"
}

log_warn() {
    echo -e "${YELLOW}[WARN]${NC} $1"
}

log_error() {
    echo -e "${RED}[ERROR]${NC} $1"
}

check_requirements() {
    if [ -z "$TOKEN" ]; then
        log_error "TOKEN environment variable is required"
        echo "Usage: TOKEN=<your-auth-token> ./scripts/smoke-test-metrics.sh"
        exit 1
    fi

    if ! command -v curl &> /dev/null; then
        log_error "curl is required but not installed"
        exit 1
    fi

    if ! command -v jq &> /dev/null; then
        log_warn "jq is not installed, output will be raw JSON"
    fi
}

get_metrics() {
    curl -s "${GATEWAY_URL}/metrics"
}

extract_metric() {
    local metrics="$1"
    local metric_name="$2"
    echo "$metrics" | grep "^${metric_name}" | awk '{sum+=$2} END {print sum+0}'
}

# Main script
echo "=== Orthic Gateway Metrics Smoke Test ==="
echo ""

check_requirements

log_info "Configuration:"
echo "  Gateway URL: ${GATEWAY_URL}"
echo "  Console URL: ${CONSOLE_URL}"
echo "  Duration: ${DURATION}s"
echo ""

# Step 1: Capture baseline metrics
log_info "Step 1: Capturing baseline metrics..."
BEFORE_METRICS=$(get_metrics)
BEFORE_REQUESTS=$(extract_metric "$BEFORE_METRICS" "orthic_gateway_requests_total")
BEFORE_TOKENS_IN=$(extract_metric "$BEFORE_METRICS" "orthic_request_tokens_input")
BEFORE_TOKENS_OUT=$(extract_metric "$BEFORE_METRICS" "orthic_request_tokens_output")

echo "  Baseline requests: ${BEFORE_REQUESTS}"
echo "  Baseline tokens (in): ${BEFORE_TOKENS_IN}"
echo "  Baseline tokens (out): ${BEFORE_TOKENS_OUT}"
echo ""

# Step 2: Start synthetic traffic
log_info "Step 2: Starting synthetic traffic..."
START_RESPONSE=$(curl -s -X POST "${CONSOLE_URL}/api/synthetic/start" \
    -H "Authorization: Bearer ${TOKEN}" \
    -H "Content-Type: application/json" \
    -d '{
        "requests_per_minute": 60,
        "scenarios": [
            {"scenario_id": "scn_success_fast", "weight": 0.5},
            {"scenario_id": "scn_success_normal", "weight": 0.3},
            {"scenario_id": "scn_error_server", "weight": 0.1},
            {"scenario_id": "scn_quota_rpm", "weight": 0.1}
        ]
    }')

if command -v jq &> /dev/null; then
    START_SUCCESS=$(echo "$START_RESPONSE" | jq -r '.success // false')
    START_MESSAGE=$(echo "$START_RESPONSE" | jq -r '.message // "Unknown error"')
else
    START_SUCCESS=$(echo "$START_RESPONSE" | grep -o '"success":true' | head -1)
    START_MESSAGE="$START_RESPONSE"
fi

if [ "$START_SUCCESS" != "true" ] && [ -z "$START_SUCCESS" ]; then
    log_error "Failed to start synthetic traffic: $START_MESSAGE"
    exit 1
fi

log_info "Synthetic traffic started successfully"
echo ""

# Step 3: Wait for requests to be generated
log_info "Step 3: Waiting ${DURATION} seconds for requests..."
echo ""

# Show progress
for i in $(seq 1 $DURATION); do
    if [ $((i % 10)) -eq 0 ]; then
        CURRENT_METRICS=$(get_metrics)
        CURRENT_REQUESTS=$(extract_metric "$CURRENT_METRICS" "orthic_gateway_requests_total")
        DELTA=$((CURRENT_REQUESTS - BEFORE_REQUESTS))
        echo "  Progress: ${i}/${DURATION}s - ${DELTA} new requests"
    fi
    sleep 1
done
echo ""

# Step 4: Stop synthetic traffic
log_info "Step 4: Stopping synthetic traffic..."
STOP_RESPONSE=$(curl -s -X POST "${CONSOLE_URL}/api/synthetic/stop" \
    -H "Authorization: Bearer ${TOKEN}")

if command -v jq &> /dev/null; then
    STOP_SUCCESS=$(echo "$STOP_RESPONSE" | jq -r '.success // false')
else
    STOP_SUCCESS=$(echo "$STOP_RESPONSE" | grep -o '"success":true' | head -1)
fi

if [ "$STOP_SUCCESS" = "true" ] || [ -n "$STOP_SUCCESS" ]; then
    log_info "Synthetic traffic stopped successfully"
else
    log_warn "Stop response: $STOP_RESPONSE"
fi
echo ""

# Step 5: Capture final metrics and validate
log_info "Step 5: Validating metrics..."
AFTER_METRICS=$(get_metrics)
AFTER_REQUESTS=$(extract_metric "$AFTER_METRICS" "orthic_gateway_requests_total")
AFTER_TOKENS_IN=$(extract_metric "$AFTER_METRICS" "orthic_request_tokens_input")
AFTER_TOKENS_OUT=$(extract_metric "$AFTER_METRICS" "orthic_request_tokens_output")

DELTA_REQUESTS=$((AFTER_REQUESTS - BEFORE_REQUESTS))
DELTA_TOKENS_IN=$((AFTER_TOKENS_IN - BEFORE_TOKENS_IN))
DELTA_TOKENS_OUT=$((AFTER_TOKENS_OUT - BEFORE_TOKENS_OUT))

echo ""
echo "=== Results ==="
echo ""
echo "  Requests:    ${BEFORE_REQUESTS} -> ${AFTER_REQUESTS} (+${DELTA_REQUESTS})"
echo "  Tokens (in): ${BEFORE_TOKENS_IN} -> ${AFTER_TOKENS_IN} (+${DELTA_TOKENS_IN})"
echo "  Tokens (out): ${BEFORE_TOKENS_OUT} -> ${AFTER_TOKENS_OUT} (+${DELTA_TOKENS_OUT})"
echo ""

# Validate results
EXPECTED_REQUESTS=$((DURATION))  # 60 RPM = 1 per second
MIN_REQUESTS=$((EXPECTED_REQUESTS * 8 / 10))  # Allow 20% variance

ERRORS=0

if [ "$DELTA_REQUESTS" -lt "$MIN_REQUESTS" ]; then
    log_error "Request count too low: expected ~${EXPECTED_REQUESTS}, got ${DELTA_REQUESTS}"
    ERRORS=$((ERRORS + 1))
else
    log_info "Request count OK: ${DELTA_REQUESTS} >= ${MIN_REQUESTS}"
fi

if [ "$DELTA_TOKENS_IN" -le 0 ]; then
    log_error "Input tokens did not increase"
    ERRORS=$((ERRORS + 1))
else
    log_info "Input tokens OK: +${DELTA_TOKENS_IN}"
fi

if [ "$DELTA_TOKENS_OUT" -le 0 ]; then
    log_error "Output tokens did not increase"
    ERRORS=$((ERRORS + 1))
else
    log_info "Output tokens OK: +${DELTA_TOKENS_OUT}"
fi

echo ""

if [ "$ERRORS" -eq 0 ]; then
    echo -e "${GREEN}=== SMOKE TEST PASSED ===${NC}"
    exit 0
else
    echo -e "${RED}=== SMOKE TEST FAILED (${ERRORS} errors) ===${NC}"
    exit 1
fi
