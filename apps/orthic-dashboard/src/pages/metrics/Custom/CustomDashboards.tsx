/**
 * CustomDashboards - Entry point for user-created dashboards
 *
 * Provides navigation outlet for:
 * - Project list view
 * - Dashboard list within a project
 * - Dashboard view/edit
 */

import { Outlet } from 'react-router-dom';

export function CustomDashboards() {
  return (
    <div className="h-full overflow-auto">
      <Outlet />
    </div>
  );
}
