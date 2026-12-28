import { Hono } from 'hono'
import { readModelFile } from '../asr/models'
import { allowedModelFile } from '../lib/languages'
import { HttpError } from '../middleware/error'
import type { Bindings } from '../types'

export const modelRoutes = new Hono<{ Bindings: Bindings }>().get('/:file', async (c) => {
  const file = c.req.param('file')
  if (!allowedModelFile(file)) {
    throw new HttpError(404, 'Unknown model file')
  }

  let bytes: ArrayBuffer
  try {
    bytes = await readModelFile(c.env, file)
  } catch {
    throw new HttpError(502, `Could not fetch ${file}`)
  }

  const headers = new Headers()
  headers.set('Content-Type', 'application/gzip')
  headers.set('Content-Length', String(bytes.byteLength))
  headers.set('Cache-Control', 'public, max-age=86400')
  return new Response(bytes, { status: 200, headers })
})
