import { useState } from 'react'

import { UserProvider, useUser } from '@/contexts/UserContext'
import { ThemeProvider, useTheme } from '@/contexts/ThemeContext'
import { Sidebar } from '@/components/layout/Sidebar'
import { Header } from '@/components/layout/Header'
import { ErrorBoundary } from '@/components/ErrorBoundary'
import { cn } from '@/lib/utils'
import {
  Login,
  Overview,
  ApiKeys,
  Endpoints,
  EndpointDetail,
  Providers,
  CostCenter,
  OrgManagement,
  SecurityCenter,
  SystemSettings,
  PersonalSettings,
  Playground,
  Monitoring,
  Analytics,
  Guardrails,
  Prompts,
  OperationsDashboard,
} from '@/components/pages'

type View =
  | 'overview'
  | 'ops-dashboard'
  | 'api-keys'
  | 'endpoints'
  | 'endpoint-detail'
  | 'providers'
  | 'playground'
  | 'cost'
  | 'monitoring'
  | 'org'
  | 'security'
  | 'settings'
  | 'personal'
  | 'analytics'
  | 'guardrails'
  | 'prompts'
  | 'prompt-partials'
  | 'prompt-eval'

function AppContent() {
  const { user, login, isAuthenticated } = useUser()
  const { theme } = useTheme()
  const [currentView, setCurrentView] = useState<View>('overview')
  const [selectedEndpointId, setSelectedEndpointId] = useState<string | null>(null)
  const [promptSubView, setPromptSubView] = useState<'library' | 'partials' | 'eval'>('library')

  // Show login page if not authenticated
  if (!isAuthenticated) {
    return <Login onLogin={login} />
  }

  const handleViewEndpoint = (endpointId: string) => {
    setSelectedEndpointId(endpointId)
    setCurrentView('endpoint-detail')
  }

  const handleBackFromEndpoint = () => {
    setSelectedEndpointId(null)
    setCurrentView('endpoints')
  }

  const handlePromptNavigation = (subView: 'library' | 'partials' | 'eval') => {
    setPromptSubView(subView)
    setCurrentView('prompts')
  }

  const renderContent = () => {
    switch (currentView) {
      case 'overview':
        return <Overview />
      case 'ops-dashboard':
        return <OperationsDashboard />
      case 'api-keys':
        return <ApiKeys />
      case 'endpoints':
        return <Endpoints onViewDetail={handleViewEndpoint} />
      case 'endpoint-detail':
        return selectedEndpointId ? (
          <EndpointDetail endpointId={selectedEndpointId} onBack={handleBackFromEndpoint} />
        ) : (
          <Endpoints onViewDetail={handleViewEndpoint} />
        )
      case 'providers':
        return <Providers />
      case 'cost':
        return <CostCenter />
      case 'playground':
        return <Playground />
      case 'monitoring':
        return <Monitoring />
      case 'org':
        return <OrgManagement />
      case 'security':
        return <SecurityCenter />
      case 'settings':
        return <SystemSettings />
      case 'personal':
        return <PersonalSettings />
      case 'analytics':
        return <Analytics />
      case 'guardrails':
        return <Guardrails />
      case 'prompts':
      case 'prompt-partials':
      case 'prompt-eval':
        return <Prompts activeTab={promptSubView} onTabChange={setPromptSubView} />
      default:
        return <Overview />
    }
  }

  return (
    <div
      className={cn('flex h-screen overflow-hidden transition-colors duration-500', theme.app_bg)}
      style={theme.app_bg_style || {}}
    >
      {/* Sidebar */}
      <Sidebar
        currentView={currentView}
        onNavigate={(view) => setCurrentView(view as View)}
        userRole={user?.role}
      />

      {/* Main Content - Floating Card Style */}
      <main className="flex-1 p-3 pl-0 overflow-hidden">
        <div
          className={cn(
            'h-full rounded-[24px] overflow-hidden flex flex-col transition-all duration-500',
            theme.card_bg,
            theme.shadow_card
          )}
        >
          <Header />
          <div className="flex-1 overflow-y-auto">
            <div className="max-w-7xl mx-auto px-8 py-8">
              <ErrorBoundary key={currentView}>{renderContent()}</ErrorBoundary>
            </div>
          </div>
        </div>
      </main>
    </div>
  )
}

export default function App() {
  return (
    <ThemeProvider>
      <UserProvider>
        <AppContent />
      </UserProvider>
    </ThemeProvider>
  )
}
