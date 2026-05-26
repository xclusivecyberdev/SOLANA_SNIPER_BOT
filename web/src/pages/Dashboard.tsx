import { useQuery } from '@tanstack/react-query'
import { api } from '@/api/client'
import { PositionsTable } from '@/components/PositionsTable'
import { ThreatFeed } from '@/components/ThreatFeed'
import { Card, CardTitle } from '@/components/ui/Card'
import { fmtSol, fmtUsd, fmtPct, explorerUrl, shortAddr } from '@/lib/fmt'
import { ExternalLink } from 'lucide-react'

function StatCard({ label, value, sub }: { label: string; value: string; sub?: string }) {
  return (
    <Card className="flex flex-col gap-1">
      <span className="text-xs text-gray-500 uppercase tracking-wider">{label}</span>
      <span className="text-xl font-semibold text-white">{value}</span>
      {sub && <span className="text-xs text-gray-500">{sub}</span>}
    </Card>
  )
}

function RecentTrades() {
  const { data: trades = [] } = useQuery({
    queryKey: ['trades'],
    queryFn: () => api.getTrades(10),
    refetchInterval: 5000,
  })

  return (
    <Card>
      <CardTitle>Recent Trades</CardTitle>
      <div className="space-y-1">
        {trades.length === 0 && (
          <p className="text-gray-500 text-xs py-4 text-center">No trades yet</p>
        )}
        {trades.map((t) => (
          <div
            key={t.id}
            className="flex items-center gap-2 text-xs py-1.5 border-b border-border/30"
          >
            <span
              className={`font-bold w-6 ${t.side === 'buy' ? 'text-green-400' : 'text-red-400'}`}
            >
              {t.side === 'buy' ? 'B' : 'S'}
            </span>
            <span className="font-mono text-gray-400">{shortAddr(t.mint)}</span>
            <span className="text-gray-300">{fmtSol(t.sol_amount)} SOL</span>
            {t.pnl_pct !== null && (
              <span className={t.pnl_pct >= 0 ? 'text-green-400' : 'text-red-400'}>
                {fmtPct(t.pnl_pct, true)}
              </span>
            )}
            <span className="text-gray-500 ml-auto">{t.exit_reason ?? t.strategy}</span>
            <a
              href={explorerUrl(t.signature)}
              target="_blank"
              rel="noopener noreferrer"
              className="text-gray-600 hover:text-gray-300"
            >
              <ExternalLink size={11} />
            </a>
          </div>
        ))}
      </div>
    </Card>
  )
}

function CostSummaryCard() {
  const { data } = useQuery({
    queryKey: ['costs'],
    queryFn: api.getCosts,
    refetchInterval: 30000,
  })

  if (!data) return null

  return (
    <Card>
      <CardTitle>Cost Ledger</CardTitle>
      <div className="space-y-1 text-xs">
        <div className="flex justify-between">
          <span className="text-gray-400">Priority fees</span>
          <span className="text-white">{fmtSol(data.total_fees_sol)} SOL</span>
        </div>
        <div className="flex justify-between">
          <span className="text-gray-400">Jito tips</span>
          <span className="text-white">{fmtSol(data.total_tips_sol)} SOL</span>
        </div>
        <div className="flex justify-between">
          <span className="text-gray-400">Rent reclaimed</span>
          <span className="text-green-400">+{fmtSol(data.total_rent_reclaimed_sol)} SOL</span>
        </div>
        <div className="flex justify-between border-t border-border pt-1 mt-1">
          <span className="text-gray-300 font-medium">Net friction</span>
          <span className="text-white font-medium">{fmtUsd(data.net_friction_usd)}</span>
        </div>
      </div>
    </Card>
  )
}

export function DashboardPage() {
  const { data: status } = useQuery({
    queryKey: ['status'],
    queryFn: api.getStatus,
    refetchInterval: 2000,
  })

  return (
    <div className="p-4 space-y-4">
      {/* Stat cards */}
      <div className="grid grid-cols-2 md:grid-cols-4 gap-3">
        <StatCard
          label="Balance"
          value={status ? `${fmtSol(status.sol_balance)} SOL` : '—'}
          sub={status ? fmtUsd(status.sol_balance * status.sol_price_usd) : undefined}
        />
        <StatCard
          label="Daily PnL"
          value={status ? `${status.daily_pnl_sol >= 0 ? '+' : ''}${fmtSol(status.daily_pnl_sol)} SOL` : '—'}
        />
        <StatCard
          label="Open Positions"
          value={status ? String(status.open_positions) : '—'}
        />
        <StatCard
          label="Trades Today"
          value={status ? String(status.trades_today) : '—'}
          sub={status ? `SOL @ ${fmtUsd(status.sol_price_usd)}` : undefined}
        />
      </div>

      {/* Positions table */}
      <PositionsTable />

      {/* Bottom row */}
      <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
        <div className="md:col-span-2">
          <ThreatFeed />
        </div>
        <div className="space-y-4">
          <RecentTrades />
          <CostSummaryCard />
        </div>
      </div>
    </div>
  )
}
