import { createContext } from 'react'
import type { Config } from '../lib/app-config'
import type { DictationController, DictationView } from '../engine/dictation'
import type { HistoryEntry } from '../lib/history'

export type AppState = {
  config: Config
  setConfig: (config: Config) => void
  view: DictationView | null
  field: string
  setField: (text: string) => void
  history: HistoryEntry[]
  refreshHistory: () => Promise<void>
  controller: DictationController | null
  bootError: string
}

export const AppStateContext = createContext<AppState | null>(null)
