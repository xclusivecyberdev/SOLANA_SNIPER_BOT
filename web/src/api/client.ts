const BASE = '/api'

async function req<T>(path: string, opts?: RequestInit): Promise<T> {
  const res = await fetch(`${BASE}${path}`, {
    headers: { 'Content-Type': 'application/json' },
    ...opts,
  })
  if (!res.ok) {
    const text = await res.text().catch(() => res.statusText)
    throw new Error(`${res.status}: ${text}`)
  }
  return res.json() as Promise<T>
}

export const api = {
  getStatus: () => req<import('@/types').BotStatus>('/status'),
  getPositions: () => req<import('@/types').Position[]>('/positions'),
  getTrades: (limit = 50) => req<import('@/types').Trade[]>(`/trades?limit=${limit}`),
  getCosts: () => req<import('@/types').CostSummary>('/costs'),
  getCostEntries: (limit = 100) =>
    req<import('@/types').CostLedgerEntry[]>(`/costs/entries?limit=${limit}`),
  getThreatEvents: (limit = 100) =>
    req<import('@/types').ThreatEvent[]>(`/threat-events?limit=${limit}`),
  getWatchedWallets: () => req<import('@/types').WatchedWallet[]>('/watched-wallets'),
  getKnownRuggers: (limit = 100) =>
    req<import('@/types').KnownRugger[]>(`/known-ruggers?limit=${limit}`),
  getReviewQueue: () => req<import('@/types').ReviewItem[]>('/review'),
  getConfig: () => req<import('@/types').Config>('/config'),

  setMode: (mode: import('@/types').BotMode, confirm: string) =>
    req<void>('/mode', {
      method: 'POST',
      body: JSON.stringify({ mode, confirm }),
    }),
  toggleKillSwitch: (enable: boolean, confirm: string) =>
    req<void>('/kill-switch', {
      method: 'POST',
      body: JSON.stringify({ enable, confirm }),
    }),
  sellPosition: (positionId: string, fraction: number) =>
    req<void>(`/positions/${positionId}/sell`, {
      method: 'POST',
      body: JSON.stringify({ fraction }),
    }),
  approveReview: (id: number, size_usd: number) =>
    req<void>(`/review/${id}/approve`, {
      method: 'POST',
      body: JSON.stringify({ size_usd }),
    }),
  rejectReview: (id: number) =>
    req<void>(`/review/${id}/reject`, { method: 'POST' }),
  addWatchedWallet: (address: string, label: string, list_type: string) =>
    req<void>('/watched-wallets', {
      method: 'POST',
      body: JSON.stringify({ address, label, list_type }),
    }),
  removeWatchedWallet: (id: number) =>
    req<void>(`/watched-wallets/${id}`, { method: 'DELETE' }),
  hotReload: (patch: Partial<import('@/types').Config>) =>
    req<void>('/hot-reload', {
      method: 'POST',
      body: JSON.stringify(patch),
    }),
  withdraw: (destination: string, amount_sol: number, confirm: string) =>
    req<{ signature: string }>('/withdraw', {
      method: 'POST',
      body: JSON.stringify({ destination, amount_sol, confirm }),
    }),
}
