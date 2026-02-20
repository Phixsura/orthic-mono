# Load Tests

This directory contains k6 load tests for the Orthic Gateway.

## Prerequisites

Install k6:
```bash
# macOS
brew install k6

# Linux
sudo gpg -k
sudo gpg --no-default-keyring --keyring /usr/share/keyrings/k6-archive-keyring.gpg --keyserver hkp://keyserver.ubuntu.com:80 --recv-keys C5AD17C747E3415A3642D57D77C6C491D6AC1D69
echo "deb [signed-by=/usr/share/keyrings/k6-archive-keyring.gpg] https://dl.k6.io/deb stable main" | sudo tee /etc/apt/sources.list.d/k6.list
sudo apt-get update
sudo apt-get install k6
```

## Available Tests

### Health Endpoint Test (`health.js`)

Tests the `/health` endpoint under load.

```bash
# Basic run
k6 run tests/load/health.js

# Custom VUs and duration
k6 run --vus 100 --duration 60s tests/load/health.js

# Export results to JSON
k6 run --out json=results.json tests/load/health.js
```

### Chat Completions Test (`chat.js`)

Tests the `/v1/chat/completions` endpoint.

```bash
# With environment variables
API_KEY=sk-your-key ENDPOINT=gpt-4 k6 run tests/load/chat.js

# Custom server URL
BASE_URL=http://localhost:9090 k6 run tests/load/chat.js
```

## Test Scenarios

### Quick Smoke Test
```bash
k6 run --vus 5 --duration 10s tests/load/health.js
```

### Sustained Load Test
```bash
k6 run --vus 50 --duration 5m tests/load/health.js
```

### Stress Test
```bash
k6 run --vus 200 --duration 2m tests/load/health.js
```

### Spike Test
Edit the test file to add spike stages:
```javascript
stages: [
    { duration: '30s', target: 10 },
    { duration: '10s', target: 200 },  // Spike
    { duration: '30s', target: 10 },
]
```

## Thresholds

Default thresholds are defined in each test file:

- **health.js**:
  - 95% of requests < 100ms
  - Error rate < 1%

- **chat.js**:
  - 95% of requests < 5s
  - Error rate < 5%

## Output Options

```bash
# Console output (default)
k6 run tests/load/health.js

# JSON output
k6 run --out json=results.json tests/load/health.js

# InfluxDB (for Grafana dashboards)
k6 run --out influxdb=http://localhost:8086/k6 tests/load/health.js
```

## Interpreting Results

Key metrics to watch:

| Metric | Description | Good Value |
|--------|-------------|------------|
| `http_req_duration` | Request latency | p95 < 100ms (health), p95 < 5s (chat) |
| `http_req_failed` | Failed requests | < 1% |
| `http_reqs` | Requests per second | Higher is better |
| `vus` | Virtual users | As configured |

## CI Integration

Add to your CI pipeline:

```yaml
load-test:
  script:
    - cargo build --release
    - ./target/release/orthic-gateway &
    - sleep 5
    - k6 run --vus 20 --duration 30s tests/load/health.js
```
