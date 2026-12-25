import { NavLink, Outlet } from 'react-router-dom'
import { Files, History, Mic, Settings } from 'lucide-react'
import { APP_LOGO_SRC, APP_NAME } from '../lib/branding'
import { useAppState } from '../app/useAppState'
import { appPath, isFederated } from '../federation/basename'
import { preferredLabel } from '../lib/app-config'

const links = [
  { to: appPath(), label: 'Dictate', icon: Mic, end: true },
  { to: appPath('files'), label: 'Files', icon: Files, end: false },
  { to: appPath('history'), label: 'History', icon: History, end: false },
  { to: appPath('settings'), label: 'Settings', icon: Settings, end: false },
]

export function AppShell() {
  const { view, config } = useAppState()
  const federated = isFederated()
  const ready = !!view?.ready
  const status = view?.status ?? 'On-device speech-to-text'

  return (
    <div
      className={`flex bg-[#f4f6f8] text-zinc-900 dark:bg-zinc-950 dark:text-zinc-50 ${
        federated ? 'h-full min-h-0' : 'min-h-dvh'
      }`}
    >
      <aside className="hidden w-60 shrink-0 flex-col border-r border-zinc-200 bg-white px-4 py-5 dark:border-zinc-800 dark:bg-zinc-900 md:flex">
        <div className="mb-8 flex items-center gap-3 px-1">
          <img src={APP_LOGO_SRC} alt="" className="h-10 w-10 object-contain" />
          <div>
            <p className="text-base font-semibold tracking-tight">{APP_NAME}</p>
            <p className="text-xs text-zinc-500">Local speech-to-text</p>
          </div>
        </div>
        <nav className="grid gap-1">
          {links.map((link) => {
            const Icon = link.icon
            return (
              <NavLink
                key={link.label}
                to={link.to}
                end={link.end}
                className={({ isActive }) =>
                  `flex items-center gap-3 rounded-xl px-3 py-2.5 text-sm font-medium ${
                    isActive
                      ? 'bg-teal-50 text-teal-800 dark:bg-teal-950 dark:text-teal-200'
                      : 'text-zinc-600 hover:bg-zinc-100 dark:text-zinc-300 dark:hover:bg-zinc-800'
                  }`
                }
              >
                <Icon size={18} />
                {link.label}
              </NavLink>
            )
          })}
        </nav>
        <div className="mt-auto rounded-2xl bg-zinc-50 p-3 text-xs leading-5 text-zinc-500 dark:bg-zinc-950 dark:text-zinc-400">
          Recognition stays in this browser. Audio is not uploaded.
        </div>
      </aside>

      <div className="flex min-w-0 flex-1 flex-col">
        <header className="flex items-center gap-3 border-b border-zinc-200 bg-white/90 px-4 py-3 backdrop-blur dark:border-zinc-800 dark:bg-zinc-900/90">
          <img src={APP_LOGO_SRC} alt="" className="h-9 w-9 object-contain md:hidden" />
          <div className="min-w-0 flex-1">
            <p className="truncate text-sm font-semibold md:hidden">{APP_NAME}</p>
            <p className="truncate text-sm text-zinc-500 dark:text-zinc-400">{status}</p>
          </div>
          <span
            className={`rounded-full px-2.5 py-1 text-xs font-medium ${
              ready
                ? 'bg-teal-50 text-teal-800 dark:bg-teal-950 dark:text-teal-200'
                : 'bg-amber-50 text-amber-800 dark:bg-amber-950 dark:text-amber-200'
            }`}
          >
            {ready ? preferredLabel(config) : 'Preparing'}
          </span>
        </header>

        <nav className="flex gap-1 overflow-x-auto border-b border-zinc-200 bg-white px-3 py-2 dark:border-zinc-800 dark:bg-zinc-900 md:hidden">
          {links.map((link) => {
            const Icon = link.icon
            return (
              <NavLink
                key={link.label}
                to={link.to}
                end={link.end}
                className={({ isActive }) =>
                  `flex items-center gap-2 rounded-full px-3 py-1.5 text-sm ${
                    isActive
                      ? 'bg-teal-600 text-white'
                      : 'text-zinc-600 dark:text-zinc-300'
                  }`
                }
              >
                <Icon size={16} />
                {link.label}
              </NavLink>
            )
          })}
        </nav>

        <main className="min-h-0 flex-1 overflow-auto px-4 py-5 md:px-8">
          <div className="mx-auto w-full max-w-6xl">
            <Outlet />
          </div>
        </main>
      </div>
    </div>
  )
}
