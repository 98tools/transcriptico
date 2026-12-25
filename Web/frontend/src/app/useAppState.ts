import { useContext } from 'react'
import { AppStateContext, type AppState } from './context'

export function useAppState(): AppState {
  const value = useContext(AppStateContext)
  if (!value) throw new Error('App state is missing')
  return value
}
