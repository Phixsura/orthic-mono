import React from 'react'
import { motion } from 'framer-motion'
import { cn } from '@/lib/utils'

interface Tab {
  id: string
  label: string
  icon?: React.ReactNode
  count?: number
}

interface TabsProps {
  tabs: Tab[]
  activeTab: string
  onChange: (tabId: string) => void
  variant?: 'pills' | 'underline' | 'buttons'
  className?: string
}

export function Tabs({ tabs, activeTab, onChange, variant = 'pills', className }: TabsProps) {
  if (variant === 'underline') {
    return <UnderlineTabs tabs={tabs} activeTab={activeTab} onChange={onChange} className={className} />
  }

  if (variant === 'buttons') {
    return <ButtonTabs tabs={tabs} activeTab={activeTab} onChange={onChange} className={className} />
  }

  return (
    <div className={cn('flex bg-ink-100/80 p-1 rounded-xl', className)}>
      {tabs.map((tab) => {
        const isActive = tab.id === activeTab
        return (
          <button
            key={tab.id}
            onClick={() => onChange(tab.id)}
            className={cn(
              'relative flex-1 flex items-center justify-center gap-2 px-4 py-2 text-sm font-medium rounded-lg',
              'transition-colors duration-200 ease-apple',
              isActive ? 'text-ink-900' : 'text-ink-500 hover:text-ink-700'
            )}
          >
            {isActive && (
              <motion.div
                layoutId="activeTab"
                className="absolute inset-0 bg-white shadow-sm rounded-lg"
                transition={{ type: 'spring', stiffness: 400, damping: 30 }}
              />
            )}
            <span className="relative z-10 flex items-center gap-2">
              {tab.icon}
              {tab.label}
              {tab.count !== undefined && (
                <span className={cn(
                  'px-1.5 py-0.5 text-xs rounded-full',
                  isActive ? 'bg-accent-100 text-accent-600' : 'bg-ink-200 text-ink-500'
                )}>
                  {tab.count}
                </span>
              )}
            </span>
          </button>
        )
      })}
    </div>
  )
}

// Underline style tabs
interface UnderlineTabsProps {
  tabs: Tab[]
  activeTab: string
  onChange: (tabId: string) => void
  className?: string
}

export function UnderlineTabs({ tabs, activeTab, onChange, className }: UnderlineTabsProps) {
  return (
    <div className={cn('border-b border-ink-200', className)}>
      <div className="flex gap-8">
        {tabs.map((tab) => {
          const isActive = tab.id === activeTab
          return (
            <button
              key={tab.id}
              onClick={() => onChange(tab.id)}
              className={cn(
                'relative flex items-center gap-2 pb-3 text-sm font-medium',
                'transition-colors duration-200 ease-apple',
                isActive ? 'text-accent-600' : 'text-ink-500 hover:text-ink-700'
              )}
            >
              {tab.icon}
              {tab.label}
              {tab.count !== undefined && (
                <span className={cn(
                  'px-1.5 py-0.5 text-xs rounded-full',
                  isActive ? 'bg-accent-100 text-accent-600' : 'bg-ink-100 text-ink-500'
                )}>
                  {tab.count}
                </span>
              )}
              {isActive && (
                <motion.div
                  layoutId="activeUnderline"
                  className="absolute bottom-0 left-0 right-0 h-0.5 bg-gradient-to-r from-accent-500 to-accent-600 rounded-full"
                  transition={{ type: 'spring', stiffness: 400, damping: 30 }}
                />
              )}
            </button>
          )
        })}
      </div>
    </div>
  )
}

// Button style tabs (for filter-like tabs)
function ButtonTabs({ tabs, activeTab, onChange, className }: UnderlineTabsProps) {
  return (
    <div className={cn('flex gap-2', className)}>
      {tabs.map((tab) => {
        const isActive = tab.id === activeTab
        return (
          <button
            key={tab.id}
            onClick={() => onChange(tab.id)}
            className={cn(
              'flex items-center gap-2 px-4 py-2 text-sm font-medium rounded-lg border',
              'transition-all duration-200 ease-apple',
              isActive
                ? 'bg-accent-50 text-accent-600 border-accent-200'
                : 'bg-white text-ink-600 border-ink-200 hover:bg-ink-50 hover:border-ink-300'
            )}
          >
            {tab.icon}
            {tab.label}
            {tab.count !== undefined && (
              <span className={cn(
                'px-1.5 py-0.5 text-xs rounded-full',
                isActive ? 'bg-accent-100 text-accent-600' : 'bg-ink-100 text-ink-500'
              )}>
                {tab.count}
              </span>
            )}
          </button>
        )
      })}
    </div>
  )
}
