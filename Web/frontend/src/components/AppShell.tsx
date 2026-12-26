import { Link, Outlet, useLocation, useNavigate } from 'react-router-dom'
import { useAppState } from '../app/useAppState'
import { APP_NAME } from '../lib/branding'
import { appPath, isFederated } from '../federation/basename'
import { Distributions } from './Distributions'
import { HistoryPage } from '../pages/HistoryPage'
import { SettingsPage } from '../pages/SettingsPage'

export function AppShell() {
  const federated = isFederated()
  const { config } = useAppState()
  const location = useLocation()
  const navigate = useNavigate()
  const historyOpen = location.pathname.endsWith('/history')
  const settingsOpen = location.pathname.endsWith('/settings')
  const cloud = config.engine === 'cloud'

  function closePanel() {
    navigate(appPath())
  }

  return (
    <div
      className={`relative text-[#1c1c1a] dark:text-[#ececea] ${
        federated ? 'h-full min-h-0 overflow-auto' : 'min-h-dvh'
      }`}
    >
      <main className="mx-auto w-full max-w-[860px] px-4 py-6 pb-16">
        <h1 className="m-0 text-[20px] font-semibold">{APP_NAME}</h1>
        <p className="mt-0.5 text-[13px] text-[#6b6b66] dark:text-[#a3a39d]">
          {cloud
            ? 'Speech recognition running on the transcriptico server.'
            : 'Speech recognition running in this page. No audio leaves the device.'}{' '}
          <Link to={appPath('settings')} className="text-[#2f6fde] dark:text-[#6b9cf0]">
            Settings
          </Link>
          {' · '}
          <Link to={appPath('history')} className="text-[#2f6fde] dark:text-[#6b9cf0]">
            History
          </Link>
        </p>
        <Outlet />
        <Distributions />
      </main>

      {(historyOpen || settingsOpen) && (
        <div className="absolute inset-0 z-20 flex justify-end bg-black/30" onClick={closePanel}>
          <aside
            className="flex h-full w-full max-w-xl flex-col overflow-auto bg-white p-5 dark:bg-[#1e1e1c]"
            onClick={(event) => event.stopPropagation()}
          >
            <div className="mb-4 flex items-center justify-between">
              <p className="text-sm text-[#6b6b66]">{historyOpen ? 'History' : 'Settings'}</p>
              <button type="button" onClick={closePanel} className="rounded-lg border border-[#e4e3df] px-3 py-1 text-sm dark:border-[#2e2e2b]">
                Close
              </button>
            </div>
            {historyOpen ? <HistoryPage /> : <SettingsPage />}
          </aside>
        </div>
      )}
    </div>
  )
}
