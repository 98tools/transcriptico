import { allowedModelFile } from '../lib/languages'
import type { Bindings } from '../types'

export async function gunzip(buffer: ArrayBuffer): Promise<Uint8Array> {
  const stream = new Response(buffer).body
  if (!stream) throw new Error('empty gzip payload')
  const unpacked = stream.pipeThrough(new DecompressionStream('gzip'))
  return new Uint8Array(await new Response(unpacked).arrayBuffer())
}

export async function readModelFile(env: Bindings, name: string): Promise<ArrayBuffer> {
  if (!allowedModelFile(name)) {
    throw new Error('unknown model file')
  }
  const cached = await env.MODELS?.get(`models/${name}`)
  if (cached) return cached.arrayBuffer()

  const remote = await fetch(`${env.HF_MODELS}/${name}`, {
    headers: { 'User-Agent': 'transcriptico-web/0.1' },
    redirect: 'follow',
  })
  if (!remote.ok) {
    throw new Error(`failed to fetch ${name}: ${remote.status}`)
  }
  const bytes = await remote.arrayBuffer()
  await env.MODELS?.put(`models/${name}`, bytes, {
    httpMetadata: { contentType: 'application/gzip' },
  })
  return bytes
}
