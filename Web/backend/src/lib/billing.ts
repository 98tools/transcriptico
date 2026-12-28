export const CREDITS_PER_MINUTE = 5
export const BILLING_INTERVAL_MS = 60_000

export function billableMinutes(durationMs: number): number {
  if (!Number.isFinite(durationMs) || durationMs <= 0) return 1
  return Math.max(1, Math.ceil(durationMs / BILLING_INTERVAL_MS))
}

export function creditsForMinutes(minutes: number): number {
  const n = Math.max(0, Math.floor(minutes))
  return n * CREDITS_PER_MINUTE
}

export function creditsForDurationMs(durationMs: number): number {
  return creditsForMinutes(billableMinutes(durationMs))
}

export function creditsForAudioSeconds(seconds: number): number {
  return creditsForDurationMs(Math.max(0, seconds) * 1000)
}
