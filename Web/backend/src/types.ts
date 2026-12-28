export type CloudBackend = 'cf' | 'server'

export type Bindings = {
  ALLOWED_ORIGINS: string
  HF_MODELS: string
  TRANSCRIPTICO_CLOUD_BACKEND?: string
  TRANSCRIPTICO_CF_SECRET?: string
  TRANSCRIPTICO_SERVER_URL?: string
  TRANSCRIPTICO_SERVER_PUBLIC_URL?: string
  TRANSCRIPTICO_SERVER_API_KEY?: string
  SHARD_COUNT?: string
  MAX_SESSIONS_PER_SHARD?: string
  MODELS?: R2Bucket
  ASR_SHARD?: DurableObjectNamespace
}
