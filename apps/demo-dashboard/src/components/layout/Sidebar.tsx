import { useState } from 'react'
import { motion, AnimatePresence } from 'framer-motion'
import {
  LayoutDashboard,
  Server,
  MessageSquare,
  CreditCard,
  Building2,
  Shield,
  Settings,
  UserCog,
  LogOut,
  ChevronDown,
  Activity,
  Crown,
  Users,
  Briefcase,
  BarChart3,
  ShieldCheck,
  FileText,
  Command,
} from 'lucide-react'
import { cn } from '@/lib/utils'
import { useUser } from '@/contexts/UserContext'
import { useTheme } from '@/contexts/ThemeContext'
import { ThemeToggleButton } from '@/components/ui/ThemePalette'

interface SidebarProps {
  currentView: string
  onNavigate: (view: string) => void
  userRole?: 'executive' | 'manager' | 'employee'
}

interface NavItem {
  id: string
  label: string
  icon: React.ElementType
  children?: { id: string; label: string }[]
  roles?: ('executive' | 'manager' | 'employee')[]
}

const getNavigation = (): { section: string; items: NavItem[] }[] => [
  {
    section: 'Dashboard',
    items: [
      { id: 'overview', label: '概览', icon: LayoutDashboard },
      { id: 'ops-dashboard', label: '运营仪表盘', icon: Activity },
      { id: 'analytics', label: '分析中心', icon: BarChart3 },
    ],
  },
  {
    section: '开发与管理',
    items: [
      {
        id: 'api',
        label: 'API 管理',
        icon: Server,
        children: [
          { id: 'api-keys', label: 'API Keys' },
          { id: 'endpoints', label: 'Endpoints' },
          { id: 'providers', label: 'Providers' },
        ],
      },
      {
        id: 'prompts-menu',
        label: 'Prompt 管理',
        icon: FileText,
        children: [
          { id: 'prompts', label: '模板库' },
          { id: 'prompt-partials', label: 'Partials' },
          { id: 'prompt-eval', label: '测评' },
        ],
      },
      { id: 'guardrails', label: 'Guardrails', icon: ShieldCheck },
      { id: 'playground', label: 'Playground', icon: MessageSquare },
    ],
  },
  {
    section: '运营与安全',
    items: [
      { id: 'cost', label: '成本中心', icon: CreditCard },
      { id: 'monitoring', label: '自定义监控', icon: Activity },
      { id: 'org', label: '组织管理', icon: Building2, roles: ['executive', 'manager'] },
      { id: 'security', label: '安全中心', icon: Shield, roles: ['executive', 'manager'] },
    ],
  },
  {
    section: '设置',
    items: [
      { id: 'settings', label: '系统设置', icon: Settings, roles: ['executive'] },
      { id: 'personal', label: '个人设置', icon: UserCog },
    ],
  },
]

const roleConfig = {
  executive: { label: '高管', icon: Crown, gradient: 'from-amber-400 to-orange-500' },
  manager: { label: '部门负责人', icon: Briefcase, gradient: 'from-violet-400 to-purple-500' },
  employee: { label: '员工', icon: Users, gradient: 'from-emerald-400 to-teal-500' },
}

export function Sidebar({ currentView, onNavigate, userRole = 'employee' }: SidebarProps) {
  const { user, logout } = useUser()
  const { theme } = useTheme()
  const [expanded, setExpanded] = useState<Record<string, boolean>>({ api: true })

  const navigation = getNavigation()

  const toggleExpand = (id: string) => {
    setExpanded((prev) => ({ ...prev, [id]: !prev[id] }))
  }

  const isActive = (id: string, children?: { id: string }[]) => {
    if (currentView === id) return true
    if (children) return children.some((child) => currentView === child.id)
    return false
  }

  const canAccess = (item: NavItem) => {
    if (!item.roles) return true
    return item.roles.includes(userRole)
  }

  const RoleIcon = roleConfig[userRole].icon

  return (
    <div className={cn('w-64 h-full flex flex-col p-4 z-20 relative', theme.sidebar_bg)}>
      {/* Brand */}
      <div className="mb-8 px-2 flex items-center gap-3">
        <div
          className={cn(
            'w-9 h-9 rounded-xl bg-gradient-to-br flex items-center justify-center text-white shadow-lg shadow-black/10 transition-colors duration-500',
            theme.accent_gradient
          )}
        >
          <Command size={18} />
        </div>
        <div>
          <div className={cn('text-sm font-bold', theme.text_primary)}>Orthic</div>
          <div className={cn('text-[10px] font-medium uppercase tracking-wider', theme.text_secondary)}>
            AI Gateway
          </div>
        </div>
      </div>

      {/* User Info */}
      {user && (
        <div
          className={cn(
            'mx-1 mb-5 p-3 rounded-2xl backdrop-blur-sm transition-colors duration-300',
            theme.mode === 'light' ? 'bg-white/40 border border-white/60' : 'bg-white/5 border border-white/10'
          )}
        >
          <div className="flex items-center gap-3">
            <div
              className={cn(
                'w-10 h-10 rounded-xl flex items-center justify-center text-white font-bold text-sm bg-gradient-to-br shadow-lg',
                roleConfig[userRole].gradient
              )}
            >
              {user.name[0]}
            </div>
            <div className="flex-1 min-w-0">
              <p className={cn('text-sm font-semibold truncate', theme.text_primary)}>{user.name}</p>
              <div className="flex items-center gap-1.5 mt-0.5">
                <RoleIcon size={11} className={theme.text_tertiary} />
                <span className={cn('text-[10px]', theme.text_tertiary)}>{roleConfig[userRole].label}</span>
              </div>
            </div>
          </div>
          <p className={cn('text-[10px] mt-2.5 truncate pl-[52px]', theme.text_tertiary)}>{user.dept}</p>
        </div>
      )}

      {/* Navigation */}
      <nav className="flex-1 px-1 py-2 overflow-y-auto no-scrollbar">
        {navigation.map((group) => {
          const visibleItems = group.items.filter(canAccess)
          if (visibleItems.length === 0) return null

          return (
            <div key={group.section} className="mb-5">
              <p className={cn('px-3 mb-2 text-[9px] font-bold uppercase tracking-widest', theme.text_tertiary)}>
                {group.section}
              </p>
              <div className="space-y-0.5">
                {visibleItems.map((item) => {
                  const Icon = item.icon
                  const active = isActive(item.id, item.children)
                  const isExpanded = expanded[item.id]

                  return (
                    <div key={item.id}>
                      <button
                        onClick={() => {
                          if (item.children) {
                            toggleExpand(item.id)
                          } else {
                            onNavigate(item.id)
                          }
                        }}
                        className={cn(
                          'w-full flex items-center justify-between px-3 py-2.5 rounded-xl text-sm font-medium transition-all duration-300',
                          active ? theme.sidebar_item_active : cn(theme.text_secondary, theme.sidebar_item_hover)
                        )}
                      >
                        <div className="flex items-center gap-3">
                          <Icon size={17} className={cn('transition-colors', active ? 'text-inherit' : theme.text_tertiary)} />
                          <span>{item.label}</span>
                        </div>
                        {item.children && (
                          <motion.div
                            animate={{ rotate: isExpanded ? 180 : 0 }}
                            transition={{ duration: 0.2 }}
                            className={theme.text_tertiary}
                          >
                            <ChevronDown size={14} />
                          </motion.div>
                        )}
                      </button>

                      {/* Submenu */}
                      <AnimatePresence>
                        {item.children && isExpanded && (
                          <motion.div
                            initial={{ height: 0, opacity: 0 }}
                            animate={{ height: 'auto', opacity: 1 }}
                            exit={{ height: 0, opacity: 0 }}
                            transition={{ duration: 0.2, ease: [0.25, 0.1, 0.25, 1] }}
                            className="overflow-hidden"
                          >
                            <div
                              className={cn(
                                'mt-1 ml-5 pl-4 space-y-0.5',
                                theme.mode === 'light' ? 'border-l border-zinc-200' : 'border-l border-white/10'
                              )}
                            >
                              {item.children.map((child) => (
                                <button
                                  key={child.id}
                                  onClick={() => onNavigate(child.id)}
                                  className={cn(
                                    'w-full flex items-center gap-2.5 px-3 py-2 rounded-lg text-sm transition-all duration-200',
                                    currentView === child.id
                                      ? cn(theme.accent_color, 'font-medium', theme.mode === 'light' ? 'bg-white/60' : 'bg-white/5')
                                      : cn(theme.text_tertiary, theme.sidebar_item_hover)
                                  )}
                                >
                                  <span
                                    className={cn(
                                      'w-1.5 h-1.5 rounded-full transition-colors duration-200',
                                      currentView === child.id
                                        ? theme.accent_bg
                                        : theme.mode === 'light'
                                        ? 'bg-zinc-300'
                                        : 'bg-zinc-600'
                                    )}
                                  />
                                  {child.label}
                                </button>
                              ))}
                            </div>
                          </motion.div>
                        )}
                      </AnimatePresence>
                    </div>
                  )
                })}
              </div>
            </div>
          )
        })}
      </nav>

      {/* Footer */}
      <div className="mt-auto space-y-2">
        <ThemeToggleButton />

        <div className={cn('flex items-center gap-3 px-3 py-3 border-t mt-2', theme.border_base)}>
          <img
            src="https://api.dicebear.com/7.x/notionists/svg?seed=Felix"
            alt="User"
            className={cn(
              'w-8 h-8 rounded-full shadow-sm ring-1',
              theme.mode === 'light' ? 'bg-white ring-black/5' : 'bg-zinc-800 ring-white/10'
            )}
          />
          <div className="flex-1 min-w-0">
            <div className={cn('text-xs font-bold', theme.text_primary)}>{user?.name || 'User'}</div>
            <div className={cn('text-[10px]', theme.text_secondary)}>Pro Plan</div>
          </div>
          <button
            onClick={logout}
            className={cn('p-1.5 rounded-lg transition-colors', theme.text_tertiary, theme.sidebar_item_hover)}
          >
            <LogOut size={14} />
          </button>
        </div>
      </div>
    </div>
  )
}
