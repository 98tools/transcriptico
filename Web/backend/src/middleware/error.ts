export class HttpError extends Error {
  status: number

  constructor(status: number, message: string) {
    super(message)
    this.status = status
  }
}

export function errorHandler(err: Error, c: { json: (body: unknown, status?: number) => Response }) {
  console.error(err)
  return c.json({ error: 'Internal server error' }, 500)
}
