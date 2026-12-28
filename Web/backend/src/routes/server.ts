import { Hono } from 'hono'
import { signToken, ticketSecret, verifyToken } from '../asr/auth'
import { CREDITS_PER_MINUTE, creditsForAudioSeconds } from '../lib/billing'
import { chargeCloudCredits, requireCloudBalance } from '../lib/charge'
import { cloudBackend } from '../lib/cloud'
import { authenticateBearer } from '../middleware/jwt'
import { HttpError } from '../middleware/error'
import type { Bindings } from '../types'

function trimSlash(value: string): string {
  return value.replace(/\/$/, '')
}

function serverApiBase(url: string): string {
  const base = trimSlash(url)
  return base.endsWith('/ms/transcriptico-server') ? base : `${base}/ms/transcriptico-server`
}

function requireServer(env: Bindings): { apiBase: string; publicUrl: string; apiKey: string } {
  const url = env.TRANSCRIPTICO_SERVER_URL?.trim()
  const apiKey = env.TRANSCRIPTICO_SERVER_API_KEY?.trim()
  if (!url || !apiKey) {
    throw new HttpError(503, 'Cloud recognition is not configured on this server.')
  }
  return {
    apiBase: serverApiBase(url),
    publicUrl: trimSlash(env.TRANSCRIPTICO_SERVER_PUBLIC_URL?.trim() || url),
    apiKey,
  }
}

type SessionBody = {
  language?: string
  kind?: 'live' | 'file'
  duration_seconds?: number
}

export const serverRoutes = new Hono<{ Bindings: Bindings }>()

serverRoutes.get('/health', async (c) => {
  if (cloudBackend(c.env) === 'cf') {
    return c.json({
      ok: true,
      ready: !!c.env.ASR_SHARD,
      backend: 'cf',
      server_url: '/ms/transcriptico',
      credits_per_minute: CREDITS_PER_MINUTE,
    })
  }
  const server = requireServer(c.env)
  let res: Response
  try {
    res = await fetch(`${server.apiBase}/health`)
  } catch {
    throw new HttpError(502, 'The transcriptico server is not reachable.')
  }
  const data = (await res.json().catch(() => ({}))) as { ok?: boolean; ready?: boolean }
  if (!res.ok) throw new HttpError(502, 'The transcriptico server is not reachable.')
  return c.json({
    ok: !!data.ok,
    ready: !!data.ready,
    backend: 'server',
    server_url: server.publicUrl,
    credits_per_minute: CREDITS_PER_MINUTE,
  })
})

serverRoutes.post('/session', async (c) => {
  const auth = await authenticateBearer(c, true)
  if (!auth) throw new HttpError(401, 'Sign in to use cloud recognition.')
  const body = (await c.req.json().catch(() => ({}))) as SessionBody
  const kind = body.kind === 'file' ? 'file' : 'live'
  const backend = cloudBackend(c.env)
  const now = Math.floor(Date.now() / 1000)

  let prepaidMinutes = 0
  let pointsCharged = 0
  let remainingPoints = await requireCloudBalance(c.env, auth.userId)

  if (kind === 'file') {
    const seconds = Number(body.duration_seconds)
    if (!Number.isFinite(seconds) || seconds < 0) {
      throw new HttpError(400, 'File transcription needs duration_seconds.')
    }
    pointsCharged = creditsForAudioSeconds(seconds)
    prepaidMinutes = Math.max(1, Math.ceil((seconds || 1) / 60))
    const charged = await chargeCloudCredits(c.env, auth.userId, pointsCharged, {
      kind: 'file',
      backend,
      minutes: prepaidMinutes,
      duration_seconds: seconds,
    })
    remainingPoints = charged.remainingPoints
  } else if (backend === 'server') {
    pointsCharged = CREDITS_PER_MINUTE
    prepaidMinutes = 1
    const charged = await chargeCloudCredits(c.env, auth.userId, pointsCharged, {
      kind: 'live',
      backend,
      minutes: 1,
    })
    remainingPoints = charged.remainingPoints
  }

  if (backend === 'cf') {
    if (!c.env.ASR_SHARD) {
      throw new HttpError(503, 'Cloudflare recognition is not configured on this server.')
    }
    const ticket = await signToken(ticketSecret(c.env), 60, {
      role: 'ws',
      userId: auth.userId,
      kind,
      prepaid: prepaidMinutes,
      billed: prepaidMinutes,
      iat: now,
    })
    return c.json({
      token: ticket,
      expires_at: new Date((now + 60) * 1000).toISOString(),
      backend: 'cf',
      server_url: '/ms/transcriptico',
      ws_path: '/ms/transcriptico/api/v1/asr/ws',
      credits_per_minute: CREDITS_PER_MINUTE,
      points_charged: pointsCharged,
      remaining_points: remainingPoints,
      billed_minutes: prepaidMinutes,
    })
  }

  const server = requireServer(c.env)
  let res: Response
  try {
    res = await fetch(`${server.apiBase}/v1/sessions`, {
      method: 'POST',
      headers: {
        Authorization: `Bearer ${server.apiKey}`,
        'Content-Type': 'application/json',
      },
      body: JSON.stringify({ language: body.language || 'auto' }),
    })
  } catch {
    throw new HttpError(502, 'The transcriptico server is not reachable.')
  }
  const data = (await res.json().catch(() => ({}))) as { token?: string; expires_at?: string; error?: string }
  if (!res.ok || !data.token) {
    throw new HttpError(502, data.error || 'Could not create a server session.')
  }
  const billingTicket = await signToken(ticketSecret(c.env), 60 * 60 * 6, {
    role: 'live-billing',
    userId: auth.userId,
    kind,
    billed: prepaidMinutes,
    iat: now,
  })
  return c.json({
    token: data.token,
    billing_token: billingTicket,
    expires_at: data.expires_at,
    backend: 'server',
    server_url: server.publicUrl,
    credits_per_minute: CREDITS_PER_MINUTE,
    points_charged: pointsCharged,
    remaining_points: remainingPoints,
    billed_minutes: prepaidMinutes,
  })
})

serverRoutes.post('/tick', async (c) => {
  const auth = await authenticateBearer(c, true)
  if (!auth) throw new HttpError(401, 'Sign in to use cloud recognition.')
  const body = (await c.req.json().catch(() => ({}))) as { billing_token?: string }
  const payload = await verifyToken(ticketSecret(c.env), body.billing_token)
  if (!payload || payload.role !== 'live-billing' || payload.userId !== auth.userId) {
    throw new HttpError(401, 'Invalid billing token.')
  }
  const billed = Math.max(0, Number(payload.billed) || 0)
  const iat = Number(payload.iat) || 0
  const elapsedMinutes = Math.floor((Date.now() / 1000 - iat) / 60)
  if (elapsedMinutes < billed) {
    throw new HttpError(429, 'This cloud minute is already billed.')
  }
  const charged = await chargeCloudCredits(c.env, auth.userId, CREDITS_PER_MINUTE, {
    kind: 'live-tick',
    backend: cloudBackend(c.env),
    minutes: billed + 1,
  })
  const nextBilled = billed + 1
  const billingTicket = await signToken(ticketSecret(c.env), 60 * 60 * 6, {
    role: 'live-billing',
    userId: auth.userId,
    kind: String(payload.kind || 'live'),
    billed: nextBilled,
    iat,
  })
  return c.json({
    billing_token: billingTicket,
    points_charged: CREDITS_PER_MINUTE,
    remaining_points: charged.remainingPoints,
    billed_minutes: nextBilled,
    credits_per_minute: CREDITS_PER_MINUTE,
  })
})
