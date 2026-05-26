import { NavLink } from 'react-router-dom'
import {
  LayoutDashboard,
  ScrollText,
  AlertTriangle,
  BarChart3,
  Eye,
  ClipboardList,
  Settings,
} from 'lucide-react'
import { clsx } from 'clsx'

const links = [
  { to: '/',          icon: LayoutDashboard,  label: 'Dashboard'  },
  { to: '/log',       icon: ScrollText,        label: 'Log'        },
  { to: '/threats',   icon: AlertTriangle,     label: 'Threats'    },
  { to: '/trades',    icon: BarChart3,         label: 'Trades'     },
  { to: '/watchlist', icon: Eye,               label: 'Watchlist'  },
  { to: '/review',    icon: ClipboardList,     label: 'Review'     },
  { to: '/settings',  icon: Settings,          label: 'Settings'   },
]

export function Sidebar() {
  return (
    <nav className="w-14 md:w-48 bg-surface-2 border-r border-border shrink-0 flex flex-col py-2">
      {links.map(({ to, icon: Icon, label }) => (
        <NavLink
          key={to}
          to={to}
          end={to === '/'}
          className={({ isActive }) =>
            clsx(
              'flex items-center gap-3 px-4 py-2.5 text-sm transition-colors',
              isActive
                ? 'text-white bg-brand/10 border-r-2 border-brand'
                : 'text-gray-500 hover:text-gray-200 hover:bg-surface-3',
            )
          }
        >
          <Icon size={16} className="shrink-0" />
          <span className="hidden md:block">{label}</span>
        </NavLink>
      ))}
    </nav>
  )
}
