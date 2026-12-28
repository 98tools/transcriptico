import { NavLink, useLocation } from 'react-router-dom'
import { AudioLines, Clock, Mic, Settings } from 'lucide-react'
import { useAppState } from '../app/useAppState'
import { APP_LOGO_SRC, APP_NAME } from '../lib/branding'
import { appPath, isFederated } from '../federation/basename'
import { engineHint } from './EngineToggle'
import { Distributions } from './Distributions'
import { DictatePage } from '../pages/DictatePage'
import { FilesPage } from '../pages/FilesPage'
import { HistoryPage } from '../pages/HistoryPage'
import { SettingsPage } from '../pages/SettingsPage'

const NAV = [
  { to: '', label: 'Dictate', Icon: Mic, id: 'dictate' },
  { to: 'files', label: 'Files', Icon: AudioLines, id: 'files' },
  { to: 'history', label: 'History', Icon: Clock, id: 'history' },
  { to: 'settings', label: 'Settings', Icon: Settings, id: 'settings' },
] as const

type PageId = (typeof NAV)[number]['id']

function pageFromPath(pathname: string): PageId {
  const path = pathname.replace(/\/+$/, '')
  if (path.endsWith('/files')) return 'files'
  if (path.endsWith('/history')) return 'history'
  if (path.endsWith('/settings')) return 'settings'
  return 'dictate'
}

export function AppShell() {
  const federated = isFederated()
  const { config } = useAppState()
  const location = useLocation()
  const page = pageFromPath(location.pathname)

  return (
    <div
      className={`relative flex flex-col text-[var(--tc-text)] ${
        federated ? 'h-full min-h-0 overflow-auto' : 'min-h-dvh'
      }`}
    >
      <header className="sticky top-0 z-10 border-b border-[var(--tc-border)] bg-[var(--tc-surface)]/95 backdrop-blur">
        <div className="mx-auto flex w-full max-w-[920px] flex-col gap-3 px-4 py-3 sm:flex-row sm:items-center sm:justify-between">
          {!federated && (
            <div className="flex items-center gap-2.5">
              <img src={APP_LOGO_SRC} alt="" className="h-8 w-8 rounded-lg" />
              <div>
                <p className="m-0 text-[17px] font-semibold leading-tight">{APP_NAME}</p>
                <p className="m-0 text-[12px] text-[var(--tc-muted)]">{engineHint(config.engine)}</p>
              </div>
            </div>
          )}
          <nav className={`flex gap-1 overflow-x-auto ${federated ? 'w-full' : 'sm:ml-auto'}`} aria-label="transcriptico">
            {NAV.map(({ to, label, Icon, id }) => (
              <NavLink
                key={id}
                to={appPath(to)}
                end={id === 'dictate'}
                className={() =>
                  `inline-flex ${federated ? 'flex-1 justify-center' : 'shrink-0'} items-center gap-1.5 rounded-lg px-3 py-2 text-sm font-medium ${
                    page === id
                      ? 'bg-[var(--tc-accent-soft)] text-[var(--tc-accent)]'
                      : 'text-[var(--tc-muted)] hover:bg-[var(--tc-surface-2)] hover:text-[var(--tc-text)]'
                  }`
                }
              >
                <Icon className="h-4 w-4" aria-hidden="true" />
                {label}
              </NavLink>
            ))}
          </nav>
        </div>
      </header>

      <main className="mx-auto flex w-full max-w-[920px] flex-1 flex-col px-4 py-5 pb-12">
        {federated && (
          <p className="mb-4 mt-0 text-[13px] text-[var(--tc-muted)]">{engineHint(config.engine)}</p>
        )}
        {page === 'dictate' && <DictatePage />}
        {page === 'files' && <FilesPage />}
        {page === 'history' && <HistoryPage />}
        {page === 'settings' && <SettingsPage />}
        <Distributions />
      </main>
    </div>
  )
}
