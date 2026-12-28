import { importSPKI, jwtVerify, type CryptoKey } from 'jose'
import type { Context } from 'hono'
import type { AuthUser, Bindings } from '../types'
import { HttpError } from './error'

function normalizePem(pem: string): string {
  let value = pem.replace(/\\n/g, '\n').trim()
  if (value.includes('-----BEGIN')) {
    value = value.replace(/(?<!\\)\\(?!n)/g, '\n')
  }
  return value.trim()
}

let cachedPublicKey: CryptoKey | null = null
let cachedPublicKeyPem = ''

async function getPublicKey(pem: string, algorithm: string): Promise<CryptoKey> {
  const normalized = normalizePem(pem)
  if (cachedPublicKey && cachedPublicKeyPem === normalized) {
    return cachedPublicKey
  }
  cachedPublicKey = await importSPKI(normalized, algorithm)
  cachedPublicKeyPem = normalized
  return cachedPublicKey
}

export async function verifyAccessToken(
  token: string,
  publicKeyPem: string,
  algorithm: string,
): Promise<AuthUser> {
  const key = await getPublicKey(publicKeyPem, algorithm)
  const { payload } = await jwtVerify(token, key, {
    algorithms: [algorithm as 'RS256'],
  })
  if (payload.type !== 'access') {
    throw new HttpError(401, 'Invalid token type')
  }
  const userId = payload.user_id as string | undefined
  if (!userId) throw new HttpError(401, 'Invalid token payload')
  return {
    userId,
    username: (payload.sub as string) ?? '',
    role: (payload.role as string) ?? 'user',
    verified: payload.role === 'guest' ? true : Boolean(payload.verified ?? true),
  }
}

export async function authenticateBearer(
  c: Context<{ Bindings: Bindings }>,
  required: boolean,
): Promise<AuthUser | undefined> {
  const authHeader = c.req.header('Authorization')
  const env = c.env
  const algorithm = env.JWT_ALGORITHM || 'RS256'
  const devBypass = env.AUTH_DEV_BYPASS === 'true'
  const devUserId = c.req.header('X-Dev-User-Id')

  if (authHeader?.startsWith('Bearer ')) {
    const token = authHeader.slice(7)
    try {
      return await verifyAccessToken(token, env.JWT_PUBLIC_KEY || '', algorithm)
    } catch {
      if (!(devBypass && !env.AUTH_DB)) {
        throw new HttpError(401, 'Invalid or expired token')
      }
    }
  }

  if (devBypass && (devUserId || !env.AUTH_DB)) {
    return {
      userId: devUserId || 'dev-local',
      username: 'dev',
      role: 'user',
      verified: true,
    }
  }

  if (required) {
    throw new HttpError(401, 'Sign in to use cloud recognition.')
  }

  return undefined
}
