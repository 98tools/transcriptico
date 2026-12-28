import { Hono } from 'hono'
import { cors } from 'hono/cors'
import { AsrShard } from './asr/asr-shard'
import { parseAllowedOrigins, resolveCorsOrigin } from './config/cors'
import { HttpError, errorHandler } from './middleware/error'
import { asrRoutes } from './routes/asr'
import { catalogRoutes } from './routes/catalog'
import { healthRoutes } from './routes/health'
import { modelRoutes } from './routes/models'
import { serverRoutes } from './routes/server'
import type { Bindings } from './types'

export { AsrShard }

const app = new Hono<{ Bindings: Bindings }>()

app.use('/ms/transcriptico/*', async (c, next) => {
  if (c.req.header('Upgrade')?.toLowerCase() === 'websocket') return next()
  return cors({
    origin: (origin) =>
      resolveCorsOrigin(origin, parseAllowedOrigins(c.env.ALLOWED_ORIGINS)) ?? undefined,
    allowMethods: ['GET', 'POST', 'OPTIONS'],
    allowHeaders: ['Content-Type', 'Authorization'],
    exposeHeaders: ['Content-Length'],
  })(c, next)
})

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
app.route('/ms/transcriptico/api/v1/asr', asrRoutes)

export default app
