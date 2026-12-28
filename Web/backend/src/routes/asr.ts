import { Hono } from 'hono'
import { signToken, ticketSecret, verifyToken } from '../asr/auth'
import { CREDITS_PER_MINUTE } from '../lib/billing'
import { requireCloudBalance } from '../lib/charge'
import { parseAllowedOrigins, resolveCorsOrigin } from '../config/cors'
import { packForLang } from '../lib/languages'
import { authenticateBearer } from '../middleware/jwt'
import { HttpError } from '../middleware/error'
import type { Bindings } from '../types'

const TICKET_TTL = 60

function requireShard(env: Bindings): DurableObjectNamespace {
  if (!env.ASR_SHARD) {
    throw new HttpError(503, 'Cloudflare recognition is not configured on this server.')
  }
  return env.ASR_SHARD
}

function originAllowed(env: Bindings, origin: string | undefined): boolean {
  if (!origin) return true
  return resolveCorsOrigin(origin, parseAllowedOrigins(env.ALLOWED_ORIGINS)) !== null
}

export const asrRoutes = new Hono<{ Bindings: Bindings }>()

asrRoutes.post('/ticket', async (c) => {
  const auth = await authenticateBearer(c, true)
  if (!auth) throw new HttpError(401, 'Sign in to use cloud recognition.')
  await requireCloudBalance(c.env, auth.userId)
  const ticket = await signToken(ticketSecret(c.env), TICKET_TTL, {
    role: 'ws',
    userId: auth.userId,
    kind: 'live',
    prepaid: 0,
    billed: 0,
    iat: Math.floor(Date.now() / 1000),
  })
  return c.json({
    ticket,
    expiresIn: TICKET_TTL,
    backend: 'cf',
    credits_per_minute: CREDITS_PER_MINUTE,
  })
})

asrRoutes.get('/ws', async (c) => {
  const shard = requireShard(c.env)
  const ticket = c.req.query('ticket')
  const payload = await verifyToken(ticketSecret(c.env), ticket)
  if (!payload || payload.role !== 'ws') {
    return c.json({ error: 'unauthorized' }, 401)
  }
  const origin = c.req.header('Origin')
  if (!originAllowed(c.env, origin)) {
    return c.json({ error: 'origin not allowed' }, 403)
  }
  if (c.req.header('Upgrade') !== 'websocket') {
    return c.text('expected websocket', 426)
  }

  const lang = c.req.query('lang') || 'en'
  const pack = c.req.query('pack') || packForLang(lang) || 'en-ru-uk'
  const shardCount = Math.max(1, Number(c.env.SHARD_COUNT || '4'))
  const incoming = new URL(c.req.url)
  incoming.searchParams.set('origin', incoming.origin)
  incoming.searchParams.set('pack', pack)
  incoming.searchParams.set('userId', String(payload.userId || ''))
  incoming.searchParams.set('prepaid', String(payload.prepaid || 0))
  incoming.searchParams.set('billed', String(payload.billed || 0))
  incoming.searchParams.set('kind', String(payload.kind || 'live'))

  for (let slot = 0; slot < shardCount; slot++) {
    const id = shard.idFromName(`${pack}:${slot}`)
    const stub = shard.get(id)
    const capacity = await stub.fetch('https://asr.local/capacity')
    const info = (await capacity.json()) as { sessions: number; max: number }
    if (info.sessions >= info.max) continue
    return stub.fetch(new Request(incoming, c.req.raw))
  }

  return c.json({ error: 'all shards busy' }, 503)
})
