import type { Bindings, CloudBackend } from '../types'

export function cloudBackend(env: Bindings): CloudBackend {
  const value = (env.TRANSCRIPTICO_CLOUD_BACKEND || 'cf').trim().toLowerCase()
  return value === 'server' ? 'server' : 'cf'
}
