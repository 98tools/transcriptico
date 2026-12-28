export type AsrEvent = {
  type: string;
  words?: Array<{ text: string; start?: number; end?: number }>;
  open?: Array<{ text: string }>;
  tail?: Array<{ text: string }>;
};

type TinyExports = {
  memory: WebAssembly.Memory;
  tinyasr_alloc: (n: number) => number;
  tinyasr_dealloc: (p: number, n: number) => void;
  tinyasr_load: (
    asr: number,
    asrLen: number,
    vad: number,
    vadLen: number,
    err: number,
    errLen: number,
  ) => number;
  tinyasr_set_para: (m: number, para: number, paraLen: number, err: number, errLen: number) => number;
  tinyasr_free: (m: number) => void;
  tinyasr_session_new: (
    m: number,
    lang: number,
    clock: number,
    beam: number,
    lowCpu: number,
    err: number,
    errLen: number,
  ) => number;
  tinyasr_session_push: (s: number, pcm: number, n: number) => number;
  tinyasr_session_finish: (s: number) => number;
  tinyasr_session_free: (s: number) => void;
  tinyasr_clock: () => number;
  tinylid_alloc: (n: number) => number;
  tinylid_dealloc: (p: number, n: number) => void;
  tinylid_load: (model: number, len: number) => number;
  tinylid_set_vad: (m: number, vad: number, len: number) => number;
  tinylid_detect: (
    m: number,
    audio: number,
    n: number,
    candidates: number,
    langOut: number,
    langLen: number,
    pOut: number,
  ) => number;
  tinylid_free: (m: number) => void;
};

function readCString(memory: WebAssembly.Memory, ptr: number): string | null {
  if (!ptr) return null;
  const bytes = new Uint8Array(memory.buffer);
  let end = ptr;
  while (bytes[end]) end++;
  return new TextDecoder().decode(bytes.subarray(ptr, end));
}

export class TinyAsrRuntime {
  private readonly ex: TinyExports;
  private models: number;
  private lid: number;

  private constructor(ex: TinyExports) {
    this.ex = ex;
    this.models = 0;
    this.lid = 0;
  }

  static async create(wasmModule: WebAssembly.Module): Promise<TinyAsrRuntime> {
    const compiled = (await WebAssembly.instantiate(wasmModule, {
      env: { now: () => Date.now() / 1000 },
    })) as { exports?: WebAssembly.Exports; instance?: { exports: WebAssembly.Exports } };
    const exports = compiled.exports ?? compiled.instance?.exports;
    if (!exports) throw new Error("tinyasr wasm failed to instantiate");
    return new TinyAsrRuntime(exports as unknown as TinyExports);
  }

  private mem(): Uint8Array {
    return new Uint8Array(this.ex.memory.buffer);
  }

  private put(bytes: Uint8Array): [number, number] {
    const ptr = this.ex.tinyasr_alloc(bytes.length);
    this.mem().set(bytes, ptr);
    return [ptr, bytes.length];
  }

  private cstr(value: string): [number, number] {
    return this.put(new TextEncoder().encode(`${value}\0`));
  }

  loadModels(asr: Uint8Array, vad: Uint8Array, para?: Uint8Array): void {
    if (this.models) {
      this.ex.tinyasr_free(this.models);
      this.models = 0;
    }
    const a = this.put(asr);
    const v = this.put(vad);
    const err = this.ex.tinyasr_alloc(512);
    this.mem()[err] = 0;
    const models = this.ex.tinyasr_load(a[0], a[1], v[0], v[1], err, 512);
    const message = readCString(this.ex.memory, err);
    this.ex.tinyasr_dealloc(a[0], a[1]);
    this.ex.tinyasr_dealloc(v[0], v[1]);
    this.ex.tinyasr_dealloc(err, 512);
    if (!models) throw new Error(message || "tinyasr_load failed");
    if (para) {
      const p = this.put(para);
      const perr = this.ex.tinyasr_alloc(256);
      this.mem()[perr] = 0;
      const ok = this.ex.tinyasr_set_para(models, p[0], p[1], perr, 256);
      const pmsg = readCString(this.ex.memory, perr);
      this.ex.tinyasr_dealloc(p[0], p[1]);
      this.ex.tinyasr_dealloc(perr, 256);
      if (!ok) throw new Error(pmsg || "tinyasr_set_para failed");
    }
    this.models = models;
  }

  loadLid(model: Uint8Array, vad: Uint8Array): void {
    if (this.lid) {
      this.ex.tinylid_free(this.lid);
      this.lid = 0;
    }
    const m = this.ex.tinylid_alloc(model.length);
    this.mem().set(model, m);
    const lid = this.ex.tinylid_load(m, model.length);
    this.ex.tinylid_dealloc(m, model.length);
    if (!lid) throw new Error("tinylid_load failed");
    const v = this.ex.tinylid_alloc(vad.length);
    this.mem().set(vad, v);
    const ok = this.ex.tinylid_set_vad(lid, v, vad.length);
    this.ex.tinylid_dealloc(v, vad.length);
    if (ok !== 0) {
      this.ex.tinylid_free(lid);
      throw new Error("tinylid_set_vad failed");
    }
    this.lid = lid;
  }

  detect(audio: Float32Array, candidates: string): string | null {
    if (!this.lid) return null;
    const pcm = this.ex.tinyasr_alloc(audio.length * 4);
    new Float32Array(this.ex.memory.buffer, pcm, audio.length).set(audio);
    const cand = this.cstr(candidates);
    const langOut = this.ex.tinyasr_alloc(32);
    const pOut = this.ex.tinyasr_alloc(4);
    const rc = this.ex.tinylid_detect(this.lid, pcm, audio.length, cand[0], langOut, 32, pOut);
    const lang = rc === 1 ? readCString(this.ex.memory, langOut) : null;
    this.ex.tinyasr_dealloc(pcm, audio.length * 4);
    this.ex.tinyasr_dealloc(cand[0], cand[1]);
    this.ex.tinyasr_dealloc(langOut, 32);
    this.ex.tinyasr_dealloc(pOut, 4);
    return lang;
  }

  startSession(lang: string, beam: number): number {
    const l = this.cstr(lang);
    const err = this.ex.tinyasr_alloc(512);
    this.mem()[err] = 0;
    // Workers freeze Date.now()/performance.now() during CPU work, so a real
    // clock makes TinyASR think every decode took 0s and never throttle.
    // A null clock makes it estimate decode time from audio length instead.
    const session = this.ex.tinyasr_session_new(
      this.models,
      l[0],
      0,
      beam,
      0,
      err,
      512,
    );
    const message = readCString(this.ex.memory, err);
    this.ex.tinyasr_dealloc(l[0], l[1]);
    this.ex.tinyasr_dealloc(err, 512);
    if (!session) throw new Error(message || "could not start recognition");
    return session;
  }

  push(session: number, pcm: Float32Array): AsrEvent[] {
    const ptr = this.ex.tinyasr_alloc(pcm.length * 4);
    new Float32Array(this.ex.memory.buffer, ptr, pcm.length).set(pcm);
    const jsonPtr = this.ex.tinyasr_session_push(session, ptr, pcm.length);
    const json = readCString(this.ex.memory, jsonPtr) || "[]";
    this.ex.tinyasr_dealloc(ptr, pcm.length * 4);
    return JSON.parse(json) as AsrEvent[];
  }

  finish(session: number): AsrEvent[] {
    const jsonPtr = this.ex.tinyasr_session_finish(session);
    const json = readCString(this.ex.memory, jsonPtr) || "[]";
    this.ex.tinyasr_session_free(session);
    return JSON.parse(json) as AsrEvent[];
  }

  drop(session: number): void {
    this.ex.tinyasr_session_free(session);
  }
}
