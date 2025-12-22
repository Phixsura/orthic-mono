// k6 load test for chat completions endpoint
// Run with: k6 run tests/load/chat.js
//
// Prerequisites:
// 1. Install k6: brew install k6 (macOS) or https://k6.io/docs/getting-started/installation/
// 2. Start the server: cargo run --release
// 3. Configure API key and endpoint
//
// Environment variables:
//   BASE_URL:  Server URL (default: http://localhost:8080)
//   API_KEY:   API key for authentication
//   ENDPOINT:  Endpoint ID (model name)

import http from 'k6/http';
import { check, sleep } from 'k6';
import { Rate, Trend, Counter } from 'k6/metrics';

// Custom metrics
const errorRate = new Rate('errors');
const latency = new Trend('latency_ms');
const tokensProcessed = new Counter('tokens_processed');

// Test configuration
export const options = {
    stages: [
        { duration: '10s', target: 5 },    // Warm up with few users
        { duration: '30s', target: 20 },   // Moderate load
        { duration: '30s', target: 20 },   // Sustain
        { duration: '10s', target: 0 },    // Ramp down
    ],
    thresholds: {
        http_req_duration: ['p(95)<5000'],  // 95% under 5s for LLM requests
        http_req_failed: ['rate<0.05'],     // Less than 5% should fail
        errors: ['rate<0.05'],
    },
};

// Configuration
const BASE_URL = __ENV.BASE_URL || 'http://localhost:8080';
const API_KEY = __ENV.API_KEY || 'sk-test-key';
const ENDPOINT = __ENV.ENDPOINT || 'gpt-4';

// Sample prompts for testing
const PROMPTS = [
    'Hello, how are you?',
    'What is 2 + 2?',
    'Tell me a short joke.',
    'What is the capital of France?',
    'Explain quantum computing in one sentence.',
];

export default function () {
    const prompt = PROMPTS[Math.floor(Math.random() * PROMPTS.length)];

    const payload = JSON.stringify({
        model: ENDPOINT,
        messages: [
            { role: 'user', content: prompt }
        ],
        max_tokens: 50,
        stream: false,
    });

    const params = {
        headers: {
            'Content-Type': 'application/json',
            'Authorization': `Bearer ${API_KEY}`,
        },
        timeout: '10s',
    };

    const startTime = Date.now();
    const response = http.post(`${BASE_URL}/v1/chat/completions`, payload, params);
    const duration = Date.now() - startTime;

    latency.add(duration);

    // Verify response
    const success = check(response, {
        'status is 200': (r) => r.status === 200,
        'has X-Log-Id header': (r) => r.headers['X-Log-Id'] !== undefined,
        'response is JSON': (r) => {
            try {
                JSON.parse(r.body);
                return true;
            } catch {
                return false;
            }
        },
        'has choices': (r) => {
            try {
                const body = JSON.parse(r.body);
                return body.choices && body.choices.length > 0;
            } catch {
                return false;
            }
        },
    });

    errorRate.add(!success);

    // Track tokens if available
    if (response.status === 200) {
        try {
            const body = JSON.parse(response.body);
            if (body.usage) {
                tokensProcessed.add(body.usage.total_tokens || 0);
            }
        } catch (e) {
            // Ignore parse errors
        }
    }

    // Longer sleep for LLM requests to simulate realistic usage
    sleep(1 + Math.random() * 2); // 1-3 seconds between requests
}

export function setup() {
    console.log(`Testing ${BASE_URL} with endpoint ${ENDPOINT}`);

    // Test health endpoint first
    const healthResponse = http.get(`${BASE_URL}/health`);
    if (healthResponse.status !== 200) {
        throw new Error(`Server not ready: ${healthResponse.status}`);
    }

    console.log('Server is ready');
    return { startTime: Date.now() };
}

export function teardown(data) {
    const duration = (Date.now() - data.startTime) / 1000;
    console.log(`Test completed in ${duration.toFixed(2)} seconds`);
}
