export function parseAllowedOrigins(value: string | undefined): string[] {
  if (!value) return []
  return value
    .split(',')
    .map((o) => o.trim())
    .filter(Boolean)
}

export function resolveCorsOrigin(
  requestOrigin: string | undefined,
  allowedOrigins: string[],
): string | null {
  if (!requestOrigin) return allowedOrigins[0] ?? null
  return allowedOrigins.includes(requestOrigin) ? requestOrigin : null
}
