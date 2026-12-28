import type { TokenResponse } from './auth-client'

export type HostUser = {
  id: string
  username: string | null
  mail: string
  fullName?: string | null
  role: string
  verified?: boolean
  current_points?: number
}

type SessionListener = () => void

const sessionListeners = new Set<SessionListener>()

const HOST_TOKEN_KEY = 'access_token'
const HOST_USER_KEY = 'user'
const HOST_TOKEN_TYPE_KEY = 'token_type'
const HOST_ACCESS_EXPIRES_KEY = 'access_token_expires_at'
const HOST_REFRESH_EXPIRES_KEY = 'refresh_token_expires_at'

export function onSessionChange(listener: SessionListener): () => void {
  sessionListeners.add(listener)
  return () => {
    sessionListeners.delete(listener)
  }
}

function notifySessionChange(): void {
  for (const listener of sessionListeners) {
    try {
      listener()
    } catch (error) {
      console.error('Session listener error:', error)
    }
  }
}

function normalizeHostUser(raw: unknown): HostUser | null {
  if (!raw || typeof raw !== 'object') return null
  const u = raw as Record<string, unknown>
  if (!u.id || !u.mail) return null
  return {
    id: String(u.id),
    username: (u.username as string | null) ?? null,
    mail: String(u.mail),
    fullName: (u.fullName as string | null | undefined) ?? null,
    role: String(u.role ?? 'user'),
    verified: Boolean(u.verified ?? true),
    current_points: typeof u.current_points === 'number' ? u.current_points : undefined,
  }
}

export function getAccessToken(): string | null {
  return localStorage.getItem(HOST_TOKEN_KEY)
}

export function getHostUser(): HostUser | null {
  const userStr = localStorage.getItem(HOST_USER_KEY)
  if (!userStr) return null
  try {
    return normalizeHostUser(JSON.parse(userStr) as unknown)
  } catch {
    return null
  }
}

/** True when host localStorage has a usable session (including guests). */
export function hasHostSession(): boolean {
  const token = getAccessToken()
  const user = getHostUser()
  if (!token || !user) return false

  const refreshExpires = localStorage.getItem(HOST_REFRESH_EXPIRES_KEY)
  if (refreshExpires && parseInt(refreshExpires, 10) <= Date.now()) return false

  return true
}

export function setSession(
  accessToken: string,
  user: HostUser,
  tokenResponse?: TokenResponse,
): void {
  localStorage.setItem(HOST_TOKEN_KEY, accessToken)
  localStorage.setItem(HOST_USER_KEY, JSON.stringify(user))

  if (tokenResponse?.token_type) {
    localStorage.setItem(HOST_TOKEN_TYPE_KEY, tokenResponse.token_type)
  }

  const now = Date.now()
  if (tokenResponse?.access_token_expires != null) {
    const expiresAt =
      typeof tokenResponse.access_token_expires === 'number'
        ? tokenResponse.access_token_expires
        : new Date(tokenResponse.access_token_expires).getTime()
    localStorage.setItem(HOST_ACCESS_EXPIRES_KEY, String(expiresAt))
  } else {
    localStorage.setItem(HOST_ACCESS_EXPIRES_KEY, String(now + 15 * 60 * 1000))
  }

  if (tokenResponse?.refresh_token_expires != null) {
    const expiresAt =
      typeof tokenResponse.refresh_token_expires === 'number'
        ? tokenResponse.refresh_token_expires
        : new Date(tokenResponse.refresh_token_expires).getTime()
    localStorage.setItem(HOST_REFRESH_EXPIRES_KEY, String(expiresAt))
  }

  notifySessionChange()
}

export function hostLoginPath(): string {
  return '/login'
}

export function authHeaders(extra?: HeadersInit): Headers {
  const headers = new Headers(extra)
  const token = getAccessToken()
  if (token && !headers.has('Authorization')) {
    headers.set('Authorization', `Bearer ${token}`)
  }
  return headers
}
