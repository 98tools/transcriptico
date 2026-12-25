import './index.css'
import { AppRouter } from './app/router'
import { isFederated } from './federation/basename'
import { transcripticoMfRootProps, useMfStylesLifecycle } from './federation/mfStyles'
import { AppStateProvider } from './app/state'

export default function App() {
  useMfStylesLifecycle()

  return (
    <div
      className={`transcriptico-app min-h-full ${isFederated() ? 'h-full' : 'min-h-dvh'}`}
      {...transcripticoMfRootProps()}
    >
      <AppStateProvider>
        <AppRouter />
      </AppStateProvider>
    </div>
  )
}
