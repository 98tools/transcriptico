export function getAccessToken(): string | null {
  return localStorage.getItem('access_token')
}

export function getHostUser(): { id?: string; current_points?: number } | null {
  const raw = localStorage.getItem('user')
  if (!raw) return null
  try {
    return JSON.parse(raw) as { id?: string; current_points?: number }
  } catch {
    return null
  }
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
