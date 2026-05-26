import { useState } from 'react'
import { useMutation, useQueryClient } from '@tanstack/react-query'
import { ExternalLink, ChevronDown, ChevronUp } from 'lucide-react'
import { usePositionStream } from '@/api/websocket'
import { api } from '@/api/client'
import { Table, Th, Td, Tr } from '@/components/ui/Table'
import { ThreatBadge, StatusBadge } from '@/components/ui/Badge'
import { Button } from '@/components/ui/Button'
import { Modal } from '@/components/ui/Modal'
import { fmtSol, fmtPct, fmtAge, shortAddr, explorerUrl, mintUrl } from '@/lib/fmt'
import type { Position } from '@/types'

function SellModal({
  pos,
  onClose,
}: {
  pos: Position | null
  onClose: () => void
}) {
  const qc = useQueryClient()
  const [fraction, setFraction] = useState<number | null>(null)

  const mutation = useMutation({
    mutationFn: () => api.sellPosition(pos!.id, fraction!),
    onSuccess: () => {
      qc.invalidateQueries({ queryKey: ['positions'] })
      onClose()
    },
  })

  return (
    <Modal open={!!pos} onClose={onClose} title={`Sell — ${pos ? shortAddr(pos.mint) : ''}`}>
      {pos && (
        <div className="space-y-3">
          <div className="grid grid-cols-2 gap-2 text-sm">
            <div className="bg-surface-3 rounded p-2">
              <div className="text-gray-400 text-xs">PnL</div>
              <div className={pos.pnl_pct >= 0 ? 'text-green-400' : 'text-red-400'}>
                {fmtPct(pos.pnl_pct, true)}
              </div>
            </div>
            <div className="bg-surface-3 rounded p-2">
              <div className="text-gray-400 text-xs">Threat</div>
              <ThreatBadge score={pos.threat_score} level={pos.threat_level} />
            </div>
          </div>
          <div className="grid grid-cols-4 gap-1">
            {[0.25, 0.5, 0.75, 1.0].map((f) => (
              <Button
                key={f}
                size="sm"
                variant={fraction === f ? 'default' : 'outline'}
                onClick={() => setFraction(f)}
              >
                {f === 1 ? '100%' : `${f * 100}%`}
              </Button>
            ))}
          </div>
          <Button
            className="w-full"
            variant="danger"
            loading={mutation.isPending}
            disabled={fraction === null}
            onClick={() => mutation.mutate()}
          >
            Sell {fraction ? `${fraction * 100}%` : ''}
          </Button>
          {mutation.isError && (
            <p className="text-xs text-red-400">{String(mutation.error)}</p>
          )}
        </div>
      )}
    </Modal>
  )
}

function TpBar({ tiers }: { tiers: Position['tp_tiers'] }) {
  return (
    <div className="flex gap-0.5">
      {tiers.map((t, i) => (
        <div
          key={i}
          title={`${parseFloat(t.trigger_multiplier)}× — sell ${parseFloat(t.sell_pct) * 100}%`}
          className={`w-3 h-3 rounded-sm ${t.filled ? 'bg-green-500' : 'bg-surface-3 border border-border'}`}
        />
      ))}
    </div>
  )
}

function PositionRow({ pos, onSell }: { pos: Position; onSell: (p: Position) => void }) {
  const [expanded, setExpanded] = useState(false)
  const pnlPositive = pos.pnl_pct >= 0

  return (
    <>
      <Tr>
        <Td mono>{shortAddr(pos.mint)}</Td>
        <Td>
          <span className="badge-brand">{pos.strategy}</span>
        </Td>
        <Td>
          <StatusBadge status={pos.status} />
        </Td>
        <Td mono>{fmtSol(pos.sol_invested)}</Td>
        <Td mono>
          <span className={pnlPositive ? 'text-green-400' : 'text-red-400'}>
            {fmtPct(pos.pnl_pct, true)}
          </span>
        </Td>
        <Td>
          <ThreatBadge score={pos.threat_score} level={pos.threat_level} />
        </Td>
        <Td>
          <TpBar tiers={pos.tp_tiers} />
        </Td>
        <Td mono>{fmtAge(pos.entry_at)}</Td>
        <Td>
          <div className="flex items-center gap-1">
            <Button size="sm" variant="danger" onClick={() => onSell(pos)}>
              Sell
            </Button>
            <a
              href={mintUrl(pos.mint)}
              target="_blank"
              rel="noopener noreferrer"
              className="text-gray-500 hover:text-gray-300"
            >
              <ExternalLink size={12} />
            </a>
            <button
              onClick={() => setExpanded((v) => !v)}
              className="text-gray-500 hover:text-gray-300"
            >
              {expanded ? <ChevronUp size={12} /> : <ChevronDown size={12} />}
            </button>
          </div>
        </Td>
      </Tr>
      {expanded && (
        <tr>
          <td colSpan={9} className="bg-surface-3/30 px-3 py-2 text-xs text-gray-400 border-b border-border/50">
            <div className="grid grid-cols-3 gap-4">
              <div>
                <span className="text-gray-500">Peak</span>{' '}
                {fmtPct(pos.peak_multiplier * 100 - 100, true)}
              </div>
              <div>
                <span className="text-gray-500">Safety floor</span>{' '}
                {pos.safety_floor_active ? (
                  <span className="text-green-400">active at +20%</span>
                ) : (
                  <span>inactive</span>
                )}
              </div>
              <div>
                <span className="text-gray-500">Profit lock</span>{' '}
                {pos.profit_lock_floor !== null ? (
                  <span className="text-yellow-400">{fmtPct(pos.profit_lock_floor, true)}</span>
                ) : (
                  <span>none</span>
                )}
              </div>
              <div>
                <span className="text-gray-500">Buy tx</span>{' '}
                <a
                  href={explorerUrl(pos.buy_signature)}
                  target="_blank"
                  rel="noopener noreferrer"
                  className="text-brand hover:underline"
                >
                  {shortAddr(pos.buy_signature)}
                </a>
              </div>
              <div>
                <span className="text-gray-500">Pool</span>{' '}
                <span className="font-mono">{shortAddr(pos.pool)}</span>
              </div>
            </div>
          </td>
        </tr>
      )}
    </>
  )
}

export function PositionsTable() {
  const positions = usePositionStream()
  const [sellTarget, setSellTarget] = useState<Position | null>(null)

  return (
    <div className="card">
      <div className="px-4 pt-3 pb-2 flex items-center justify-between border-b border-border">
        <h3 className="text-xs font-semibold text-gray-400 uppercase tracking-wider">
          Open Positions ({positions.length})
        </h3>
      </div>
      {positions.length === 0 ? (
        <div className="px-4 py-6 text-center text-gray-500 text-sm">No open positions</div>
      ) : (
        <Table>
          <thead>
            <tr>
              <Th>Mint</Th>
              <Th>Strategy</Th>
              <Th>Status</Th>
              <Th>SOL In</Th>
              <Th>PnL</Th>
              <Th>Threat</Th>
              <Th>TP</Th>
              <Th>Age</Th>
              <Th></Th>
            </tr>
          </thead>
          <tbody>
            {positions.map((p) => (
              <PositionRow key={p.id} pos={p} onSell={setSellTarget} />
            ))}
          </tbody>
        </Table>
      )}
      <SellModal pos={sellTarget} onClose={() => setSellTarget(null)} />
    </div>
  )
}
