declare global {
  interface Window {
    __FEDERATION_BASENAME__?: string
  }
}

export function isFederated(): boolean {
  return Boolean(typeof window !== 'undefined' && window.__FEDERATION_BASENAME__)
}

export function appPath(segment = ''): string {
  const base = typeof window !== 'undefined' ? (window.__FEDERATION_BASENAME__ ?? '') : ''
  if (!segment || segment === '/') {
    return base || '/'
  }
  const path = segment.startsWith('/') ? segment : `/${segment}`
  return `${base}${path}`
}
