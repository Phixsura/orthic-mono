#!/bin/bash
# End-to-end test script for Orthic Gateway Enterprise mode
# Tests the full flow: Provider -> Endpoint -> API Key -> Chat

set -e

# Colors
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
NC='\033[0m' # No Color

# Configuration
ORTHIC_URL="${ORTHIC_URL:-http://localhost:8080}"
OWNER_ID="${OWNER_ID:-test-user-1}"
DEEPSEEK_API_KEY="${DEEPSEEK_API_KEY:-sk-ed714c0b2b7d437dafecff43ab872267}"

echo -e "${YELLOW}========================================${NC}"
echo -e "${YELLOW}Orthic Gateway E2E Test - DeepSeek Integration${NC}"
echo -e "${YELLOW}========================================${NC}"
echo ""

# Helper functions
api_call() {
    local method=$1
    local path=$2
    local data=$3

    if [ -n "$data" ]; then
        curl -s -X "$method" "$ORTHIC_URL$path" \
            -H "Content-Type: application/json" \
            -H "X-Owner-Id: $OWNER_ID" \
            -d "$data"
    else
        curl -s -X "$method" "$ORTHIC_URL$path" \
            -H "Content-Type: application/json" \
            -H "X-Owner-Id: $OWNER_ID"
    fi
}

check_response() {
    local response=$1
    local field=$2
    local expected=$3

    local value=$(echo "$response" | jq -r "$field")
    if [ "$value" == "$expected" ]; then
        echo -e "${GREEN}✓ $field = $expected${NC}"
        return 0
    else
        echo -e "${RED}✗ Expected $field = $expected, got: $value${NC}"
        return 1
    fi
}

extract_field() {
    local response=$1
    local field=$2
    echo "$response" | jq -r "$field"
}

# Step 0: Check health
echo -e "${YELLOW}[Step 0] Checking Orthic Gateway health...${NC}"
health=$(curl -s "$ORTHIC_URL/health")
echo "Response: $health"
if echo "$health" | jq -e '.status == "ok"' > /dev/null 2>&1; then
    echo -e "${GREEN}✓ Orthic Gateway is healthy${NC}"
else
    echo -e "${RED}✗ Orthic Gateway is not healthy${NC}"
    exit 1
fi
echo ""

# Step 1: Create Provider (DeepSeek - OpenAI compatible)
echo -e "${YELLOW}[Step 1] Creating DeepSeek Provider...${NC}"
provider_response=$(api_call POST "/api/v1/providers" "{
    \"name\": \"DeepSeek\",
    \"provider_type\": \"openai\",
    \"base_url\": \"https://api.deepseek.com/v1\",
    \"api_key\": \"$DEEPSEEK_API_KEY\",
    \"source\": \"byok\"
}")
echo "Response: $provider_response"

PROVIDER_ID=$(extract_field "$provider_response" ".id")
if [ "$PROVIDER_ID" != "null" ] && [ -n "$PROVIDER_ID" ]; then
    echo -e "${GREEN}✓ Provider created: $PROVIDER_ID${NC}"
else
    echo -e "${RED}✗ Failed to create provider${NC}"
    echo "$provider_response"
    exit 1
fi
echo ""

# Step 2: Create Endpoint
echo -e "${YELLOW}[Step 2] Creating Endpoint for deepseek-chat...${NC}"
endpoint_response=$(api_call POST "/api/v1/endpoints" "{
    \"name\": \"DeepSeek Chat\",
    \"model\": \"deepseek-chat\",
    \"provider_id\": \"$PROVIDER_ID\",
    \"rpm_limit\": 60,
    \"tpm_limit\": 100000
}")
echo "Response: $endpoint_response"

ENDPOINT_ID=$(extract_field "$endpoint_response" ".id")
if [ "$ENDPOINT_ID" != "null" ] && [ -n "$ENDPOINT_ID" ]; then
    echo -e "${GREEN}✓ Endpoint created: $ENDPOINT_ID${NC}"
else
    echo -e "${RED}✗ Failed to create endpoint${NC}"
    echo "$endpoint_response"
    exit 1
fi
echo ""

# Step 3: Create API Key
echo -e "${YELLOW}[Step 3] Creating API Key...${NC}"
apikey_response=$(api_call POST "/api/v1/keys" "{
    \"name\": \"Test Key\",
    \"allowed_endpoint_ids\": [\"$ENDPOINT_ID\"],
    \"rpm_limit\": 30
}")
echo "Response: $apikey_response"

API_KEY=$(extract_field "$apikey_response" ".key")
API_KEY_ID=$(extract_field "$apikey_response" ".id")
if [ "$API_KEY" != "null" ] && [ -n "$API_KEY" ]; then
    echo -e "${GREEN}✓ API Key created: $API_KEY_ID${NC}"
    echo -e "${GREEN}  Key: ${API_KEY:0:20}...${NC}"
else
    echo -e "${RED}✗ Failed to create API key${NC}"
    echo "$apikey_response"
    exit 1
fi
echo ""

# Step 4: List resources to verify
echo -e "${YELLOW}[Step 4] Verifying resources...${NC}"
echo "Providers:"
api_call GET "/api/v1/providers" | jq '.[] | {id, name, provider_type}'
echo ""
echo "Endpoints:"
api_call GET "/api/v1/endpoints" | jq '.[] | {id, name, model, provider_id}'
echo ""
echo "API Keys:"
api_call GET "/api/v1/keys" | jq '.[] | {id, name, key_prefix}'
echo ""

# Step 5: Test Chat API
echo -e "${YELLOW}[Step 5] Testing Chat API with DeepSeek...${NC}"
echo "Using endpoint: $ENDPOINT_ID"
echo "Sending request..."

chat_response=$(curl -s -X POST "$ORTHIC_URL/v1/chat/completions" \
    -H "Content-Type: application/json" \
    -H "Authorization: Bearer $API_KEY" \
    -d "{
        \"model\": \"$ENDPOINT_ID\",
        \"messages\": [{\"role\": \"user\", \"content\": \"Say hello in Chinese, just one sentence.\"}],
        \"max_tokens\": 50
    }")

echo "Response:"
echo "$chat_response" | jq '.'

# Check if response has choices
if echo "$chat_response" | jq -e '.choices[0].message.content' > /dev/null 2>&1; then
    content=$(echo "$chat_response" | jq -r '.choices[0].message.content')
    echo -e "${GREEN}✓ Chat successful!${NC}"
    echo -e "${GREEN}  Response: $content${NC}"

    # Show usage if available
    if echo "$chat_response" | jq -e '.usage' > /dev/null 2>&1; then
        echo -e "${GREEN}  Tokens: $(echo "$chat_response" | jq '.usage')${NC}"
    fi
else
    echo -e "${RED}✗ Chat failed${NC}"
    echo "$chat_response"
fi
echo ""

# Step 6: Check usage records
echo -e "${YELLOW}[Step 6] Checking usage records...${NC}"
usage_response=$(api_call GET "/api/v1/usage")
echo "Usage: $usage_response"
echo ""

# Step 7: Check credits
echo -e "${YELLOW}[Step 7] Checking credits...${NC}"
credits_response=$(api_call GET "/api/v1/credits")
echo "Credits: $credits_response"
echo ""

# Cleanup info
echo -e "${YELLOW}========================================${NC}"
echo -e "${YELLOW}Test Complete!${NC}"
echo -e "${YELLOW}========================================${NC}"
echo ""
echo "Created resources:"
echo "  Provider ID: $PROVIDER_ID"
echo "  Endpoint ID: $ENDPOINT_ID"
echo "  API Key ID:  $API_KEY_ID"
echo "  API Key:     ${API_KEY:0:20}..."
echo ""
echo "To cleanup, delete these resources via the API or reset the database."
