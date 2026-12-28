export const TRANSCRIPTICO_TOOL_NAME = 'transcriptico'

export async function createTranscripticoRequest(
  authDb: D1Database,
  payerUserId: string,
  pointCost: number,
  data: Record<string, unknown>,
): Promise<void> {
  const requestId = crypto.randomUUID()
  const ts = new Date().toISOString()

  await authDb
    .prepare(
      `INSERT INTO requests (id, tool_name, user_id, request_data, request_point_cost, created_at)
       VALUES (?, ?, ?, ?, ?, ?)`,
    )
    .bind(requestId, TRANSCRIPTICO_TOOL_NAME, payerUserId, JSON.stringify(data), pointCost, ts)
    .run()
}
