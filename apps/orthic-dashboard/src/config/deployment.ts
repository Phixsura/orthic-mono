/**
 * Deployment Configuration
 *
 * Provides deployment mode detection and feature flags.
 */

export type DeploymentMode = 'private' | 'cloud';

/**
 * Get current deployment mode
 * - 'private': Private deployment (self-hosted) - enables Grafana export
 * - 'cloud': Cloud service mode - disables Grafana export
 */
export function getDeploymentMode(): DeploymentMode {
  const mode = import.meta.env.VITE_DEPLOYMENT_MODE;
  if (mode === 'cloud') return 'cloud';
  // Default to 'private' for backward compatibility
  return 'private';
}

/**
 * Check if current deployment is private (self-hosted)
 */
export function isPrivateDeployment(): boolean {
  return getDeploymentMode() === 'private';
}

/**
 * Check if Grafana export feature is enabled
 * Only available in private deployments
 */
export function isGrafanaExportEnabled(): boolean {
  return isPrivateDeployment();
}
