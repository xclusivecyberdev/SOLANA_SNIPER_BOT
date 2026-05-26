import { useThreatStream } from '@/api/websocket'
import { ThreatBadge } from '@/components/ui/Badge'
import { shortAddr, mintUrl } from '@/lib/fmt'

const levelColors: Record<string, string> = {
  green: 'border-l-green-500',
  yellow: 'border-l-yellow-500',
  orange: 'border-l-orange-500',
  red: 'border-l-red-500',
  critical: 'border-l-red-700',
}

export function ThreatFeed() {
  const events = useThreatStream()

  return (
    <div className="card flex flex-col h-80">
      <div className="px-4 pt-3 pb-2 border-b border-border shrink-0">
        <h3 className="text-xs font-semibold text-gray-400 uppercase tracking-wider">
          Threat Feed
        </h3>
      </div>
      <div className="overflow-y-auto flex-1 divide-y divide-border/30">
        {events.length === 0 && (
          <div className="px-4 py-4 text-center text-gray-500 text-xs">No threat events</div>
        )}
        {events.map((ev) => (
          <div
            key={ev.id}
            className={`px-4 py-2 border-l-2 ${levelColors[ev.level] ?? 'border-l-gray-700'}`}
          >
            <div className="flex items-center justify-between gap-2">
              <a
                href={mintUrl(ev.mint)}
                target="_blank"
                rel="noopener noreferrer"
                className="text-xs text-brand hover:underline font-mono"
              >
                {shortAddr(ev.mint)}
              </a>
              <ThreatBadge score={ev.score} level={ev.level} />
              <span className="text-xs text-gray-500 shrink-0">
                {new Date(ev.timestamp).toLocaleTimeString()}
              </span>
            </div>
            <div className="text-xs text-gray-400 mt-0.5">
              {ev.action} — {ev.signals.join(', ')}
            </div>
          </div>
        ))}
      </div>
    </div>
  )
}
