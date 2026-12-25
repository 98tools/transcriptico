import { Hono } from 'hono'

export const healthRoutes = new Hono().get('/', (c) =>
  c.json({ ok: true, service: 'transcriptico-ms', recognition: 'browser' }),
)
