export const CREDITS_PER_MINUTE = 5

export function billableMinutes(durationMs: number): number {
  if (!Number.isFinite(durationMs) || durationMs <= 0) return 1
  return Math.max(1, Math.ceil(durationMs / 60_000))
}

export function creditsForAudioSeconds(seconds: number): number {
  return billableMinutes(Math.max(0, seconds) * 1000) * CREDITS_PER_MINUTE
}

export function engineCreditHint(engine: 'local' | 'cloud' | 'hybrid'): string {
  if (engine === 'cloud') {
    return `Cloud recognition uses ${CREDITS_PER_MINUTE} credits per minute. Less than a minute still counts as one minute.`
  }
  if (engine === 'hybrid') {
    return `Hybrid bills only the cloud portion at ${CREDITS_PER_MINUTE} credits per minute, rounded up. Local recognition is free.`
  }
  return 'Local recognition does not use credits.'
}
