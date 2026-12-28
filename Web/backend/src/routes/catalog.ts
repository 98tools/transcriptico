import { Hono } from 'hono'
import { cloudBackend } from '../lib/cloud'
import { LANGUAGES, MODEL_FILES, PACKS, SHARED_FILES } from '../lib/languages'
import type { Bindings } from '../types'

export const catalogRoutes = new Hono<{ Bindings: Bindings }>()
  .get('/', (c) =>
    c.json({
      product: 'transcriptico',
      recognition: 'browser',
      cloud_backend: cloudBackend(c.env),
      modes: ['local', 'hybrid', 'cloud'],
      models: c.env.HF_MODELS,
      languages: LANGUAGES,
      packs: PACKS,
      shared: SHARED_FILES,
    }),
  )
  .get('/models', (c) =>
    c.json({
      base: c.env.HF_MODELS,
      files: MODEL_FILES,
    }),
  )
