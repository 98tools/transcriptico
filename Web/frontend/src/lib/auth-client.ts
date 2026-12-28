import { AUTH_BASE } from './config-api'
import type { HostUser } from './session'

export type TokenResponse = {
  access_token: string
  access_token_expires?: number | string
  refresh_token_expires?: number | string
  token_type: string
  user: HostUser
}

async function authFetch<T>(path: string, init?: RequestInit): Promise<T> {
  const res = await fetch(`${AUTH_BASE}/api/v1${path}`, {
    ...init,
    credentials: 'include',
    headers: {
      'Content-Type': 'application/json',
      ...init?.headers,
    },
  })
  if (!res.ok) {
    const err = (await res.json().catch(() => ({}))) as { detail?: string; error?: string }
    throw new Error(err.detail ?? err.error ?? res.statusText)
  }
  return res.json() as Promise<T>
}

/** Refresh session. When embedded in FE-main, uses the host HTTP-only refresh cookie. */
export async function refreshToken(accessToken?: string | null): Promise<TokenResponse> {
  const headers: Record<string, string> = {}
  if (accessToken) {
    headers.Authorization = `Bearer ${accessToken}`
  }
  return authFetch<TokenResponse>('/auth/refresh', {
    method: 'POST',
    headers: Object.keys(headers).length > 0 ? headers : undefined,
  })
}

/**
 * Hit BE-main user/me without a Bearer token.
 * authMiddleware creates a guest user + Set-Cookie refresh_token when unauthenticated.
 */
export async function bootstrapGuestCookie(): Promise<void> {
  const res = await fetch(`${AUTH_BASE}/api/v1/user_routers/user/me`, {
    credentials: 'include',
  })
  if (!res.ok) {
    throw new Error('Failed to bootstrap guest session')
  }
}
