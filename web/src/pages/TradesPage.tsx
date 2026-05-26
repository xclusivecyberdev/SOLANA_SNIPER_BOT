import { useQuery } from '@tanstack/react-query'
import { api } from '@/api/client'
import { Card, CardTitle } from '@/components/ui/Card'
import { Table, Th, Td, Tr } from '@/components/ui/Table'
import { fmtSol, fmtUsd, fmtPct, shortAddr, explorerUrl } from '@/lib/fmt'
import { ExternalLink } from 'lucide-react'

export function TradesPage() {
  const { data: trades = [] } = useQuery({
    queryKey: ['trades', 200],
    queryFn: () => api.getTrades(200),
    refetchInterval: 10000,
  })
  const { data: costs } = useQuery({
    queryKey: ['costs'],
    queryFn: api.getCosts,
    refetchInterval: 30000,
  })
  const { data: entries = [] } = useQuery({
    queryKey: ['costEntries'],
    queryFn: () => api.getCostEntries(200),
    refetchInterval: 30000,
  })

  return (
    <div className="p-4 space-y-4">
      {/* Cost summary */}
      {costs && (
        <div className="grid grid-cols-2 md:grid-cols-5 gap-3">
          {[
            { label: 'Priority Fees', value: fmtSol(costs.total_fees_sol) + ' SOL', sub: fmtUsd(costs.total_fees_usd) },
            { label: 'Jito Tips', value: fmtSol(costs.total_tips_sol) + ' SOL', sub: fmtUsd(costs.total_tips_usd) },
            { label: 'Rent Reclaimed', value: '+' + fmtSol(costs.total_rent_reclaimed_sol) + ' SOL', pos: true },
            { label: 'Net Friction', value: fmtUsd(costs.net_friction_usd) },
            {
              label: 'By Category',
              value: Object.keys(costs.by_category).length + ' cats',
            },
          ].map(({ label, value, sub }) => (
            <Card key={label}>
              <CardTitle>{label}</CardTitle>
              <span className="text-white font-semibold">{value}</span>
              {sub && <span className="text-xs text-gray-500 block">{sub}</span>}
            </Card>
          ))}
        </div>
      )}

      {/* Trade history */}
      <Card>
        <CardTitle>Trade History ({trades.length})</CardTitle>
        <Table>
          <thead>
            <tr>
              <Th>Time</Th>
              <Th>Mint</Th>
              <Th>Side</Th>
              <Th>Strategy</Th>
              <Th>SOL</Th>
              <Th>Price</Th>
              <Th>PnL</Th>
              <Th>Exit</Th>
              <Th>Jito</Th>
              <Th></Th>
            </tr>
          </thead>
          <tbody>
            {trades.map((t) => (
              <Tr key={t.id}>
                <Td mono>{new Date(t.confirmed_at).toLocaleTimeString()}</Td>
                <Td mono>{shortAddr(t.mint)}</Td>
                <Td>
                  <span
                    className={`font-bold ${t.side === 'buy' ? 'text-green-400' : 'text-red-400'}`}
                  >
                    {t.side.toUpperCase()}
                  </span>
                </Td>
                <Td><span className="badge-brand">{t.strategy}</span></Td>
                <Td mono>{fmtSol(t.sol_amount)}</Td>
                <Td mono>{fmtUsd(t.price_usd)}</Td>
                <Td mono>
                  {t.pnl_pct !== null ? (
                    <span className={t.pnl_pct >= 0 ? 'text-green-400' : 'text-red-400'}>
                      {fmtPct(t.pnl_pct, true)}
                    </span>
                  ) : (
                    '—'
                  )}
                </Td>
                <Td>
                  <span className="text-gray-500 text-xs">{t.exit_reason ?? '—'}</span>
                </Td>
                <Td>
                  {t.jito_bundle ? (
                    <span className="badge-brand">Jito</span>
                  ) : (
                    <span className="text-gray-600 text-xs">—</span>
                  )}
                </Td>
                <Td>
                  <a
                    href={explorerUrl(t.signature)}
                    target="_blank"
                    rel="noopener noreferrer"
                    className="text-gray-500 hover:text-gray-300"
                  >
                    <ExternalLink size={12} />
                  </a>
                </Td>
              </Tr>
            ))}
          </tbody>
        </Table>
      </Card>

      {/* Cost ledger entries */}
      <Card>
        <CardTitle>Cost Ledger Entries</CardTitle>
        <Table>
          <thead>
            <tr>
              <Th>Time</Th>
              <Th>Category</Th>
              <Th>Lamports</Th>
              <Th>USD</Th>
              <Th>Trade</Th>
            </tr>
          </thead>
          <tbody>
            {entries.map((e) => (
              <Tr key={e.id}>
                <Td mono>{new Date(e.timestamp).toLocaleTimeString()}</Td>
                <Td>
                  <span className={e.category === 'RentReclaimed' ? 'text-green-400' : 'text-gray-300'}>
                    {e.category}
                  </span>
                </Td>
                <Td mono>{e.amount_lamports.toLocaleString()}</Td>
                <Td mono>{fmtUsd(e.amount_usd)}</Td>
                <Td mono>{e.trade_id ?? '—'}</Td>
              </Tr>
            ))}
          </tbody>
        </Table>
      </Card>
    </div>
  )
}
