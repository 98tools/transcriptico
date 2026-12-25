importScripts("./threads.js");

let ex, h, n;
onmessage = async (ev) => {
  const m = ev.data;
  try {
    if (m.type === "init") {
      ex = await instantiate(m, "tinyasr");
      const b = new Uint8Array(m.model), p = ex.tinylid_alloc(b.length);
      mem().set(b, p);
      h = ex.tinylid_load(p, b.length); ex.tinylid_dealloc(p, b.length);
      if (m.vad) {
        const v = new Uint8Array(m.vad), vp = ex.tinylid_alloc(v.length);
        mem().set(v, vp);
        ex.tinylid_set_vad(h, vp, v.length);
        ex.tinylid_dealloc(vp, v.length);
      }
      if (H) ex.tinylid_set_parallel_for(h, ex.tinyasr_web_parallel_for(), 0, H + 1);
      n = ex.tinylid_num_languages(h);
      const langs = [];
      for (let i = 0; i < n; i++) langs.push(str(ex.tinylid_language(h, i)));
      postMessage({ type: "ready", langs, threads: H + 1 });
    } else if (m.type === "predict") {
      let audio = m.x;
      if (ex.tinylid_speech) {
        const inP = ex.tinylid_alloc(m.x.length * 4);
        new Float32Array(MEM.buffer, inP, m.x.length).set(m.x);
        const outP = ex.tinylid_alloc(m.x.length * 4);
        const kept = ex.tinylid_speech(h, inP, m.x.length, outP);
        if (kept > 0) audio = new Float32Array(MEM.buffer, outP, kept).slice();
        ex.tinylid_dealloc(inP, m.x.length * 4);
        ex.tinylid_dealloc(outP, m.x.length * 4);
      }
      const a = ex.tinylid_alloc(audio.length * 4), o = ex.tinylid_alloc(n * 4);
      new Float32Array(MEM.buffer, a, audio.length).set(audio);
      const predict = H ? ex.tinylid_predict_parallel : ex.tinylid_predict;
      const rc = predict(h, a, audio.length, 16000, m.exact ? 1 : 0, o);
      let probs = rc === 0 ? new Float32Array(MEM.buffer, o, n).slice() : null;
      if (probs && m.allowed) {
        const allowed = new TextEncoder().encode(m.allowed + "\0");
        const ap = ex.tinylid_alloc(allowed.length);
        mem().set(allowed, ap);
        const out = ex.tinylid_alloc(n * 4);
        new Float32Array(MEM.buffer, out, n).set(probs);
        ex.tinylid_restrict(h, out, ap, out);
        probs = new Float32Array(MEM.buffer, out, n).slice();
        ex.tinylid_dealloc(ap, allowed.length);
        ex.tinylid_dealloc(out, n * 4);
      }
      ex.tinylid_dealloc(a, audio.length * 4); ex.tinylid_dealloc(o, n * 4);
      postMessage({ type: "probs", id: m.id, probs });
    }
  } catch (err) {
    postMessage({ type: "error", text: String(err && err.stack || err) });
  }
};
