import { CREDITS_PER_MINUTE } from './billing'
import { consumePoints, getCurrentPoints, type ConsumePointsResult } from '../db/auth-points'
import { createTranscripticoRequest } from '../db/auth-requests'
import { HttpError } from '../middleware/error'
import type { Bindings } from '../types'

export function billingConfigured(env: Bindings): boolean {
  return !!env.AUTH_DB
}

export async function requireCloudBalance(
  env: Bindings,
  userId: string,
  points = CREDITS_PER_MINUTE,
): Promise<number> {
  if (!env.AUTH_DB) return 0
  const current = await getCurrentPoints(env.AUTH_DB, userId)
  if (current === null) {
    throw new HttpError(401, 'Sign in to use cloud recognition.')
  }
  if (current < points) {
    throw new HttpError(
      402,
      `Insufficient credits. Cloud recognition needs ${points} credit(s); balance is ${current}.`,
    )
  }
  return current
}

export async function chargeCloudCredits(
  env: Bindings,
  userId: string,
  points: number,
  data: Record<string, unknown>,
): Promise<ConsumePointsResult & { skipped?: boolean }> {
  if (points <= 0) {
    const currentPoints = env.AUTH_DB ? await getCurrentPoints(env.AUTH_DB, userId) : 0
    return { ok: true, remainingPoints: currentPoints ?? 0 }
  }
  if (!env.AUTH_DB) {
    return { ok: true, remainingPoints: 0, skipped: true }
  }

  const result = await consumePoints(env.AUTH_DB, userId, points)
  if (!result.ok) {
    if (result.error === 'insufficient_points') {
      throw new HttpError(
        402,
        `Insufficient credits. Cloud recognition needs ${points} credit(s); balance is ${result.currentPoints}.`,
      )
    }
    if (result.error === 'user_not_found') {
      throw new HttpError(401, 'Sign in to use cloud recognition.')
    }
    throw new HttpError(500, 'Failed to charge credits')
  }

  try {
    await createTranscripticoRequest(env.AUTH_DB, userId, points, data)
  } catch (err) {
    console.error('transcriptico request log failed', err)
  }

  return result
}

export function insufficientCreditsMessage(points: number, currentPoints: number): string {
  return `Insufficient credits. Cloud recognition needs ${points} credit(s); balance is ${currentPoints}.`
}
