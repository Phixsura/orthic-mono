import { Outlet } from 'react-router-dom';
import { Sidebar } from './Sidebar';
import { Header } from './Header';
import { ErrorBoundary } from '@/components/ErrorBoundary';

export function Layout() {
  return (
    <div className="h-screen bg-slate-50 font-sans text-slate-900 flex overflow-hidden">
      {/* Sidebar - Fixed */}
      <Sidebar />

      {/* Main Content Area */}
      <div className="flex-1 flex flex-col min-w-0 h-screen">
        {/* Header - Fixed at top */}
        <Header />

        {/* Scrollable Content */}
        <main className="flex-1 p-6 overflow-y-auto bg-slate-50">
          <ErrorBoundary>
            <Outlet />
          </ErrorBoundary>
        </main>
      </div>
    </div>
  );
}
