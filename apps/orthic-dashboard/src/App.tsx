import { useEffect, Suspense, lazy } from 'react';
import { Routes, Route, Navigate } from 'react-router-dom';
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
const MetricsPage = lazy(() =>
  import('@/pages/Metrics').then((m) => ({ default: m.MetricsPage }))
);
const LogsPage = lazy(() =>
  import('@/pages/Logs').then((m) => ({ default: m.LogsPage }))
);
const SettingsPage = lazy(() =>
  import('@/pages/Settings').then((m) => ({ default: m.SettingsPage }))
);
const PlaygroundPage = lazy(() =>
  import('@/pages/Playground').then((m) => ({ default: m.PlaygroundPage }))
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
  const { isAuthenticated, isLoading } = useAuthStore();

  if (isLoading) {
    return (
      <div className="flex h-screen items-center justify-center bg-gray-50 dark:bg-gray-900">
        <div className="text-center">
          <div className="mx-auto h-12 w-12 animate-spin rounded-full border-4 border-primary-200 border-t-primary-600" />
          <p className="mt-4 text-gray-500 dark:text-gray-400">Loading...</p>
        </div>
      </div>
    );
  }

  if (!isAuthenticated) {
    return <Navigate to="/login" replace />;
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
        <Route
          path="metrics"
          element={
            <Suspense fallback={<PageLoader />}>
              <MetricsPage />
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
        {/* Legacy route - redirect to playground */}
        <Route path="synthetic" element={<Navigate to="/playground?tab=synthetic" replace />} />
      </Route>

      {/* Catch all */}
      <Route path="*" element={<Navigate to="/" replace />} />
    </Routes>
    </ThemeProvider>
  );
}

export default App;
