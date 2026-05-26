export type BotMode = 'dry' | 'shadow' | 'live'

export type ThreatLevel = 'green' | 'yellow' | 'orange' | 'red' | 'critical'

export type PositionStatus =
  | 'open'
  | 'partial'
  | 'closed'
  | 'failed'
  | 'pending'

export type ExitReason =
  | 'TakeProfit'
  | 'StopLoss'
  | 'TimeBased'
  | 'ThreatEngine'
  | 'DevSell'
  | 'LpRemoval'
  | 'CoordinatedDump'
  | 'ActivityFreeze'
  | 'MintAuthorityChanged'
  | 'Manual'
  | 'StallSell'

export interface TpTier {
  trigger_multiplier: string
  sell_pct: string
  filled: boolean
}

export interface Position {
  id: string
  mint: string
  pool: string
  strategy: string
  status: PositionStatus
  sol_invested: number
  sol_value_now: number
  token_amount_remaining: string
  entry_price_usd: number
  current_price_usd: number
  pnl_pct: number
  peak_multiplier: number
  threat_score: number
  threat_level: ThreatLevel
  safety_floor_active: boolean
  profit_lock_floor: number | null
  tp_tiers: TpTier[]
  entry_at: string
  age_secs: number
  buy_signature: string
}

export interface Trade {
  id: number
  position_id: string
  mint: string
  strategy: string
  side: 'buy' | 'sell'
  sol_amount: number
  token_amount: string
  price_usd: number
  pnl_usd: number | null
  pnl_pct: number | null
  exit_reason: ExitReason | null
  signature: string
  slot: number
  confirmed_at: string
  jito_bundle: boolean
  priority_fee_lamports: number
  jito_tip_lamports: number
}

export interface CostLedgerEntry {
  id: number
  trade_id: number | null
  category: string
  amount_lamports: number
  amount_usd: number
  timestamp: string
}

export interface CostSummary {
  total_fees_sol: number
  total_fees_usd: number
  total_tips_sol: number
  total_tips_usd: number
  total_rent_reclaimed_sol: number
  net_friction_usd: number
  by_category: Record<string, number>
}

export interface ThreatEvent {
  id: number
  position_id: string
  mint: string
  score: number
  level: ThreatLevel
  signals: string[]
  action: string
  timestamp: string
}

export interface WatchedWallet {
  id: number
  address: string
  label: string
  list_type: 'copy_trade' | 'conviction'
  enabled: boolean
  added_at: string
}

export interface KnownRugger {
  id: number
  address: string
  label: string
  rug_count: number
  first_seen: string
  last_seen: string
}

export interface ReviewItem {
  id: number
  mint: string
  strategy: string
  reason: string
  snapshot: Record<string, unknown>
  created_at: string
}

export interface BotStatus {
  mode: BotMode
  kill_switch: boolean
  sol_balance: number
  sol_price_usd: number
  daily_pnl_sol: number
  daily_loss_used_sol: number
  daily_loss_limit_sol: number
  open_positions: number
  trades_today: number
  uptime_secs: number
  session_start: string
}

export interface StrategyConfig {
  enabled: boolean
  position_size_usd: string
  max_concurrent_positions: number
  daily_sol_loss_limit: string
  max_buys_per_hour: number
  pre_buy_stall_sell: boolean
}

export interface ExitConfig {
  hard_stop_loss_pct: string
  safety_floor_activation_pct: string
  safety_floor_level_pct: string
  time_based_exit_minutes: number
  time_based_exit_min_pnl_pct: string
  time_based_exit_max_pnl_pct: string
}

export interface Config {
  strategies: {
    pump_launch: StrategyConfig
    pump_migration: StrategyConfig
    pump_late_curve: StrategyConfig
    letsbonk_launch: StrategyConfig
    raydium_new_pool: StrategyConfig
    wallet_copy: StrategyConfig
    conviction: StrategyConfig
  }
  exit: ExitConfig
  session: {
    daily_loss_limit_sol: string
    peak_drawdown_guard_pct: string
  }
  threat_engine: {
    enable_social_signal: boolean
    signal_weights: Record<string, number>
    action_thresholds: Record<string, number>
  }
  safety: Record<string, string | number | boolean>
}

export interface LogLine {
  ts: string
  level: 'TRACE' | 'DEBUG' | 'INFO' | 'WARN' | 'ERROR'
  target: string
  message: string
  fields: Record<string, unknown>
}
