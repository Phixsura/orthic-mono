/**
 * ID Generator - Standardized ID generation matching backend format
 *
 * Backend ID format: {prefix}_{16 chars lowercase alphanumeric}
 * Examples:
 * - Dashboard: db_abc123xyz456def
 * - DashboardProject: dp_abc123xyz456def
 * - DashboardVersion: dv_abc123xyz456def
 * - Panel: pn_abc123xyz456def
 * - Row: rw_abc123xyz456def
 * - Query: qy_abc123xyz456def
 * - Annotation: an_abc123xyz456def
 * - Variable: vr_abc123xyz456def
 * - Link: lk_abc123xyz456def
 * - Alert: al_abc123xyz456def
 */

/**
 * ID Prefix enum matching backend IdPrefix
 */
export enum IdPrefix {
  Dashboard = 'db_',
  DashboardProject = 'dp_',
  DashboardVersion = 'dv_',
  Panel = 'pn_',
  Row = 'rw_',
  Query = 'qy_',
  Annotation = 'an_',
  Variable = 'vr_',
  Link = 'lk_',
  Alert = 'al_',
}

/**
 * Lowercase alphanumeric alphabet (36 characters)
 */
const ALPHABET = 'abcdefghijklmnopqrstuvwxyz0123456789';

/**
 * Generate a random string of specified length using lowercase alphanumeric
 */
function generateRandomString(length: number): string {
  const chars: string[] = [];
  for (let i = 0; i < length; i++) {
    chars.push(ALPHABET[Math.floor(Math.random() * ALPHABET.length)]);
  }
  return chars.join('');
}

/**
 * Generate a standardized ID with the given prefix
 * Format: {prefix}{16 chars lowercase alphanumeric}
 *
 * Note: This generates client-side IDs that are replaced by server-generated IDs
 * when the entity is persisted. The format matches the server format for consistency.
 */
export function genId(prefix: IdPrefix): string {
  return `${prefix}${generateRandomString(16)}`;
}

/**
 * Generate a dashboard ID
 */
export function genDashboardId(): string {
  return genId(IdPrefix.Dashboard);
}

/**
 * Generate a dashboard project ID
 */
export function genDashboardProjectId(): string {
  return genId(IdPrefix.DashboardProject);
}

/**
 * Generate a panel ID
 */
export function genPanelId(): string {
  return genId(IdPrefix.Panel);
}

/**
 * Generate a row ID
 */
export function genRowId(): string {
  return genId(IdPrefix.Row);
}

/**
 * Generate a query ID
 */
export function genQueryId(): string {
  return genId(IdPrefix.Query);
}

/**
 * Generate an annotation ID
 */
export function genAnnotationId(): string {
  return genId(IdPrefix.Annotation);
}

/**
 * Generate a variable ID
 */
export function genVariableId(): string {
  return genId(IdPrefix.Variable);
}

/**
 * Generate a link ID
 */
export function genLinkId(): string {
  return genId(IdPrefix.Link);
}

/**
 * Generate an alert ID
 */
export function genAlertId(): string {
  return genId(IdPrefix.Alert);
}

/**
 * Check if an ID matches the expected format for a given prefix
 */
export function isValidId(id: string, prefix: IdPrefix): boolean {
  if (!id.startsWith(prefix)) return false;
  const suffix = id.slice(prefix.length);
  if (suffix.length !== 16) return false;
  return /^[a-z0-9]+$/.test(suffix);
}

/**
 * Extract prefix from an ID
 */
export function getIdPrefix(id: string): IdPrefix | null {
  for (const prefix of Object.values(IdPrefix)) {
    if (id.startsWith(prefix)) {
      return prefix as IdPrefix;
    }
  }
  return null;
}

/**
 * Check if an ID is a legacy format (timestamp-based)
 */
export function isLegacyId(id: string): boolean {
  return (
    id.startsWith('dashboard-') ||
    id.startsWith('panel-') ||
    id.startsWith('row-') ||
    id.startsWith('query-') ||
    id.startsWith('project-')
  );
}

/**
 * Migrate a legacy ID to the new format
 * Note: This generates a new ID, which means references to the old ID will break.
 * Use with caution - typically only during data migration.
 */
export function migrateLegacyId(legacyId: string): string {
  if (legacyId.startsWith('dashboard-')) {
    return genDashboardId();
  }
  if (legacyId.startsWith('panel-')) {
    return genPanelId();
  }
  if (legacyId.startsWith('row-')) {
    return genRowId();
  }
  if (legacyId.startsWith('query-')) {
    return genQueryId();
  }
  if (legacyId.startsWith('project-')) {
    return genDashboardProjectId();
  }
  // Return original if not recognized
  return legacyId;
}
