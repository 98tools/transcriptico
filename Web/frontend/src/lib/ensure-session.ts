import { bootstrapGuestCookie, refreshToken } from './auth-client'
import { applyUserCurrentPoints } from './user-points'
import {
  getAccessToken,
  getHostUser,
  hasHostSession,
  setSession,
  type HostUser,
} from './session'

let sessionPromise: Promise<HostUser> | null = null

function rememberPoints(user: HostUser): HostUser {
  if (typeof user.current_points === 'number') applyUserCurrentPoints(user.current_points)
  return user
}

async function performEnsureSession(force: boolean): Promise<HostUser> {
  const token = getAccessToken()
  const stored = getHostUser()
  if (!force && token && stored && hasHostSession()) {
    return stored
  }

  if (token) {
    try {
      const refreshed = await refreshToken(token)
      setSession(refreshed.access_token, refreshed.user, refreshed)
      return rememberPoints(refreshed.user)
    } catch {
      /* try cookie / guest bootstrap below */
    }
  }

  try {
    const refreshed = await refreshToken(null)
    setSession(refreshed.access_token, refreshed.user, refreshed)
    return rememberPoints(refreshed.user)
  } catch {
    /* no refresh cookie yet */
  }

  // BE-main authMiddleware mints a guest + HTTP-only refresh cookie on /user/me
  await bootstrapGuestCookie()
  const refreshed = await refreshToken(null)
  setSession(refreshed.access_token, refreshed.user, refreshed)
  return rememberPoints(refreshed.user)
}

/**
 * Ensure a BE-main user exists (guest or logged-in) before cloud API calls.
 * Browse freely; create a guest only when Cloud or Hybrid needs billing.
 */
export async function ensureSession(force = false): Promise<HostUser> {
  if (!force && sessionPromise) return sessionPromise
  const promise = performEnsureSession(force).finally(() => {
    if (sessionPromise === promise) sessionPromise = null
  })
  sessionPromise = promise
  return promise
}
