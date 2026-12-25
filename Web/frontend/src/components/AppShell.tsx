import { NavLink, Outlet } from 'react-router-dom'
import { Files, History, Mic, Settings } from 'lucide-react'
import { APP_LOGO_SRC, APP_NAME } from '../lib/branding'
import { useAppState } from '../app/useAppState'

const links = [
  { to: '.', label: 'Dictate', icon: Mic, end: true },
  { to: 'files', label: 'Files', icon: Files, end: false },
  { to: 'history', label: 'History', icon: History, end: false },
  { to: 'settings', label: 'Settings', icon: Settings, end: false },
]

export function AppShell() {
  const { view } = useAppState()

  return (
    <div className="mx-auto flex min-h-dvh w-full max-w-5xl flex-col bg-zinc-50 text-zinc-900 dark:bg-zinc-950 dark:text-zinc-50">
      <header className="flex items-center gap-3 border-b border-zinc-200 px-4 py-3 dark:border-zinc-800">
        <img src={APP_LOGO_SRC} alt="" className="h-10 w-10 rounded-xl" />
        <div className="min-w-0 flex-1">
          <p className="text-lg font-semibold tracking-tight">{APP_NAME}</p>
          <p className="truncate text-sm text-zinc-500 dark:text-zinc-400">
            {view?.status ?? 'On-device speech-to-text'}
          </p>
        </div>
      </header>
      <main className="flex-1 px-4 py-4 pb-24">
        <Outlet />
      </main>
      <nav className="fixed inset-x-0 bottom-0 border-t border-zinc-200 bg-white/95 backdrop-blur dark:border-zinc-800 dark:bg-zinc-950/95">
        <div className="mx-auto grid max-w-5xl grid-cols-4">
          {links.map((link) => {
            const Icon = link.icon
            return (
              <NavLink
                key={link.label}
                to={link.to}
                end={link.end}
                className={({ isActive }) =>
                  `flex flex-col items-center gap-1 px-2 py-3 text-xs font-medium ${
                    isActive ? 'text-teal-700 dark:text-teal-300' : 'text-zinc-500 dark:text-zinc-400'
                  }`
                }
              >
                <Icon size={20} />
                {link.label}
              </NavLink>
            )
          })}
        </div>
      </nav>
    </div>
  )
}
