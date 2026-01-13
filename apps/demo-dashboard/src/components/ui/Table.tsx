import React from 'react'
import { cn } from '@/lib/utils'

interface TableProps {
  children: React.ReactNode
  className?: string
}

export function Table({ children, className }: TableProps) {
  return (
    <div className={cn('overflow-x-auto', className)}>
      <table className="w-full text-sm">{children}</table>
    </div>
  )
}

interface TableHeaderProps {
  children: React.ReactNode
  className?: string
}

export function TableHeader({ children, className }: TableHeaderProps) {
  return (
    <thead className={cn('bg-ink-50 border-b border-ink-100', className)}>
      {children}
    </thead>
  )
}

interface TableBodyProps {
  children: React.ReactNode
  className?: string
}

export function TableBody({ children, className }: TableBodyProps) {
  return <tbody className={cn('divide-y divide-ink-100', className)}>{children}</tbody>
}

interface TableRowProps {
  children: React.ReactNode
  className?: string
  onClick?: () => void
  hover?: boolean
}

export function TableRow({ children, className, onClick, hover = true }: TableRowProps) {
  return (
    <tr
      className={cn(
        hover && 'hover:bg-ink-50/50 transition-colors',
        onClick && 'cursor-pointer',
        className
      )}
      onClick={onClick}
    >
      {children}
    </tr>
  )
}

interface TableHeadProps {
  children?: React.ReactNode
  className?: string
  align?: 'left' | 'center' | 'right'
}

export function TableHead({ children, className, align = 'left' }: TableHeadProps) {
  const alignClasses = {
    left: 'text-left',
    center: 'text-center',
    right: 'text-right',
  }

  return (
    <th
      className={cn(
        'px-6 py-3 text-xs font-semibold text-ink-500 uppercase tracking-wider',
        alignClasses[align],
        className
      )}
    >
      {children}
    </th>
  )
}

interface TableCellProps {
  children?: React.ReactNode
  className?: string
  align?: 'left' | 'center' | 'right'
}

export function TableCell({ children, className, align = 'left' }: TableCellProps) {
  const alignClasses = {
    left: 'text-left',
    center: 'text-center',
    right: 'text-right',
  }

  return (
    <td className={cn('px-6 py-4', alignClasses[align], className)}>{children}</td>
  )
}

// Empty state for table
interface TableEmptyProps {
  icon?: React.ReactNode
  title: string
  description?: string
  action?: React.ReactNode
  colSpan: number
}

export function TableEmpty({ icon, title, description, action, colSpan }: TableEmptyProps) {
  return (
    <tr>
      <td colSpan={colSpan} className="px-6 py-16">
        <div className="flex flex-col items-center justify-center text-center">
          {icon && (
            <div className="w-12 h-12 rounded-full bg-ink-100 flex items-center justify-center text-ink-400 mb-4">
              {icon}
            </div>
          )}
          <p className="text-ink-900 font-medium">{title}</p>
          {description && <p className="text-ink-500 text-sm mt-1">{description}</p>}
          {action && <div className="mt-4">{action}</div>}
        </div>
      </td>
    </tr>
  )
}
