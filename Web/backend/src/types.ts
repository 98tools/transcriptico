export type CloudBackend = 'cf' | 'server'

export type AuthUser = {
  userId: string
  username: string
  role: string
  verified: boolean
}

export type Bindings = {
  ALLOWED_ORIGINS: string
  HF_MODELS: string
  JWT_PUBLIC_KEY?: string
  JWT_ALGORITHM?: string
  AUTH_DEV_BYPASS?: string
  TRANSCRIPTICO_CLOUD_BACKEND?: string
  TRANSCRIPTICO_CF_SECRET?: string
  TRANSCRIPTICO_SERVER_URL?: string
  TRANSCRIPTICO_SERVER_PUBLIC_URL?: string
  TRANSCRIPTICO_SERVER_API_KEY?: string
  SHARD_COUNT?: string
  MAX_SESSIONS_PER_SHARD?: string
  MODELS?: R2Bucket
  ASR_SHARD?: DurableObjectNamespace
  AUTH_DB?: D1Database
}
