importScripts("./threads.js");

let x = null;
const models = {};
const BEAM = 1;
let S = 0, M = 0;
function put(b) { const p = x.tinyasr_alloc(b.length); mem().set(b, p); return [p, b.length]; }
function cstr(s) { return put(new TextEncoder().encode(s + "\0")); }
function free([p, n]) { x.tinyasr_dealloc(p, n); }
function withPcm(a, f) {
  const p = x.tinyasr_alloc(a.length * 4);
  new Float32Array(MEM.buffer, p, a.length).set(a);
  try { return f(p); } finally { x.tinyasr_dealloc(p, a.length * 4); }
}
let vad = null, para = null;

function load(file, buf) {
  if (models[file]) return;
  const a = put(new Uint8Array(buf)), v = put(vad), err = x.tinyasr_alloc(256);
  const m = x.tinyasr_load(a[0], a[1], v[0], v[1], err, 256);
  free(a); free(v);
  const e = str(err); x.tinyasr_dealloc(err, 256);
  if (!m) throw new Error(e || "could not load " + file);
  if (para) {
    const pb = put(para), pe = x.tinyasr_alloc(256);
    x.tinyasr_set_para(m, pb[0], pb[1], pe, 256);
    free(pb); x.tinyasr_dealloc(pe, 256);
  }
  if (H) x.tinyasr_set_parallel_for(m, x.tinyasr_web_parallel_for(), 0, H + 1);
  models[file] = m;
}
function stop() {
  if (!S) return [];
  const ev = JSON.parse(str(x.tinyasr_session_finish(S)));
  x.tinyasr_session_free(S); S = 0;
  return ev;
}

onmessage = async (ev) => {
  const m = ev.data;
  try {
    if (m.type === "init") {
      vad = new Uint8Array(m.vad);
      para = m.para ? new Uint8Array(m.para) : null;
      x = await instantiate(m, "tinyasr");
      postMessage({ type: "ready", threads: H + 1 });
    } else if (m.type === "model") {
      load(m.file, m.buf);
      postMessage({ type: "loaded", file: m.file });
    } else if (m.type === "start") {
      stop();
      M = models[m.file];
      const l = cstr(m.langs), s0 = m.start ? cstr(m.start) : null;
      S = x.tinyasr_session_new(M, l[0], s0 ? s0[0] : 0, x.tinyasr_clock(), BEAM, 0);
      free(l); if (s0) free(s0);
    } else if (m.type === "replay") {
      if (S) { x.tinyasr_session_free(S); S = 0; }
      M = models[m.file];
      const l = cstr(m.langs), s0 = cstr((m.start || m.langs.split(",")[0]));
      S = x.tinyasr_session_new(M, l[0], s0[0], x.tinyasr_clock(), BEAM, 0);
      free(l); free(s0);
      const events = [];
      for (const c of m.chunks) events.push(...JSON.parse(str(withPcm(c, (p) => x.tinyasr_session_push(S, p, c.length)))));
      postMessage({ type: "events", reset: true, ev: events });
      if (m.finish) {
        const done = stop();
        postMessage({ type: "events", ev: done });
        postMessage({ type: "stopped" });
      }
    } else if (m.type === "audio") {
      if (S) postMessage({ type: "events", ev: JSON.parse(str(withPcm(m.x, (p) => x.tinyasr_session_push(S, p, m.x.length)))) });
    } else if (m.type === "stop") {
      const done = stop();
      postMessage({ type: "events", ev: done });
      postMessage({ type: "stopped" });
    } else if (m.type === "file") {
      stop();
      const l = cstr(m.langs);
      const totalSec = m.x.length / 16000;
      const f = x.tinyasr_file_new(models[m.file], l[0], BEAM);
      free(l);
      const words = [];
      const drain = () => {
        for (let r; (r = x.tinyasr_file_next(f));) {
          const piece = JSON.parse(str(r));
          words.push(...piece);
          postMessage({ type: "filewords", words: piece });
          postMessage({ type: "progress", done: totalSec > 0 ? Math.min(1, x.tinyasr_file_position(f) / totalSec) : 1, lang: str(x.tinyasr_file_lang(f)) });
        }
      };
      for (let off = 0; off < m.x.length; off += 80000) {
        const ch = m.x.subarray(off, Math.min(off + 80000, m.x.length));
        withPcm(ch, (p) => x.tinyasr_file_push(f, p, ch.length));
        drain();
      }
      x.tinyasr_file_finish(f);
      drain();
      const lang = str(x.tinyasr_file_lang(f));
      x.tinyasr_file_free(f);
      postMessage({ type: "filedone", lang, words });
    }
  } catch (err) {
    postMessage({ type: "error", text: String(err && err.stack || err) });
  }
};
