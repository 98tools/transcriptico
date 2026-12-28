import { Hono } from 'hono'
import { signToken, ticketSecret } from '../asr/auth'
import { cloudBackend } from '../lib/cloud'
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

export const serverRoutes = new Hono<{ Bindings: Bindings }>()

serverRoutes.get('/health', async (c) => {
  if (cloudBackend(c.env) === 'cf') {
    return c.json({
      ok: true,
      ready: !!c.env.ASR_SHARD,
      backend: 'cf',
      server_url: '/ms/transcriptico',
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
  })
})

serverRoutes.post('/session', async (c) => {
  if (cloudBackend(c.env) === 'cf') {
    if (!c.env.ASR_SHARD) {
      throw new HttpError(503, 'Cloudflare recognition is not configured on this server.')
    }
    const ticket = await signToken(ticketSecret(c.env), 60, { role: 'ws' })
    const expires = new Date(Date.now() + 60 * 1000).toISOString()
    return c.json({
      token: ticket,
      expires_at: expires,
      backend: 'cf',
      server_url: '/ms/transcriptico',
      ws_path: '/ms/transcriptico/api/v1/asr/ws',
    })
  }
  const server = requireServer(c.env)
  const body = (await c.req.json().catch(() => ({}))) as { language?: string }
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
  return c.json({
    token: data.token,
    expires_at: data.expires_at,
    backend: 'server',
    server_url: server.publicUrl,
  })
})
