/**
 * Access to BE-main `users.current_points` for balance checks and deductions.
 * Do not use AUTH_DB for any other tables or operations except requests logging.
 */

export type ConsumePointsResult =
  | { ok: true; remainingPoints: number }
  | {
      ok: false
      error: 'user_not_found' | 'insufficient_points' | 'deduct_failed'
      currentPoints: number
    }

export async function getCurrentPoints(authDb: D1Database, userId: string): Promise<number | null> {
  const row = await authDb
    .prepare('SELECT current_points FROM users WHERE id = ?')
    .bind(userId)
    .first<{ current_points: number }>()
  if (!row) return null
  return Number(row.current_points ?? 0)
}

export async function deductPoints(
  authDb: D1Database,
  userId: string,
  points: number,
): Promise<number | null> {
  if (points <= 0) {
    return getCurrentPoints(authDb, userId)
  }

  const row = await authDb
    .prepare(
      `UPDATE users SET current_points = current_points - ?
       WHERE id = ? AND current_points >= ?
       RETURNING current_points`,
    )
    .bind(points, userId, points)
    .first<{ current_points: number }>()

  if (!row) return null
  return Number(row.current_points ?? 0)
}

export async function consumePoints(
  authDb: D1Database,
  userId: string,
  points: number,
): Promise<ConsumePointsResult> {
  if (points <= 0) {
    const currentPoints = await getCurrentPoints(authDb, userId)
    if (currentPoints === null) {
      return { ok: false, error: 'user_not_found', currentPoints: 0 }
    }
    return { ok: true, remainingPoints: currentPoints }
  }

  const remainingPoints = await deductPoints(authDb, userId, points)
  if (remainingPoints !== null) {
    return { ok: true, remainingPoints }
  }

  const currentPoints = await getCurrentPoints(authDb, userId)
  if (currentPoints === null) {
    return { ok: false, error: 'user_not_found', currentPoints: 0 }
  }
  if (currentPoints < points) {
    return { ok: false, error: 'insufficient_points', currentPoints }
  }
  return { ok: false, error: 'deduct_failed', currentPoints }
}
