import { useQuery } from '@tanstack/react-query'
import { api } from '@/api/client'
import { Card, CardTitle } from '@/components/ui/Card'
import { Table, Th, Td, Tr } from '@/components/ui/Table'
import { ThreatBadge } from '@/components/ui/Badge'
import { shortAddr, mintUrl } from '@/lib/fmt'
import { useThreatStream } from '@/api/websocket'

export function ThreatsPage() {
  const liveEvents = useThreatStream()
  const { data: ruggers = [] } = useQuery({
    queryKey: ['ruggers'],
    queryFn: () => api.getKnownRuggers(200),
    refetchInterval: 60000,
  })

  return (
    <div className="p-4 space-y-4">
      {/* Live threat events */}
      <Card>
        <CardTitle>Live Threat Events</CardTitle>
        <div className="space-y-1 max-h-80 overflow-y-auto">
          {liveEvents.length === 0 && (
            <p className="text-gray-500 text-xs py-4 text-center">No threat events</p>
          )}
          {liveEvents.map((ev) => (
            <div
              key={ev.id}
              className="flex items-center gap-3 py-1.5 text-xs border-b border-border/30"
            >
              <span className="text-gray-500 shrink-0">
                {new Date(ev.timestamp).toLocaleTimeString()}
              </span>
              <a
                href={mintUrl(ev.mint)}
                target="_blank"
                rel="noopener noreferrer"
                className="font-mono text-brand hover:underline shrink-0"
              >
                {shortAddr(ev.mint)}
              </a>
              <ThreatBadge score={ev.score} level={ev.level} />
              <span className="text-yellow-300 font-medium">{ev.action}</span>
              <span className="text-gray-400">{ev.signals.join(', ')}</span>
            </div>
          ))}
        </div>
      </Card>

      {/* Known ruggers */}
      <Card>
        <CardTitle>Known Ruggers ({ruggers.length})</CardTitle>
        <Table>
          <thead>
            <tr>
              <Th>Address</Th>
              <Th>Label</Th>
              <Th>Rug Count</Th>
              <Th>First Seen</Th>
              <Th>Last Seen</Th>
            </tr>
          </thead>
          <tbody>
            {ruggers.map((r) => (
              <Tr key={r.id}>
                <Td mono>
                  <a
                    href={mintUrl(r.address)}
                    target="_blank"
                    rel="noopener noreferrer"
                    className="text-brand hover:underline"
                  >
                    {shortAddr(r.address)}
                  </a>
                </Td>
                <Td>{r.label || '—'}</Td>
                <Td>
                  <span className="badge-red">{r.rug_count}</span>
                </Td>
                <Td mono>{new Date(r.first_seen).toLocaleDateString()}</Td>
                <Td mono>{new Date(r.last_seen).toLocaleDateString()}</Td>
              </Tr>
            ))}
          </tbody>
        </Table>
      </Card>
    </div>
  )
}
