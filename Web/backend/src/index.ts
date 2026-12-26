import { Hono } from 'hono'
import { cors } from 'hono/cors'
import { parseAllowedOrigins, resolveCorsOrigin } from './config/cors'
import { HttpError, errorHandler } from './middleware/error'
import { catalogRoutes } from './routes/catalog'
import { healthRoutes } from './routes/health'
import { modelRoutes } from './routes/models'
import { serverRoutes } from './routes/server'
import type { Bindings } from './types'

const app = new Hono<{ Bindings: Bindings }>()

app.use(
  '/ms/transcriptico/*',
  cors({
    origin: (origin, c) =>
      resolveCorsOrigin(origin, parseAllowedOrigins(c.env.ALLOWED_ORIGINS)) ?? undefined,
    allowMethods: ['GET', 'POST', 'OPTIONS'],
    allowHeaders: ['Content-Type'],
    exposeHeaders: ['Content-Length'],
  }),
)

app.onError((err, c) => {
  if (err instanceof HttpError) {
    return c.json({ error: err.message }, err.status as never)
  }
  return errorHandler(err, c)
})

app.get('/', (c) => c.text('Transcriptico Backend App Is Running!'))
app.route('/ms/transcriptico/health', healthRoutes)
app.route('/ms/transcriptico/api/v1/health', healthRoutes)
app.route('/ms/transcriptico/api/v1/catalog', catalogRoutes)
app.route('/ms/transcriptico/api/v1/models', modelRoutes)
app.route('/ms/transcriptico/api/v1/server', serverRoutes)

export default app
