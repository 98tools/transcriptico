export function resolveAssetUrl(assetUrl: string): string {
  if (!assetUrl || assetUrl.startsWith('data:') || assetUrl.startsWith('blob:')) {
    return assetUrl
  }
  if (/^https?:\/\//i.test(assetUrl)) {
    return assetUrl
  }
  try {
    return new URL(assetUrl, import.meta.url).href
  } catch {
    return assetUrl
  }
}

export function publicAssetUrl(file: string): string {
  const name = file.replace(/^\//, '')
  if (typeof document !== 'undefined') {
    const remote = document.querySelector('script[src*="remoteEntry.js"]') as HTMLScriptElement | null
    if (remote?.src) {
      const root = remote.src.replace(/\/mf\/transcriptico\/base\/assets\/remoteEntry\.js.*$/, '/')
      return new URL(name, root).href
    }
  }
  if (typeof window !== 'undefined') {
    return new URL(name, `${window.location.origin}/`).href
  }
  return `/${name}`
}
