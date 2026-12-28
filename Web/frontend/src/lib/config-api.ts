function trimTrailingSlash(value: string): string {
  return value.replace(/\/$/, '')
}

function resolveApiBase(): string {
  const fromEnv = import.meta.env.VITE_BACKEND_URL
  if (fromEnv) return trimTrailingSlash(fromEnv)
  return '/ms/transcriptico'
}

function resolveAuthBase(): string {
  const fromEnv = import.meta.env.VITE_AUTH_URL
  if (fromEnv) return trimTrailingSlash(fromEnv)
  if (typeof window !== 'undefined') {
    const host = window.location.hostname
    if (host === 'localhost' || host === '127.0.0.1') {
      return 'http://localhost:9800'
    }
    return window.location.origin
  }
  return 'http://localhost:9800'
}

export const API_BASE = resolveApiBase()
export const AUTH_BASE = resolveAuthBase()
export const HF_BASE = 'https://huggingface.co/TelegramMessenger/TinyASR/resolve/main/models'
