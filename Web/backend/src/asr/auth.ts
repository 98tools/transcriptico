const encoder = new TextEncoder()

function toBase64Url(bytes: ArrayBuffer | Uint8Array): string {
  const view = bytes instanceof Uint8Array ? bytes : new Uint8Array(bytes)
  let bin = ''
  for (const b of view) bin += String.fromCharCode(b)
  return btoa(bin).replaceAll('+', '-').replaceAll('/', '_').replaceAll('=', '')
}

function fromBase64Url(value: string): Uint8Array {
  const padded = value.replaceAll('-', '+').replaceAll('_', '/') + '==='.slice((value.length + 3) % 4)
  const bin = atob(padded)
  const out = new Uint8Array(bin.length)
  for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i)
  return out
}

async function hmacKey(secret: string): Promise<CryptoKey> {
  return crypto.subtle.importKey(
    'raw',
    encoder.encode(secret),
    { name: 'HMAC', hash: 'SHA-256' },
    false,
    ['sign', 'verify'],
  )
}

export function ticketSecret(env: { TRANSCRIPTICO_CF_SECRET?: string }): string {
  return env.TRANSCRIPTICO_CF_SECRET?.trim() || 'transcriptico-dev-ticket'
}

export async function signToken(
  secret: string,
  ttlSeconds: number,
  extra: Record<string, string | number> = {},
): Promise<string> {
  const payload = {
    ...extra,
    exp: Math.floor(Date.now() / 1000) + ttlSeconds,
  }
  const body = toBase64Url(encoder.encode(JSON.stringify(payload)))
  const sig = await crypto.subtle.sign('HMAC', await hmacKey(secret), encoder.encode(body))
  return `${body}.${toBase64Url(sig)}`
}

export async function verifyToken(
  secret: string,
  token: string | null | undefined,
): Promise<Record<string, string | number> | null> {
  if (!token) return null
  const [body, sig] = token.split('.')
  if (!body || !sig) return null
  const ok = await crypto.subtle.verify(
    'HMAC',
    await hmacKey(secret),
    fromBase64Url(sig),
    encoder.encode(body),
  )
  if (!ok) return null
  try {
    const payload = JSON.parse(new TextDecoder().decode(fromBase64Url(body))) as Record<
      string,
      string | number
    >
    if (typeof payload.exp !== 'number' || payload.exp < Math.floor(Date.now() / 1000)) {
      return null
    }
    return payload
  } catch {
    return null
  }
}
