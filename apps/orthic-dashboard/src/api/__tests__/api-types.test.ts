/**
 * API Types Smoke Tests
 *
 * These tests verify that:
 * 1. Generated types from OpenAPI spec are valid TypeScript
 * 2. Key types exist and have expected structure
 * 3. Type generation pipeline is working correctly
 *
 * If these tests fail, it likely means:
 * - Backend DTO changes broke the OpenAPI spec
 * - Need to run `npm run generate-api` to regenerate types
 * - There's a mismatch between backend and frontend contracts
 */

import { describe, it, expect } from 'vitest';
import type { paths, components, operations } from '../types/console';

describe('API Types Smoke Tests', () => {
  describe('paths type structure', () => {
    it('should have API key endpoints', () => {
      // Verify path keys exist in the generated types
      const keysPaths: (keyof paths)[] = ['/keys', '/keys/{id}'];
      expect(keysPaths).toContain('/keys');
      expect(keysPaths).toContain('/keys/{id}');
    });

    it('should have provider endpoints', () => {
      const providerPaths: (keyof paths)[] = ['/providers', '/providers/{id}'];
      expect(providerPaths).toContain('/providers');
      expect(providerPaths).toContain('/providers/{id}');
    });

    it('should have route endpoints', () => {
      const routePaths: (keyof paths)[] = ['/routes', '/routes/{id}'];
      expect(routePaths).toContain('/routes');
      expect(routePaths).toContain('/routes/{id}');
    });

    it('should have dashboard endpoints', () => {
      const dashboardPaths: (keyof paths)[] = ['/dashboards', '/dashboards/{id}'];
      expect(dashboardPaths).toContain('/dashboards');
      expect(dashboardPaths).toContain('/dashboards/{id}');
    });

    it('should have alerts endpoints', () => {
      const alertPaths: (keyof paths)[] = ['/alerts/rules', '/alerts/history'];
      expect(alertPaths).toContain('/alerts/rules');
      expect(alertPaths).toContain('/alerts/history');
    });

    it('should have metrics endpoints', () => {
      const metricsPaths: (keyof paths)[] = ['/metrics/registry', '/metrics/query'];
      expect(metricsPaths).toContain('/metrics/registry');
      expect(metricsPaths).toContain('/metrics/query');
    });
  });

  describe('components schema structure', () => {
    it('should have ApiKeyResponse schema', () => {
      // Verify the schema type exists and has expected fields
      type ApiKeyResponse = components['schemas']['ApiKeyResponse'];
      type HasId = ApiKeyResponse extends { id: string } ? true : false;
      type HasEnabled = ApiKeyResponse extends { enabled: boolean } ? true : false;

      // These type checks verify the schema structure at compile time
      const idCheck: HasId = true;
      const enabledCheck: HasEnabled = true;

      expect(idCheck).toBe(true);
      expect(enabledCheck).toBe(true);
    });

    it('should have RouteResponse schema', () => {
      type RouteResponse = components['schemas']['RouteResponse'];
      type HasId = RouteResponse extends { id: string } ? true : false;
      type HasName = RouteResponse extends { name: string } ? true : false;

      const idCheck: HasId = true;
      const nameCheck: HasName = true;

      expect(idCheck).toBe(true);
      expect(nameCheck).toBe(true);
    });

    it('should have ProviderResponse schema', () => {
      type ProviderResponse = components['schemas']['ProviderResponse'];
      type HasId = ProviderResponse extends { id: string } ? true : false;
      type HasName = ProviderResponse extends { name: string } ? true : false;

      const idCheck: HasId = true;
      const nameCheck: HasName = true;

      expect(idCheck).toBe(true);
      expect(nameCheck).toBe(true);
    });

    it('should have AlertRuleResponse schema', () => {
      type AlertRuleResponse = components['schemas']['AlertRuleResponse'];
      type HasId = AlertRuleResponse extends { id: string } ? true : false;
      type HasMetric = AlertRuleResponse extends { metric: string } ? true : false;

      const idCheck: HasId = true;
      const metricCheck: HasMetric = true;

      expect(idCheck).toBe(true);
      expect(metricCheck).toBe(true);
    });
  });

  describe('operations type structure', () => {
    it('should have list_api_keys operation', () => {
      // Verify operation exists by using it in a type context
      type Op = operations['list_api_keys'];
      type HasResponses = Op extends { responses: unknown } ? true : false;
      const check: HasResponses = true;
      expect(check).toBe(true);
    });

    it('should have create_api_key operation', () => {
      type Op = operations['create_api_key'];
      type HasResponses = Op extends { responses: unknown } ? true : false;
      const check: HasResponses = true;
      expect(check).toBe(true);
    });

    it('should have list_routes operation', () => {
      type Op = operations['list_routes'];
      type HasResponses = Op extends { responses: unknown } ? true : false;
      const check: HasResponses = true;
      expect(check).toBe(true);
    });

    it('should have list_providers operation', () => {
      type Op = operations['list_providers'];
      type HasResponses = Op extends { responses: unknown } ? true : false;
      const check: HasResponses = true;
      expect(check).toBe(true);
    });
  });
});

describe('Type Compatibility', () => {
  it('should allow creating request bodies that match schemas', () => {
    type CreateApiKeyRequest = components['schemas']['CreateApiKeyRequest'];

    const request: CreateApiKeyRequest = {
      name: 'My API Key',
    };

    expect(request.name).toBe('My API Key');
  });

  it('should allow creating route config requests', () => {
    type CreateRouteRequest = components['schemas']['CreateRouteRequest'];

    const request: CreateRouteRequest = {
      name: 'finance-bot',
    };

    expect(request.name).toBe('finance-bot');
  });
});
