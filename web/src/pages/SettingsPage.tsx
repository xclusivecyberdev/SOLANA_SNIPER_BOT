import { useState } from 'react'
import { useQuery, useMutation, useQueryClient } from '@tanstack/react-query'
import { api } from '@/api/client'
import { Card, CardTitle } from '@/components/ui/Card'
import { Button } from '@/components/ui/Button'
import { Input, Toggle } from '@/components/ui/Input'
import type { Config, StrategyConfig } from '@/types'
import { clsx } from 'clsx'

// ── Wallet panel ────────────────────────────────────────────────────────────────
function WalletPanel() {
  const [tab, setTab] = useState<'status' | 'import' | 'withdraw'>('status')
  const [key64, setKey64] = useState('')
  const [mnemonic, setMnemonic] = useState('')
  const [destAddr, setDestAddr] = useState('')
  const [amountSol, setAmountSol] = useState('')
  const [confirmText, setConfirmText] = useState('')
  const [result, setResult] = useState('')

  const withdrawMutation = useMutation({
    mutationFn: () =>
      api.withdraw(destAddr, parseFloat(amountSol), confirmText),
    onSuccess: (r) => setResult(`Sent! Signature: ${r.signature}`),
  })

  return (
    <Card>
      <CardTitle>Wallet</CardTitle>
      <div className="flex gap-1 mb-3">
        {(['status', 'import', 'withdraw'] as const).map((t) => (
          <button
            key={t}
            onClick={() => setTab(t)}
            className={clsx(
              'px-3 py-1 rounded text-xs font-medium transition-colors capitalize',
              tab === t
                ? 'bg-brand text-white'
                : 'text-gray-400 hover:text-white hover:bg-surface-3',
            )}
          >
            {t}
          </button>
        ))}
      </div>

      {tab === 'status' && (
        <p className="text-sm text-gray-400">
          Wallet is encrypted at rest (Argon2id + AES-256-GCM). Private key is never stored in
          plaintext. Use <span className="text-brand font-mono">./sniper wallet generate</span> or{' '}
          <span className="text-brand font-mono">./sniper wallet import</span> CLI commands to set
          up the wallet before starting the bot.
        </p>
      )}

      {tab === 'import' && (
        <div className="space-y-3">
          <p className="text-xs text-yellow-400">
            Wallet import is only available via CLI for security. Use:
          </p>
          <pre className="bg-surface-3 rounded p-3 text-xs text-gray-300 overflow-x-auto">{`# Phantom base58 private key:
./sniper wallet import --key <BASE58>

# BIP39 mnemonic:
./sniper wallet import --mnemonic`}</pre>
          <div className="opacity-50 space-y-2">
            <Input label="Base58 private key (disabled — use CLI)" value={key64} onChange={(e) => setKey64(e.target.value)} disabled />
            <Input label="BIP39 mnemonic (disabled — use CLI)" value={mnemonic} onChange={(e) => setMnemonic(e.target.value)} disabled />
          </div>
        </div>
      )}

      {tab === 'withdraw' && (
        <div className="space-y-3">
          <Input
            label="Destination address"
            placeholder="Phantom wallet address"
            value={destAddr}
            onChange={(e) => setDestAddr(e.target.value)}
          />
          <Input
            label="Amount SOL"
            type="number"
            placeholder="0.5"
            value={amountSol}
            onChange={(e) => setAmountSol(e.target.value)}
          />
          <Input
            label="Type WITHDRAW to confirm"
            placeholder="WITHDRAW"
            value={confirmText}
            onChange={(e) => setConfirmText(e.target.value)}
          />
          <Button
            variant="danger"
            loading={withdrawMutation.isPending}
            disabled={confirmText !== 'WITHDRAW' || !destAddr || !amountSol}
            onClick={() => withdrawMutation.mutate()}
          >
            Withdraw
          </Button>
          {result && <p className="text-xs text-green-400 break-all">{result}</p>}
          {withdrawMutation.isError && (
            <p className="text-xs text-red-400">{String(withdrawMutation.error)}</p>
          )}
        </div>
      )}
    </Card>
  )
}

// ── Strategy row ─────────────────────────────────────────────────────────────
function StrategyRow({
  name,
  cfg,
  onChange,
}: {
  name: string
  cfg: StrategyConfig
  onChange: (c: StrategyConfig) => void
}) {
  const label = name.replace(/_/g, ' ').replace(/\b\w/g, (c) => c.toUpperCase())

  return (
    <div className="grid grid-cols-[160px_80px_90px_80px_80px_80px] gap-2 items-center py-1.5 border-b border-border/40">
      <span className="text-sm text-gray-300">{label}</span>
      <Toggle
        label=""
        checked={cfg.enabled}
        onChange={(v) => onChange({ ...cfg, enabled: v })}
      />
      <input
        type="number"
        value={cfg.position_size_usd}
        onChange={(e) => onChange({ ...cfg, position_size_usd: e.target.value })}
        className="bg-surface-3 border border-border rounded px-2 py-1 text-xs w-full text-right text-gray-300 focus:outline-none focus:border-brand"
      />
      <input
        type="number"
        value={cfg.max_concurrent_positions}
        onChange={(e) => onChange({ ...cfg, max_concurrent_positions: +e.target.value })}
        className="bg-surface-3 border border-border rounded px-2 py-1 text-xs w-full text-right text-gray-300 focus:outline-none focus:border-brand"
      />
      <input
        type="number"
        value={cfg.daily_sol_loss_limit}
        onChange={(e) => onChange({ ...cfg, daily_sol_loss_limit: e.target.value })}
        className="bg-surface-3 border border-border rounded px-2 py-1 text-xs w-full text-right text-gray-300 focus:outline-none focus:border-brand"
      />
      <Toggle
        label=""
        checked={cfg.pre_buy_stall_sell}
        onChange={(v) => onChange({ ...cfg, pre_buy_stall_sell: v })}
      />
    </div>
  )
}

// ── Main settings page ────────────────────────────────────────────────────────
export function SettingsPage() {
  const qc = useQueryClient()
  const { data: cfg } = useQuery({
    queryKey: ['config'],
    queryFn: api.getConfig,
  })

  const [localCfg, setLocalCfg] = useState<Config | null>(null)
  const workingCfg = localCfg ?? cfg

  const saveMutation = useMutation({
    mutationFn: (patch: Partial<Config>) => api.hotReload(patch),
    onSuccess: () => {
      qc.invalidateQueries({ queryKey: ['config'] })
      setLocalCfg(null)
    },
  })

  if (!workingCfg) {
    return <div className="p-4 text-gray-500 text-sm">Loading config…</div>
  }

  const updateStrategy = (name: keyof Config['strategies'], s: StrategyConfig) => {
    setLocalCfg((prev) => ({
      ...(prev ?? workingCfg),
      strategies: { ...(prev ?? workingCfg).strategies, [name]: s },
    }))
  }

  const updateExit = (k: keyof Config['exit'], v: string | number) => {
    setLocalCfg((prev) => ({
      ...(prev ?? workingCfg),
      exit: { ...(prev ?? workingCfg).exit, [k]: v },
    }))
  }

  const isDirty = localCfg !== null

  return (
    <div className="p-4 space-y-4 max-w-4xl">
      <WalletPanel />

      {/* Strategies */}
      <Card>
        <CardTitle>Strategies (hot-reload)</CardTitle>
        <div className="grid grid-cols-[160px_80px_90px_80px_80px_80px] gap-2 mb-2">
          {['Strategy', 'Enabled', 'Size $', 'Max Pos', 'Loss Lim', 'Stall Sell'].map((h) => (
            <span key={h} className="text-xs text-gray-500 uppercase tracking-wider">{h}</span>
          ))}
        </div>
        {(
          Object.entries(workingCfg.strategies) as [keyof Config['strategies'], StrategyConfig][]
        ).map(([name, s]) => (
          <StrategyRow key={name} name={name} cfg={s} onChange={(v) => updateStrategy(name, v)} />
        ))}
      </Card>

      {/* Exit config */}
      <Card>
        <CardTitle>Exit Configuration (hot-reload)</CardTitle>
        <div className="grid grid-cols-2 md:grid-cols-3 gap-3">
          {(
            [
              ['hard_stop_loss_pct', 'Hard Stop Loss %'],
              ['safety_floor_activation_pct', 'Safety Floor Activate %'],
              ['safety_floor_level_pct', 'Safety Floor Level %'],
              ['time_based_exit_minutes', 'Time Exit (min)'],
              ['time_based_exit_min_pnl_pct', 'Time Exit Min PnL %'],
              ['time_based_exit_max_pnl_pct', 'Time Exit Max PnL %'],
            ] as [keyof Config['exit'], string][]
          ).map(([k, label]) => (
            <Input
              key={k}
              label={label}
              value={String(workingCfg.exit[k])}
              onChange={(e) => updateExit(k, e.target.value)}
            />
          ))}
        </div>
      </Card>

      {/* Session limits */}
      <Card>
        <CardTitle>Session Limits (hot-reload)</CardTitle>
        <div className="grid grid-cols-2 gap-3">
          <Input
            label="Daily Loss Limit (SOL)"
            value={workingCfg.session.daily_loss_limit_sol}
            onChange={(e) =>
              setLocalCfg((prev) => ({
                ...(prev ?? workingCfg),
                session: { ...(prev ?? workingCfg).session, daily_loss_limit_sol: e.target.value },
              }))
            }
          />
          <Input
            label="Peak Drawdown Guard %"
            value={workingCfg.session.peak_drawdown_guard_pct}
            onChange={(e) =>
              setLocalCfg((prev) => ({
                ...(prev ?? workingCfg),
                session: { ...(prev ?? workingCfg).session, peak_drawdown_guard_pct: e.target.value },
              }))
            }
          />
        </div>
      </Card>

      {/* Threat engine weights */}
      <Card>
        <CardTitle>Threat Signal Weights (hot-reload)</CardTitle>
        <div className="grid grid-cols-2 md:grid-cols-3 gap-3">
          {Object.entries(workingCfg.threat_engine.signal_weights).map(([k, v]) => (
            <Input
              key={k}
              label={k.replace(/_/g, ' ')}
              type="number"
              value={String(v)}
              onChange={(e) =>
                setLocalCfg((prev) => ({
                  ...(prev ?? workingCfg),
                  threat_engine: {
                    ...(prev ?? workingCfg).threat_engine,
                    signal_weights: {
                      ...(prev ?? workingCfg).threat_engine.signal_weights,
                      [k]: parseFloat(e.target.value),
                    },
                  },
                }))
              }
            />
          ))}
        </div>
        <div className="mt-3">
          <Toggle
            label="Enable social signal"
            checked={workingCfg.threat_engine.enable_social_signal}
            onChange={(v) =>
              setLocalCfg((prev) => ({
                ...(prev ?? workingCfg),
                threat_engine: {
                  ...(prev ?? workingCfg).threat_engine,
                  enable_social_signal: v,
                },
              }))
            }
          />
        </div>
      </Card>

      {/* Safety */}
      <Card>
        <CardTitle>Safety Thresholds (hot-reload)</CardTitle>
        <div className="grid grid-cols-2 md:grid-cols-3 gap-3">
          {Object.entries(workingCfg.safety).map(([k, v]) => (
            <Input
              key={k}
              label={k.replace(/_/g, ' ')}
              value={String(v)}
              onChange={(e) =>
                setLocalCfg((prev) => ({
                  ...(prev ?? workingCfg),
                  safety: { ...(prev ?? workingCfg).safety, [k]: e.target.value },
                }))
              }
            />
          ))}
        </div>
      </Card>

      {/* Save bar */}
      {isDirty && (
        <div className="fixed bottom-4 right-4 flex gap-2">
          <Button
            variant="outline"
            onClick={() => setLocalCfg(null)}
          >
            Discard
          </Button>
          <Button
            loading={saveMutation.isPending}
            onClick={() => saveMutation.mutate(localCfg!)}
          >
            Apply (hot-reload)
          </Button>
        </div>
      )}
      {saveMutation.isError && (
        <p className="text-xs text-red-400 fixed bottom-20 right-4">{String(saveMutation.error)}</p>
      )}
    </div>
  )
}
