// k6 load test for health endpoint
// Run with: k6 run tests/load/health.js
//
// Prerequisites:
// 1. Install k6: brew install k6 (macOS) or https://k6.io/docs/getting-started/installation/
// 2. Start the server: cargo run --release
//
// Usage examples:
//   Basic run:    k6 run tests/load/health.js
//   With options: k6 run --vus 50 --duration 30s tests/load/health.js
//   Export JSON:  k6 run --out json=results.json tests/load/health.js

import http from 'k6/http';
import { check, sleep } from 'k6';
import { Rate, Trend } from 'k6/metrics';

// Custom metrics
const errorRate = new Rate('errors');
const latency = new Trend('latency_ms');

// Test configuration
export const options = {
    // Default: ramp up to 100 VUs over 30 seconds, hold for 1 minute, then ramp down
    stages: [
        { duration: '10s', target: 10 },   // Warm up
        { duration: '20s', target: 50 },   // Ramp up
        { duration: '30s', target: 100 },  // Peak load
        { duration: '20s', target: 50 },   // Scale down
        { duration: '10s', target: 0 },    // Ramp down
    ],
    thresholds: {
        http_req_duration: ['p(95)<100'],  // 95% of requests should be under 100ms
        http_req_failed: ['rate<0.01'],    // Less than 1% should fail
        errors: ['rate<0.01'],             // Our custom error rate
    },
};

// Base URL (can be overridden with environment variable)
const BASE_URL = __ENV.BASE_URL || 'http://localhost:8080';

export default function () {
    const startTime = Date.now();

    const response = http.get(`${BASE_URL}/health`);

    const duration = Date.now() - startTime;
    latency.add(duration);

    // Verify response
    const success = check(response, {
        'status is 200': (r) => r.status === 200,
        'has X-Log-Id header': (r) => r.headers['X-Log-Id'] !== undefined,
        'body contains ok': (r) => r.body.includes('ok'),
        'response time < 50ms': (r) => r.timings.duration < 50,
    });

    errorRate.add(!success);

    // Small sleep to avoid overwhelming the server
    sleep(0.01); // 10ms between requests per VU
}

// Setup function - runs once before the test
export function setup() {
    // Verify server is running
    const response = http.get(`${BASE_URL}/health`);
    if (response.status !== 200) {
        throw new Error(`Server not ready: ${response.status}`);
    }
    console.log(`Server is ready at ${BASE_URL}`);
    return { startTime: Date.now() };
}

// Teardown function - runs once after the test
export function teardown(data) {
    const duration = (Date.now() - data.startTime) / 1000;
    console.log(`Test completed in ${duration.toFixed(2)} seconds`);
}
