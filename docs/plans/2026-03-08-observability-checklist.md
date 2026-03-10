# Observability Smoke Test Checklist

**Environment:** docker-compose full deployment
**Date:** ____

## Prerequisites
- [ ] docker-compose up succeeds for all services
- [ ] gateway /health returns 200
- [ ] gateway /ready returns 200
- [ ] console /health returns 200

## Metrics Verification
- [ ] Send 10 normal chat requests → Prometheus /metrics endpoint request_count increments by 10
- [ ] Send 1 invalid API key request → 401 counter increments
- [ ] Send requests exceeding RPM limit → 429 counter increments
- [ ] Simulate provider 500 → 5xx counter increments
- [ ] Run k6 chat.js for 1 minute → k6 report total ≈ Prometheus counter delta

## Trace Verification
- [ ] After 1 complete request, trace contains spans for: auth, quota, billing, forward handlers
- [ ] logid is consistent across all log lines for the same request

## Cache Verification
- [ ] Modify route quota via Console API → gateway log shows cache invalidation message
- [ ] New quota takes effect immediately (next request uses new limit)

## Log Verification
- [ ] Gateway logs are JSON formatted
- [ ] Logs contain logid field
- [ ] Logs contain trace_id field (when OTLP configured)
- [ ] Error logs contain error_code field

## Results
- Passed: __ / 15
- Failed: __
- Failed items to be tracked as fix tasks
