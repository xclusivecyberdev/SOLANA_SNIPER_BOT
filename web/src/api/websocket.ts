import { useEffect, useRef, useState } from 'react'
import type { LogLine, ThreatEvent, Position } from '@/types'

function useWebSocket<T>(
  path: string,
  onMessage: (msg: T) => void,
  enabled = true,
) {
  const wsRef = useRef<WebSocket | null>(null)
  const reconnectTimer = useRef<ReturnType<typeof setTimeout> | null>(null)
  const mountedRef = useRef(true)

  useEffect(() => {
    mountedRef.current = true
    if (!enabled) return

    const connect = () => {
      if (!mountedRef.current) return
      const proto = location.protocol === 'https:' ? 'wss' : 'ws'
      const ws = new WebSocket(`${proto}://${location.host}${path}`)
      wsRef.current = ws

      ws.onmessage = (e) => {
        try {
          onMessage(JSON.parse(e.data) as T)
        } catch {}
      }
      ws.onclose = () => {
        if (!mountedRef.current) return
        reconnectTimer.current = setTimeout(connect, 2000)
      }
      ws.onerror = () => ws.close()
    }

    connect()

    return () => {
      mountedRef.current = false
      wsRef.current?.close()
      if (reconnectTimer.current) clearTimeout(reconnectTimer.current)
    }
  // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [path, enabled])
}

export function useLogStream(maxLines = 500) {
  const [lines, setLines] = useState<LogLine[]>([])
  useWebSocket<LogLine>('/ws/log', (line) => {
    setLines((prev) => {
      const next = [...prev, line]
      return next.length > maxLines ? next.slice(-maxLines) : next
    })
  })
  return lines
}

export function useThreatStream() {
  const [events, setEvents] = useState<ThreatEvent[]>([])
  useWebSocket<ThreatEvent>('/ws/threats', (ev) => {
    setEvents((prev) => [ev, ...prev].slice(0, 200))
  })
  return events
}

export function usePositionStream() {
  const [positions, setPositions] = useState<Position[]>([])
  useWebSocket<Position[]>('/ws/positions', (pos) => {
    setPositions(pos)
  })
  return positions
}
