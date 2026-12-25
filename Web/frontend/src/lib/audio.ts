export const SAMPLE_RATE = 16000

export const AUDIO_ACCEPT =
  'audio/*,video/*,.wav,.mp3,.m4a,.aac,.ogg,.opus,.flac,.amr,.3gp,.webm,.aiff,.aif,.caf,.wma,.mp4,.mkv,.mov'

export async function decodeToMono16k(data: ArrayBuffer): Promise<Float32Array> {
  const tmp = new AudioContext()
  try {
    const decoded = await tmp.decodeAudioData(data.slice(0))
    const frames = Math.max(1, Math.ceil(decoded.duration * SAMPLE_RATE))
    const offline = new OfflineAudioContext(1, frames, SAMPLE_RATE)
    const source = offline.createBufferSource()
    source.buffer = decoded
    source.connect(offline.destination)
    source.start()
    const rendered = await offline.startRendering()
    return rendered.getChannelData(0).slice()
  } finally {
    await tmp.close()
  }
}

export function concatPcm(chunks: Float32Array[]): Float32Array {
  const n = chunks.reduce((sum, chunk) => sum + chunk.length, 0)
  const out = new Float32Array(n)
  let offset = 0
  for (const chunk of chunks) {
    out.set(chunk, offset)
    offset += chunk.length
  }
  return out
}

export function rms(chunk: Float32Array): number {
  if (chunk.length === 0) return 0
  let sum = 0
  for (let i = 0; i < chunk.length; i++) sum += chunk[i] * chunk[i]
  return Math.sqrt(sum / chunk.length)
}

const WORKLET = `class P extends AudioWorkletProcessor{constructor(){super();this.r=sampleRate/16000;this.t=0;this.p=0;this.q=0;this.o=[]}
process(i){const c=i[0]&&i[0][0];if(!c)return true;const r=this.r,n=c.length,x=new Float32Array(n);
for(let j=0;j<n;j++){const a=j>0?c[j-1]:this.p,b=c[j],d=j+1<n?c[j+1]:c[j];x[j]=r>=2?(a+b+d)/3:b}
let t=this.t;while(t<n-1){const k=Math.floor(t),f=t-k,a=k<0?this.q:x[k];this.o.push(a+(x[k+1]-a)*f);t+=r}
this.t=t-n;this.p=c[n-1];this.q=x[n-1];
if(this.o.length>=640){const o=Float32Array.from(this.o);this.o=[];this.port.postMessage(o,[o.buffer])}return true}}
registerProcessor("transcriptico-pcm",P)`

export type MicHandle = {
  stream: MediaStream
  ctx: AudioContext
  stop: () => void
}

export async function openMic(onChunk: (pcm: Float32Array) => void, raw = true): Promise<MicHandle> {
  if (!navigator.mediaDevices?.getUserMedia) {
    throw new Error('No microphone found')
  }
  const stream = await navigator.mediaDevices.getUserMedia({
    audio: raw
      ? { echoCancellation: false, noiseSuppression: false, autoGainControl: false, channelCount: 1 }
      : true,
  })
  const ctx = new AudioContext()
  const moduleUrl = URL.createObjectURL(new Blob([WORKLET], { type: 'text/javascript' }))
  try {
    await ctx.audioWorklet.addModule(moduleUrl)
  } finally {
    URL.revokeObjectURL(moduleUrl)
  }
  const src = ctx.createMediaStreamSource(stream)
  const node = new AudioWorkletNode(ctx, 'transcriptico-pcm')
  node.port.onmessage = (ev) => onChunk(ev.data as Float32Array)
  src.connect(node)
  if (ctx.state === 'suspended') await ctx.resume()
  return {
    stream,
    ctx,
    stop: () => {
      stream.getTracks().forEach((track) => track.stop())
      void ctx.close()
    },
  }
}
