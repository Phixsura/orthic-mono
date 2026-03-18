import { useEffect, Suspense, lazy } from 'react';
import { Routes, Route, Navigate } from 'react-router-dom';
import { useTranslation } from 'react-i18next';
import { useAuthStore } from '@/stores/auth';
import { ThemeProvider } from '@/contexts/ThemeContext';
import { Layout } from '@/components/layout';
import { LoginPage, RegisterPage, ForgotPasswordPage } from '@/pages';

// Lazy load pages for code splitting
const GatewayPage = lazy(() =>
  import('@/pages/Gateway').then((m) => ({ default: m.GatewayPage }))
);
const RouteCreatePage = lazy(() =>
  import('@/pages/RouteCreate').then((m) => ({ default: m.RouteCreatePage }))
);
const RouteEditPage = lazy(() =>
  import('@/pages/RouteEdit').then((m) => ({ default: m.RouteEditPage }))
);
const RouteVersionCreatePage = lazy(() =>
  import('@/pages/RouteVersionCreate').then((m) => ({ default: m.RouteVersionCreatePage }))
);
const ApiKeyCreatePage = lazy(() =>
  import('@/pages/ApiKeyCreate').then((m) => ({ default: m.ApiKeyCreatePage }))
);
const ApiKeyEditPage = lazy(() =>
  import('@/pages/ApiKeyEdit').then((m) => ({ default: m.ApiKeyEditPage }))
);
const ProviderCreatePage = lazy(() =>
  import('@/pages/ProviderCreate').then((m) => ({ default: m.ProviderCreatePage }))
);
const ProviderEditPage = lazy(() =>
  import('@/pages/ProviderEdit').then((m) => ({ default: m.ProviderEditPage }))
);
// New Metrics page with dual-entry system
const MetricsPage = lazy(() =>
  import('@/pages/metrics/MetricsPage').then((m) => ({ default: m.MetricsPage }))
);
const BuiltInDashboards = lazy(() =>
  import('@/pages/metrics/BuiltIn/BuiltInDashboards').then((m) => ({ default: m.BuiltInDashboards }))
);
const CustomDashboards = lazy(() =>
  import('@/pages/metrics/Custom/CustomDashboards').then((m) => ({ default: m.CustomDashboards }))
);
const ProjectList = lazy(() =>
  import('@/pages/metrics/Custom/ProjectList').then((m) => ({ default: m.ProjectList }))
);
const DashboardList = lazy(() =>
  import('@/pages/metrics/Custom/DashboardList').then((m) => ({ default: m.DashboardList }))
);
const DashboardView = lazy(() =>
  import('@/pages/metrics/Custom/DashboardViewGrid').then((m) => ({ default: m.DashboardViewGrid }))
);
const MetricsExplorerPage = lazy(() =>
  import('@/pages/MetricsExplorer').then((m) => ({ default: m.MetricsExplorerPage }))
);
const LogsPage = lazy(() =>
  import('@/pages/Logs').then((m) => ({ default: m.LogsPage }))
);
const SessionsPage = lazy(() =>
  import('@/pages/Sessions').then((m) => ({ default: m.SessionsPage }))
);
// SessionDetailPage no longer needed – detail is shown inline in Sessions page
const SettingsPage = lazy(() =>
  import('@/pages/Settings').then((m) => ({ default: m.SettingsPage }))
);
const PlaygroundPage = lazy(() =>
  import('@/pages/Playground').then((m) => ({ default: m.PlaygroundPage }))
);
const WebhooksPage = lazy(() =>
  import('@/pages/Webhooks').then((m) => ({ default: m.WebhooksPage }))
);
const AuditLogPage = lazy(() =>
  import('@/pages/AuditLog').then((m) => ({ default: m.AuditLogPage }))
);
const AlertsPage = lazy(() =>
  import('@/pages/Alerts').then((m) => ({ default: m.AlertsPage }))
);
const UsersPage = lazy(() =>
  import('@/pages/Users').then((m) => ({ default: m.UsersPage }))
);
const ModelCatalogPage = lazy(() =>
  import('@/pages/ModelCatalog').then((m) => ({ default: m.ModelCatalogPage }))
);
const BudgetPage = lazy(() =>
  import('@/pages/Budget').then((m) => ({ default: m.BudgetPage }))
);
const PromptTemplatesPage = lazy(() =>
  import('@/pages/PromptTemplates').then((m) => ({ default: m.PromptTemplatesPage }))
);
const NotFoundPage = lazy(() =>
  import('@/pages/NotFound').then((m) => ({ default: m.NotFoundPage }))
);

// Loading component
function PageLoader() {
  return (
    <div className="flex h-64 items-center justify-center">
      <div className="h-8 w-8 animate-spin rounded-full border-4 border-primary-200 border-t-primary-600" />
    </div>
  );
}

// Protected route wrapper
function ProtectedRoute({ children }: { children: React.ReactNode }) {
  const { t } = useTranslation();
  const { isAuthenticated, isLoading } = useAuthStore();

  if (isLoading) {
    return (
      <div className="flex h-screen items-center justify-center bg-gray-50 dark:bg-gray-900">
        <div className="text-center">
          <div className="mx-auto h-12 w-12 animate-spin rounded-full border-4 border-primary-200 border-t-primary-600" />
          <p className="mt-4 text-gray-500 dark:text-gray-400">{t('common.loading')}</p>
        </div>
      </div>
    );
  }

  if (!isAuthenticated) {
    return <Navigate to="/login" replace />;
  }

  return <>{children}</>;
}

// Role-based route guard for admin-only pages.
// Checks the user's organization role (from Organization.role) since
// the User type itself does not carry a role field.
// If the backend adds a user-level role field in the future, update this
// component to check that instead of (or in addition to) the org role.
function RoleProtectedRoute({
  children,
  allowedRoles,
}: {
  children: React.ReactNode;
  allowedRoles: Array<'owner' | 'admin' | 'member'>;
}) {
  const { currentOrganization } = useAuthStore();
  const orgRole = currentOrganization?.role;

  if (orgRole && !allowedRoles.includes(orgRole)) {
    return <Navigate to="/metrics" replace />;
  }

  return <>{children}</>;
}

// Public route wrapper (redirect to dashboard if already logged in)
function PublicRoute({ children }: { children: React.ReactNode }) {
  const { isAuthenticated, isLoading } = useAuthStore();

  if (isLoading) {
    return (
      <div className="flex h-screen items-center justify-center bg-gray-50 dark:bg-gray-900">
        <div className="h-12 w-12 animate-spin rounded-full border-4 border-primary-200 border-t-primary-600" />
      </div>
    );
  }

  if (isAuthenticated) {
    return <Navigate to="/metrics" replace />;
  }

  return <>{children}</>;
}

function App() {
  const initialize = useAuthStore((state) => state.initialize);

  // Initialize auth state on app load
  useEffect(() => {
    initialize();
  }, [initialize]);

  return (
    <ThemeProvider>
    <Routes>
      {/* Public routes */}
      <Route
        path="/login"
        element={
          <PublicRoute>
            <LoginPage />
          </PublicRoute>
        }
      />
      <Route
        path="/register"
        element={
          <PublicRoute>
            <RegisterPage />
          </PublicRoute>
        }
      />
      <Route
        path="/forgot-password"
        element={
          <PublicRoute>
            <ForgotPasswordPage />
          </PublicRoute>
        }
      />

      {/* Protected routes */}
      <Route
        path="/"
        element={
          <ProtectedRoute>
            <Layout />
          </ProtectedRoute>
        }
      >
        <Route index element={<Navigate to="/metrics" replace />} />
        <Route
          path="gateway"
          element={
            <Suspense fallback={<PageLoader />}>
              <GatewayPage />
            </Suspense>
          }
        />
        <Route
          path="gateway/routes/create"
          element={
            <Suspense fallback={<PageLoader />}>
              <RouteCreatePage />
            </Suspense>
          }
        />
        <Route
          path="gateway/routes/:id"
          element={
            <Suspense fallback={<PageLoader />}>
              <RouteEditPage />
            </Suspense>
          }
        />
        <Route
          path="gateway/routes/:id/versions/create"
          element={
            <Suspense fallback={<PageLoader />}>
              <RouteVersionCreatePage />
            </Suspense>
          }
        />
        <Route
          path="gateway/api-keys/create"
          element={
            <Suspense fallback={<PageLoader />}>
              <ApiKeyCreatePage />
            </Suspense>
          }
        />
        <Route
          path="gateway/api-keys/:id/edit"
          element={
            <Suspense fallback={<PageLoader />}>
              <ApiKeyEditPage />
            </Suspense>
          }
        />
        <Route
          path="gateway/providers/create"
          element={
            <Suspense fallback={<PageLoader />}>
              <ProviderCreatePage />
            </Suspense>
          }
        />
        <Route
          path="gateway/providers/:id"
          element={
            <Suspense fallback={<PageLoader />}>
              <ProviderEditPage />
            </Suspense>
          }
        />
        {/* Legacy routes - redirect to gateway */}
        <Route path="api-keys" element={<Navigate to="/gateway?tab=api-keys" replace />} />
        <Route path="routes" element={<Navigate to="/gateway?tab=routes" replace />} />
        <Route path="routes/create" element={<Navigate to="/gateway/routes/create" replace />} />
        <Route path="providers" element={<Navigate to="/gateway?tab=providers" replace />} />

        {/* Metrics with dual-entry system */}
        <Route
          path="metrics"
          element={
            <Suspense fallback={<PageLoader />}>
              <MetricsPage />
            </Suspense>
          }
        >
          {/* Built-in dashboards */}
          <Route
            path="builtin"
            element={
              <Suspense fallback={<PageLoader />}>
                <BuiltInDashboards />
              </Suspense>
            }
          />

          {/* Custom dashboards */}
          <Route
            path="custom"
            element={
              <Suspense fallback={<PageLoader />}>
                <CustomDashboards />
              </Suspense>
            }
          >
            <Route
              index
              element={
                <Suspense fallback={<PageLoader />}>
                  <ProjectList />
                </Suspense>
              }
            />
            <Route
              path=":projectId"
              element={
                <Suspense fallback={<PageLoader />}>
                  <DashboardList />
                </Suspense>
              }
            />
            <Route
              path=":projectId/:dashboardId"
              element={
                <Suspense fallback={<PageLoader />}>
                  <DashboardView />
                </Suspense>
              }
            />
          </Route>
        </Route>

        {/* Metrics Explorer (Panel editor) */}
        <Route
          path="metrics/explorer"
          element={
            <Suspense fallback={<PageLoader />}>
              <MetricsExplorerPage />
            </Suspense>
          }
        />

        {/* Legacy route - redirect usage to metrics */}
        <Route path="usage" element={<Navigate to="/metrics" replace />} />
        <Route
          path="logs"
          element={
            <Suspense fallback={<PageLoader />}>
              <LogsPage />
            </Suspense>
          }
        />
        <Route
          path="sessions"
          element={
            <Suspense fallback={<PageLoader />}>
              <SessionsPage />
            </Suspense>
          }
        />
        {/* Legacy: session detail is now inline in the sessions list page */}
        <Route path="sessions/:id" element={<Navigate to="/sessions" replace />} />
        <Route
          path="settings"
          element={
            <Suspense fallback={<PageLoader />}>
              <SettingsPage />
            </Suspense>
          }
        />
        <Route
          path="playground"
          element={
            <Suspense fallback={<PageLoader />}>
              <PlaygroundPage />
            </Suspense>
          }
        />
        <Route
          path="webhooks"
          element={
            <Suspense fallback={<PageLoader />}>
              <WebhooksPage />
            </Suspense>
          }
        />
        <Route
          path="audit-log"
          element={
            <RoleProtectedRoute allowedRoles={['owner', 'admin']}>
              <Suspense fallback={<PageLoader />}>
                <AuditLogPage />
              </Suspense>
            </RoleProtectedRoute>
          }
        />
        <Route
          path="alerts"
          element={
            <Suspense fallback={<PageLoader />}>
              <AlertsPage />
            </Suspense>
          }
        />
        <Route
          path="users"
          element={
            <RoleProtectedRoute allowedRoles={['owner', 'admin']}>
              <Suspense fallback={<PageLoader />}>
                <UsersPage />
              </Suspense>
            </RoleProtectedRoute>
          }
        />
        <Route
          path="model-catalog"
          element={
            <Suspense fallback={<PageLoader />}>
              <ModelCatalogPage />
            </Suspense>
          }
        />
        <Route
          path="budget"
          element={
            <Suspense fallback={<PageLoader />}>
              <BudgetPage />
            </Suspense>
          }
        />
        <Route
          path="prompts"
          element={
            <Suspense fallback={<PageLoader />}>
              <PromptTemplatesPage />
            </Suspense>
          }
        />
        {/* Legacy route */}
        <Route path="synthetic" element={<Navigate to="/playground" replace />} />
      </Route>

      {/* 404 catch-all */}
      <Route
        path="*"
        element={
          <Suspense fallback={<PageLoader />}>
            <NotFoundPage />
          </Suspense>
        }
      />
    </Routes>
    </ThemeProvider>
  );
}

export default App;
