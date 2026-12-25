import { useEffect, useMemo, useState, type ReactNode } from 'react'
import { DEFAULT_CONFIG, loadConfig, type Config } from '../lib/app-config'
import { DictationController, type DictationView } from '../engine/dictation'
import { loadHistory, type HistoryEntry } from '../lib/history'
import { AppStateContext, type AppState } from './context'

export function AppStateProvider({ children }: { children: ReactNode }) {
  const [config, setConfigState] = useState<Config>(DEFAULT_CONFIG)
  const [view, setView] = useState<DictationView | null>(null)
  const [field, setFieldState] = useState('')
  const [history, setHistory] = useState<HistoryEntry[]>([])
  const [bootError, setBootError] = useState('')
  const [controller, setController] = useState<DictationController | null>(null)

  useEffect(() => {
    let alive = true
    ;(async () => {
      const loaded = await loadConfig()
      if (!alive) return
      setConfigState(loaded)
      const dictation = new DictationController(loaded)
      dictation.subscribe((next, fieldText) => {
        setView(next)
        setFieldState(fieldText)
      })
      dictation.onHistory(() => {
        void loadHistory().then(setHistory)
      })
      setHistory(await loadHistory())
      setController(dictation)
      await dictation.boot()
    })().catch((err) => {
      setBootError(err instanceof Error ? err.message : String(err))
    })
    return () => {
      alive = false
    }
  }, [])

  const value = useMemo<AppState>(
    () => ({
      config,
      setConfig: (next) => {
        setConfigState(next)
        controller?.setConfig(next)
      },
      view,
      field,
      setField: (text) => {
        setFieldState(text)
        controller?.setFieldText(text)
      },
      history,
      refreshHistory: async () => setHistory(await loadHistory()),
      controller,
      bootError,
    }),
    [bootError, config, controller, field, history, view],
  )

  return <AppStateContext.Provider value={value}>{children}</AppStateContext.Provider>
}
