import { useEffect, useRef, useState } from 'react'
import { clsx } from 'clsx'
import { useLogStream } from '@/api/websocket'
import type { LogLine } from '@/types'

const levelCls: Record<string, string> = {
  TRACE: 'text-gray-600',
  DEBUG: 'text-gray-400',
  INFO:  'text-blue-400',
  WARN:  'text-yellow-400',
  ERROR: 'text-red-400',
}

function LogEntry({ line, verbose }: { line: LogLine; verbose: boolean }) {
  const fields = Object.entries(line.fields)
    .filter(([k]) => k !== 'target')
    .map(([k, v]) => `${k}=${JSON.stringify(v)}`)
    .join(' ')

  return (
    <div className="flex gap-2 py-0.5 hover:bg-surface-3/40 px-1 rounded text-xs font-mono leading-5">
      <span className="text-gray-600 shrink-0">
        {new Date(line.ts).toISOString().slice(11, 23)}
      </span>
      <span className={clsx('uppercase font-bold w-10 shrink-0', levelCls[line.level] ?? 'text-gray-400')}>
        {line.level.slice(0, 4)}
      </span>
      {verbose && (
        <span className="text-gray-600 shrink-0 max-w-[120px] truncate">{line.target}</span>
      )}
      <span className="text-gray-300">{line.message}</span>
      {verbose && fields && <span className="text-gray-500">{fields}</span>}
    </div>
  )
}

export function LogViewer() {
  const lines = useLogStream(1000)
  const bottomRef = useRef<HTMLDivElement>(null)
  const [autoScroll, setAutoScroll] = useState(true)
  const [verbose, setVerbose] = useState(false)
  const [filter, setFilter] = useState<string>('')
  const [levelFilter, setLevelFilter] = useState<string>('DEBUG')

  const levelOrder = ['TRACE', 'DEBUG', 'INFO', 'WARN', 'ERROR']

  const filtered = lines.filter((l) => {
    if (levelOrder.indexOf(l.level) < levelOrder.indexOf(levelFilter)) return false
    if (filter && !l.message.toLowerCase().includes(filter.toLowerCase())) return false
    return true
  })

  useEffect(() => {
    if (autoScroll) bottomRef.current?.scrollIntoView({ behavior: 'smooth' })
  }, [filtered, autoScroll])

  return (
    <div className="card flex flex-col h-full min-h-0">
      <div className="flex items-center gap-2 px-4 py-2 border-b border-border shrink-0 flex-wrap">
        <span className="text-xs font-semibold text-gray-400 uppercase tracking-wider">
          Live Log
        </span>
        <input
          placeholder="Filter…"
          value={filter}
          onChange={(e) => setFilter(e.target.value)}
          className="bg-surface-3 border border-border rounded px-2 py-0.5 text-xs text-gray-300 w-40 focus:outline-none focus:border-brand"
        />
        <select
          value={levelFilter}
          onChange={(e) => setLevelFilter(e.target.value)}
          className="bg-surface-3 border border-border rounded px-2 py-0.5 text-xs text-gray-300 focus:outline-none"
        >
          {levelOrder.map((l) => (
            <option key={l}>{l}</option>
          ))}
        </select>
        <label className="flex items-center gap-1 text-xs text-gray-400 cursor-pointer ml-auto">
          <input type="checkbox" checked={verbose} onChange={(e) => setVerbose(e.target.checked)} />
          Verbose
        </label>
        <label className="flex items-center gap-1 text-xs text-gray-400 cursor-pointer">
          <input type="checkbox" checked={autoScroll} onChange={(e) => setAutoScroll(e.target.checked)} />
          Auto-scroll
        </label>
        <span className="text-xs text-gray-600">{filtered.length} lines</span>
      </div>
      <div className="flex-1 overflow-y-auto p-2 space-y-0">
        {filtered.map((l, i) => (
          <LogEntry key={i} line={l} verbose={verbose} />
        ))}
        <div ref={bottomRef} />
      </div>
    </div>
  )
}
