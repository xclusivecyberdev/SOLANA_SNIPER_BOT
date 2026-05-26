import type { ReactNode } from 'react'
import { clsx } from 'clsx'

export function Table({ children }: { children: ReactNode }) {
  return (
    <div className="overflow-x-auto">
      <table className="w-full text-sm">{children}</table>
    </div>
  )
}

export function Th({ children, className }: { children: ReactNode; className?: string }) {
  return (
    <th
      className={clsx(
        'text-left text-xs text-gray-400 font-medium uppercase tracking-wider py-2 px-3 border-b border-border',
        className,
      )}
    >
      {children}
    </th>
  )
}

export function Td({
  children,
  className,
  mono,
}: {
  children: ReactNode
  className?: string
  mono?: boolean
}) {
  return (
    <td
      className={clsx(
        'py-2 px-3 border-b border-border/50 text-gray-300',
        mono && 'font-mono text-xs',
        className,
      )}
    >
      {children}
    </td>
  )
}

export function Tr({
  children,
  className,
}: {
  children: ReactNode
  className?: string
}) {
  return <tr className={clsx('hover:bg-surface-3/40 transition-colors', className)}>{children}</tr>
}
