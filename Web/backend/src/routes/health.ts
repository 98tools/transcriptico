import { Hono } from 'hono'
import { CREDITS_PER_MINUTE } from '../lib/billing'
import { cloudBackend } from '../lib/cloud'
import type { Bindings } from '../types'

export const healthRoutes = new Hono<{ Bindings: Bindings }>().get('/', (c) =>
  c.json({
    ok: true,
    service: 'transcriptico-ms',
    recognition: 'browser',
    cloud_backend: cloudBackend(c.env),
    credits_per_minute: CREDITS_PER_MINUTE,
  }),
)
