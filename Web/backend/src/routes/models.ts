import { Hono } from 'hono'
import { MODEL_FILES } from '../lib/languages'
import { HttpError } from '../middleware/error'
import type { Bindings } from '../types'

const ALLOWED = new Set<string>(MODEL_FILES)

export const modelRoutes = new Hono<{ Bindings: Bindings }>().get('/:file', async (c) => {
  const file = c.req.param('file')
  if (!ALLOWED.has(file)) {
    throw new HttpError(404, 'Unknown model file')
  }

  const upstream = await fetch(`${c.env.HF_MODELS}/${file}`, {
    headers: { 'User-Agent': 'transcriptico-web/0.1' },
    redirect: 'follow',
  })
  if (!upstream.ok || !upstream.body) {
    throw new HttpError(502, `Could not fetch ${file}`)
  }

  const headers = new Headers()
  headers.set('Content-Type', upstream.headers.get('Content-Type') ?? 'application/gzip')
  const length = upstream.headers.get('Content-Length')
  if (length) headers.set('Content-Length', length)
  headers.set('Cache-Control', 'public, max-age=86400')
  return new Response(upstream.body, { status: 200, headers })
})
