function trimTrailingSlash(value: string): string {
  return value.replace(/\/$/, '')
}

function resolveApiBase(): string {
  const fromEnv = import.meta.env.VITE_BACKEND_URL
  if (fromEnv) return trimTrailingSlash(fromEnv)

  if (typeof window !== 'undefined') {
    return `${window.location.origin}/ms/transcriptico`
  }

  return ''
}

export const API_BASE = resolveApiBase()
export const HF_BASE = 'https://huggingface.co/TelegramMessenger/TinyASR/resolve/main/models'
