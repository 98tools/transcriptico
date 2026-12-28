export const USER_POINTS_EVENT = '98tools:user-points'

export type UserPointsEventDetail = {
  current_points: number
}

export function applyUserCurrentPoints(currentPoints: number): boolean {
  try {
    const userStr = localStorage.getItem('user')
    if (!userStr) return false
    const user = JSON.parse(userStr) as Record<string, unknown>
    const next = Math.max(0, Math.floor(currentPoints))
    localStorage.setItem('user', JSON.stringify({ ...user, current_points: next }))
    window.dispatchEvent(
      new CustomEvent<UserPointsEventDetail>(USER_POINTS_EVENT, {
        detail: { current_points: next },
      }),
    )
    return true
  } catch {
    return false
  }
}
