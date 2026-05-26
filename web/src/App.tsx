import { BrowserRouter, Routes, Route } from 'react-router-dom'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { TopBar } from '@/components/TopBar'
import { Sidebar } from '@/components/Sidebar'
import { DashboardPage } from '@/pages/Dashboard'
import { LogPage } from '@/pages/LogPage'
import { ThreatsPage } from '@/pages/ThreatsPage'
import { TradesPage } from '@/pages/TradesPage'
import { WatchlistPage } from '@/pages/WatchlistPage'
import { ReviewPage } from '@/pages/ReviewPage'
import { SettingsPage } from '@/pages/SettingsPage'

const qc = new QueryClient({
  defaultOptions: {
    queries: { retry: 1, staleTime: 2000 },
  },
})

export default function App() {
  return (
    <QueryClientProvider client={qc}>
      <BrowserRouter>
        <div className="flex flex-col h-screen bg-surface">
          <TopBar />
          <div className="flex flex-1 min-h-0">
            <Sidebar />
            <main className="flex-1 overflow-y-auto">
              <Routes>
                <Route path="/"          element={<DashboardPage />} />
                <Route path="/log"       element={<LogPage />} />
                <Route path="/threats"   element={<ThreatsPage />} />
                <Route path="/trades"    element={<TradesPage />} />
                <Route path="/watchlist" element={<WatchlistPage />} />
                <Route path="/review"    element={<ReviewPage />} />
                <Route path="/settings"  element={<SettingsPage />} />
              </Routes>
            </main>
          </div>
        </div>
      </BrowserRouter>
    </QueryClientProvider>
  )
}
