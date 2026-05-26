import { useState } from 'react'
import { useQuery, useMutation, useQueryClient } from '@tanstack/react-query'
import { ShieldAlert, Zap, TrendingUp, TrendingDown, Clock } from 'lucide-react'
import { api } from '@/api/client'
import { ModeBadge } from '@/components/ui/Badge'
import { Button } from '@/components/ui/Button'
import { Modal } from '@/components/ui/Modal'
import { Input } from '@/components/ui/Input'
import type { BotMode } from '@/types'
import { fmtSol, fmtUsd, fmtPct, fmtDuration } from '@/lib/fmt'

export function TopBar() {
  const qc = useQueryClient()
  const { data: status } = useQuery({
    queryKey: ['status'],
    queryFn: api.getStatus,
    refetchInterval: 2000,
  })

  const [killModal, setKillModal] = useState(false)
  const [modeModal, setModeModal] = useState(false)
  const [confirmText, setConfirmText] = useState('')

  const killMutation = useMutation({
    mutationFn: ({ enable, confirm }: { enable: boolean; confirm: string }) =>
      api.toggleKillSwitch(enable, confirm),
    onSuccess: () => { qc.invalidateQueries({ queryKey: ['status'] }); setKillModal(false) },
  })

  const modeMutation = useMutation({
    mutationFn: ({ mode, confirm }: { mode: BotMode; confirm: string }) =>
      api.setMode(mode, confirm),
    onSuccess: () => { qc.invalidateQueries({ queryKey: ['status'] }); setModeModal(false) },
  })

  if (!status) {
    return (
      <header className="h-12 bg-surface-2 border-b border-border flex items-center px-4">
        <span className="text-gray-500 text-sm">Connecting…</span>
      </header>
    )
  }

  const pnlPositive = status.daily_pnl_sol >= 0
  const lossUsedPct = status.daily_loss_limit_sol > 0
    ? (status.daily_loss_used_sol / status.daily_loss_limit_sol) * 100
    : 0

  return (
    <>
      <header className="h-14 bg-surface-2 border-b border-border flex items-center gap-4 px-4 shrink-0">
        <span className="text-brand font-bold text-sm tracking-widest mr-2">SNIPER</span>

        <ModeBadge mode={status.mode} />

        <div className="flex items-center gap-1 text-sm">
          <span className="text-gray-400">BAL</span>
          <span className="text-white font-medium">{fmtSol(status.sol_balance)} SOL</span>
          <span className="text-gray-600 text-xs">≈ {fmtUsd(status.sol_balance * status.sol_price_usd)}</span>
        </div>

        <div className={`flex items-center gap-1 text-sm ${pnlPositive ? 'text-green-400' : 'text-red-400'}`}>
          {pnlPositive ? <TrendingUp size={14} /> : <TrendingDown size={14} />}
          <span>{pnlPositive ? '+' : ''}{fmtSol(status.daily_pnl_sol)} SOL today</span>
        </div>

        <div className="flex items-center gap-1 text-xs text-gray-400">
          <span>Loss {fmtPct(lossUsedPct)} / {fmtSol(status.daily_loss_limit_sol)} SOL</span>
          <div className="w-16 h-1.5 bg-surface-3 rounded-full overflow-hidden">
            <div
              className="h-full rounded-full transition-all"
              style={{
                width: `${Math.min(lossUsedPct, 100)}%`,
                backgroundColor: lossUsedPct > 80 ? '#ef4444' : lossUsedPct > 50 ? '#f59e0b' : '#22c55e',
              }}
            />
          </div>
        </div>

        <div className="flex items-center gap-1 text-xs text-gray-400">
          <Clock size={12} />
          <span>{fmtDuration(status.uptime_secs)}</span>
        </div>

        <div className="ml-auto flex items-center gap-2">
          <span className="text-xs text-gray-400">
            {status.open_positions} open · {status.trades_today} trades
          </span>
          <Button
            size="sm"
            variant="outline"
            onClick={() => { setModeModal(true); setConfirmText('') }}
          >
            <Zap size={12} />
            Mode
          </Button>
          <Button
            size="sm"
            variant={status.kill_switch ? 'success' : 'danger'}
            onClick={() => { setKillModal(true); setConfirmText('') }}
          >
            <ShieldAlert size={12} />
            {status.kill_switch ? 'HALTED' : 'HALT'}
          </Button>
        </div>
      </header>

      {/* Kill switch modal */}
      <Modal
        open={killModal}
        onClose={() => setKillModal(false)}
        title={status.kill_switch ? 'Resume Trading' : 'Halt All Trading'}
      >
        <div className="space-y-3">
          <p className="text-sm text-gray-400">
            {status.kill_switch
              ? 'This will re-enable trading. Type RESUME to confirm.'
              : 'This will immediately halt all new buys and cancel pending operations. Type HALT to confirm.'}
          </p>
          <Input
            placeholder={status.kill_switch ? 'RESUME' : 'HALT'}
            value={confirmText}
            onChange={(e) => setConfirmText(e.target.value)}
          />
          <Button
            className="w-full"
            variant={status.kill_switch ? 'success' : 'danger'}
            loading={killMutation.isPending}
            onClick={() =>
              killMutation.mutate({ enable: !status.kill_switch, confirm: confirmText })
            }
            disabled={confirmText !== (status.kill_switch ? 'RESUME' : 'HALT')}
          >
            Confirm
          </Button>
          {killMutation.isError && (
            <p className="text-xs text-red-400">{String(killMutation.error)}</p>
          )}
        </div>
      </Modal>

      {/* Mode change modal */}
      <Modal open={modeModal} onClose={() => setModeModal(false)} title="Change Bot Mode">
        <div className="space-y-3">
          <p className="text-sm text-gray-400">
            Current mode: <strong className="text-white">{status.mode.toUpperCase()}</strong>
          </p>
          <div className="grid grid-cols-3 gap-2">
            {(['dry', 'shadow', 'live'] as BotMode[]).map((m) => (
              <button
                key={m}
                onClick={() => setConfirmText(m === 'live' ? '' : m.toUpperCase())}
                className={`py-2 rounded text-sm border transition-colors ${
                  confirmText === m.toUpperCase() || (m === 'live' && confirmText === 'LIVE')
                    ? 'border-brand bg-brand/10 text-white'
                    : 'border-border text-gray-400 hover:border-gray-500'
                }`}
              >
                {m.toUpperCase()}
              </button>
            ))}
          </div>
          <Input
            placeholder={confirmText || 'Type DRY / SHADOW / LIVE'}
            value={confirmText}
            onChange={(e) => setConfirmText(e.target.value)}
          />
          <Button
            className="w-full"
            loading={modeMutation.isPending}
            onClick={() => {
              const mode = confirmText.toLowerCase() as BotMode
              modeMutation.mutate({ mode, confirm: confirmText })
            }}
            disabled={!['DRY', 'SHADOW', 'LIVE'].includes(confirmText)}
          >
            Switch Mode
          </Button>
          {modeMutation.isError && (
            <p className="text-xs text-red-400">{String(modeMutation.error)}</p>
          )}
        </div>
      </Modal>
    </>
  )
}
