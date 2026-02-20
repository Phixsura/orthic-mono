import React from 'react'
import { Bell, ChevronDown, Search, Command } from 'lucide-react'
import { cn } from '@/lib/utils'
import { useTheme } from '@/contexts/ThemeContext'

interface HeaderProps {
  className?: string
}

export function Header({ className }: HeaderProps) {
  const { theme } = useTheme()

  return (
    <header
      className={cn(
        'h-16 flex items-center justify-between px-8 sticky top-0 z-20 transition-colors duration-300',
        theme.mode === 'light' ? 'border-b border-zinc-200/40' : 'border-b border-white/5',
        className
      )}
    >
      {/* Left: Organization Switcher */}
      <div className="flex items-center gap-4">
        <button
          className={cn(
            'flex items-center gap-2 px-3 py-2 text-sm rounded-lg transition-colors',
            theme.text_primary,
            theme.sidebar_item_hover
          )}
        >
          <div
            className={cn(
              'w-6 h-6 rounded-md bg-gradient-to-br flex items-center justify-center text-white text-xs font-bold shadow-sm',
              theme.accent_gradient
            )}
          >
            A
          </div>
          <span className="font-medium">Acme Corp</span>
          <ChevronDown size={14} className={theme.text_tertiary} />
        </button>
      </div>

      {/* Center: Search (Optional) */}
      <div className="hidden lg:flex items-center">
        <button
          className={cn(
            'flex items-center gap-3 px-4 py-2 rounded-xl transition-colors w-72',
            theme.mode === 'light'
              ? 'bg-zinc-100 hover:bg-zinc-200 text-zinc-500'
              : 'bg-white/5 hover:bg-white/10 text-zinc-400'
          )}
        >
          <Search size={16} />
          <span className="text-sm">搜索...</span>
          <div className={cn('ml-auto flex items-center gap-1 text-xs', theme.text_tertiary)}>
            <Command size={12} />
            <span>K</span>
          </div>
        </button>
      </div>

      {/* Right: Actions & Profile */}
      <div className="flex items-center gap-4">
        {/* Notifications */}
        <button
          className={cn(
            'relative p-2 rounded-lg transition-colors',
            theme.text_secondary,
            theme.sidebar_item_hover
          )}
        >
          <Bell size={20} />
          <span className="absolute top-1.5 right-1.5 w-2 h-2 bg-rose-500 rounded-full" />
        </button>

        {/* Profile */}
        <button
          className={cn('flex items-center gap-3 p-1.5 pr-3 rounded-lg transition-colors', theme.sidebar_item_hover)}
        >
          <img
            src="https://api.dicebear.com/7.x/avataaars/svg?seed=zhang&backgroundColor=b6e3f4"
            alt="User"
            className={cn(
              'w-8 h-8 rounded-full border-2 shadow-sm',
              theme.mode === 'light' ? 'border-white' : 'border-zinc-700'
            )}
          />
          <div className="hidden sm:block text-left">
            <p className={cn('text-sm font-medium', theme.text_primary)}>张伟</p>
            <p className={cn('text-xs', theme.text_secondary)}>管理员</p>
          </div>
          <ChevronDown size={14} className={cn('hidden sm:block', theme.text_tertiary)} />
        </button>
      </div>
    </header>
  )
}
