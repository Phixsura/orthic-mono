/**
 * Type Binding Verification Tests
 *
 * These tests verify that frontend type aliases are correctly bound
 * to generated OpenAPI types. Since all API types now use
 * `type X = components['schemas']['Y']`, these tests confirm:
 *
 * 1. The generated schema types have expected structure
 * 2. Frontend type aliases resolve to the correct generated types
 * 3. The Rust → OpenAPI → TypeScript pipeline is working end-to-end
 *
 * If these tests fail, it likely means:
 * - Backend DTO changes modified the OpenAPI spec
 * - Need to run `pnpm run generate-api` to regenerate types
 */

import { describe, it, expect } from 'vitest';
import type { components } from '../types/console';
import type {
  ApiKey,
  CreateApiKeyRequest,
  CreateApiKeyResponse,
  Provider,
  CreateProviderRequest,
  Route,
  RouteConfig,
  RouteFeatures,
  CreateRouteRequest,
  UpdateRouteRequest,
  CustomHeader,
  ChatLog,
} from '../console';
import type {
  DashboardProject,
  DashboardSummary,
  DuplicateDashboardRequest,
} from '../dashboard';
import type {
  UserItem,
  InviteUserRequest,
  InviteUserResponse,
  UpdateUserRoleRequest,
  UpdateUserStatusRequest,
} from '../users';
import type {
  TimeRange,
  MetricResult,
  MetricSeries,
  MetricsResponse,
  MetricsQuery,
  MetricInfo,
  MetricsRegistryResponse,
} from '../metrics';

// Type utility: asserts two types are identical (not just compatible)
type AssertExact<T, U> = [T] extends [U] ? ([U] extends [T] ? true : false) : false;

describe('Console types are bound to generated schemas', () => {
  it('ApiKey === ApiKeyResponse', () => {
    const check: AssertExact<ApiKey, components['schemas']['ApiKeyResponse']> = true;
    expect(check).toBe(true);
  });

  it('CreateApiKeyRequest === generated CreateApiKeyRequest', () => {
    const check: AssertExact<CreateApiKeyRequest, components['schemas']['CreateApiKeyRequest']> = true;
    expect(check).toBe(true);
  });

  it('CreateApiKeyResponse === ApiKeyWithSecretResponse', () => {
    const check: AssertExact<CreateApiKeyResponse, components['schemas']['ApiKeyWithSecretResponse']> = true;
    expect(check).toBe(true);
  });

  it('Provider === ProviderResponse', () => {
    const check: AssertExact<Provider, components['schemas']['ProviderResponse']> = true;
    expect(check).toBe(true);
  });

  it('CreateProviderRequest === generated CreateProviderRequest', () => {
    const check: AssertExact<CreateProviderRequest, components['schemas']['CreateProviderRequest']> = true;
    expect(check).toBe(true);
  });

  it('Route === RouteSummaryResponse', () => {
    const check: AssertExact<Route, components['schemas']['RouteSummaryResponse']> = true;
    expect(check).toBe(true);
  });

  it('RouteConfig === RouteConfigResponse', () => {
    const check: AssertExact<RouteConfig, components['schemas']['RouteConfigResponse']> = true;
    expect(check).toBe(true);
  });

  it('RouteFeatures === generated RouteFeatures', () => {
    const check: AssertExact<RouteFeatures, components['schemas']['RouteFeatures']> = true;
    expect(check).toBe(true);
  });

  it('CreateRouteRequest === generated CreateRouteRequest', () => {
    const check: AssertExact<CreateRouteRequest, components['schemas']['CreateRouteRequest']> = true;
    expect(check).toBe(true);
  });

  it('UpdateRouteRequest === generated UpdateRouteRequest', () => {
    const check: AssertExact<UpdateRouteRequest, components['schemas']['UpdateRouteRequest']> = true;
    expect(check).toBe(true);
  });

  it('CustomHeader === generated CustomHeader', () => {
    const check: AssertExact<CustomHeader, components['schemas']['CustomHeader']> = true;
    expect(check).toBe(true);
  });

  it('ChatLog === ChatLogResponse', () => {
    const check: AssertExact<ChatLog, components['schemas']['ChatLogResponse']> = true;
    expect(check).toBe(true);
  });
});

describe('Dashboard types are bound to generated schemas', () => {
  it('DashboardProject === DashboardProjectResponse', () => {
    const check: AssertExact<DashboardProject, components['schemas']['DashboardProjectResponse']> = true;
    expect(check).toBe(true);
  });

  it('DashboardSummary === DashboardSummaryResponse', () => {
    const check: AssertExact<DashboardSummary, components['schemas']['DashboardSummaryResponse']> = true;
    expect(check).toBe(true);
  });

  it('DuplicateDashboardRequest === generated DuplicateDashboardRequest', () => {
    const check: AssertExact<DuplicateDashboardRequest, components['schemas']['DuplicateDashboardRequest']> = true;
    expect(check).toBe(true);
  });
});

describe('User types are bound to generated schemas', () => {
  it('UserItem === UserResponse', () => {
    const check: AssertExact<UserItem, components['schemas']['UserResponse']> = true;
    expect(check).toBe(true);
  });

  it('InviteUserRequest === generated InviteUserRequest', () => {
    const check: AssertExact<InviteUserRequest, components['schemas']['InviteUserRequest']> = true;
    expect(check).toBe(true);
  });

  it('InviteUserResponse === generated InviteUserResponse', () => {
    const check: AssertExact<InviteUserResponse, components['schemas']['InviteUserResponse']> = true;
    expect(check).toBe(true);
  });

  it('UpdateUserRoleRequest === generated UpdateUserRoleRequest', () => {
    const check: AssertExact<UpdateUserRoleRequest, components['schemas']['UpdateUserRoleRequest']> = true;
    expect(check).toBe(true);
  });

  it('UpdateUserStatusRequest === generated UpdateUserStatusRequest', () => {
    const check: AssertExact<UpdateUserStatusRequest, components['schemas']['UpdateUserStatusRequest']> = true;
    expect(check).toBe(true);
  });
});

describe('Metrics types are bound to generated schemas', () => {
  it('TimeRange === generated TimeRange', () => {
    const check: AssertExact<TimeRange, components['schemas']['TimeRange']> = true;
    expect(check).toBe(true);
  });

  it('MetricResult === generated MetricResult', () => {
    const check: AssertExact<MetricResult, components['schemas']['MetricResult']> = true;
    expect(check).toBe(true);
  });

  it('MetricSeries === generated MetricSeries', () => {
    const check: AssertExact<MetricSeries, components['schemas']['MetricSeries']> = true;
    expect(check).toBe(true);
  });

  it('MetricsResponse === MetricsQueryResponse', () => {
    const check: AssertExact<MetricsResponse, components['schemas']['MetricsQueryResponse']> = true;
    expect(check).toBe(true);
  });

  it('MetricsQuery === MetricsQueryRequest', () => {
    const check: AssertExact<MetricsQuery, components['schemas']['MetricsQueryRequest']> = true;
    expect(check).toBe(true);
  });

  it('MetricInfo === generated MetricInfo', () => {
    const check: AssertExact<MetricInfo, components['schemas']['MetricInfo']> = true;
    expect(check).toBe(true);
  });

  it('MetricsRegistryResponse === generated MetricsRegistryResponse', () => {
    const check: AssertExact<MetricsRegistryResponse, components['schemas']['MetricsRegistryResponse']> = true;
    expect(check).toBe(true);
  });
});
