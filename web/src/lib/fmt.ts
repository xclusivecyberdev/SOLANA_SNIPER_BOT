export const fmtSol = (n: number, decimals = 4) =>
  n.toLocaleString('en-US', { minimumFractionDigits: 2, maximumFractionDigits: decimals })

export const fmtUsd = (n: number) =>
  n.toLocaleString('en-US', { style: 'currency', currency: 'USD' })

export const fmtPct = (n: number, sign = false) =>
  `${sign && n > 0 ? '+' : ''}${n.toFixed(2)}%`

export const fmtDuration = (secs: number) => {
  const h = Math.floor(secs / 3600)
  const m = Math.floor((secs % 3600) / 60)
  const s = Math.floor(secs % 60)
  if (h > 0) return `${h}h ${m}m`
  if (m > 0) return `${m}m ${s}s`
  return `${s}s`
}

export const fmtAge = (iso: string) => {
  const secs = (Date.now() - new Date(iso).getTime()) / 1000
  return fmtDuration(secs)
}

export const shortAddr = (addr: string) =>
  addr.length > 12 ? `${addr.slice(0, 4)}…${addr.slice(-4)}` : addr

export const explorerUrl = (sig: string) =>
  `https://solscan.io/tx/${sig}`

export const mintUrl = (mint: string) =>
  `https://solscan.io/token/${mint}`
