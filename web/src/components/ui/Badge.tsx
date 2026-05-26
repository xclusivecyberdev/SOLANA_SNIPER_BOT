import type { ThreatLevel } from '@/types'

export function ThreatBadge({ score, level }: { score: number; level: ThreatLevel }) {
  const cls = {
    green: 'badge-green',
    yellow: 'badge-yellow',
    orange: 'badge-orange',
    red: 'badge-red',
    critical: 'badge-red',
  }[level]
  return <span className={cls}>{score}</span>
}

export function ModeBadge({ mode }: { mode: string }) {
  const cls = {
    dry: 'badge-gray',
    shadow: 'badge-yellow',
    live: 'badge-red',
  }[mode] ?? 'badge-gray'
  return <span className={cls}>{mode.toUpperCase()}</span>
}

export function StatusBadge({ status }: { status: string }) {
  const cls = {
    open: 'badge-green',
    partial: 'badge-yellow',
    closed: 'badge-gray',
    failed: 'badge-red',
    pending: 'badge-orange',
  }[status] ?? 'badge-gray'
  return <span className={cls}>{status}</span>
}
