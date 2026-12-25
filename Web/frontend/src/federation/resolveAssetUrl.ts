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

const MF_PREFIX = '/mf/transcriptico/'

function mfRootFromRemote(remoteSrc: string): string | null {
  try {
    const url = new URL(remoteSrc)
    const idx = url.pathname.indexOf(MF_PREFIX)
    if (idx < 0) return null
    return `${url.origin}${url.pathname.slice(0, idx)}${MF_PREFIX}`
  } catch {
    return null
  }
}

/** WASM, workers, and other public engine files live under `/mf/transcriptico/`. */
export function publicAssetUrl(file: string): string {
  const name = file.replace(/^\//, '')
  if (typeof document !== 'undefined') {
    const remote = document.querySelector('script[src*="remoteEntry.js"]') as HTMLScriptElement | null
    const root = remote?.src ? mfRootFromRemote(remote.src) : null
    if (root) return new URL(name, root).href
  }
  if (typeof window !== 'undefined') {
    return new URL(`${MF_PREFIX.slice(1)}${name}`, `${window.location.origin}/`).href
  }
  return `${MF_PREFIX}${name}`
}
