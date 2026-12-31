// For the iPhone test: writes down what WebGL refuses.
{
  const say = (s) => { (window.__gl ||= []).length < 40 && window.__gl.push(s); };
  say("gpu " + !!navigator.gpu);
  const get = HTMLCanvasElement.prototype.getContext;
  HTMLCanvasElement.prototype.getContext = function (kind, o) {
    const c = get.call(this, kind, o);
    if (/webgl|webgpu/.test(kind)) { say(`context ${kind} ${JSON.stringify(o)} ${this.id} ${this.width}x${this.height} ${!!c}`); this.addEventListener("webglcontextlost", (e) => say("LOST " + e.statusMessage)); }
    return c;
  };
  for (const T of [window.WebGL2RenderingContext, window.WebGLRenderingContext]) for (const k of Object.getOwnPropertyNames(T.prototype)) {
    const d = Object.getOwnPropertyDescriptor(T.prototype, k);
    if (typeof d.value !== "function" || k === "getError" || k === "isContextLost") continue;
    let seen = 0;
    T.prototype[k] = function (...a) {
      const r = d.value.apply(this, a);
      if (/^(create|fence)/.test(k) && !r) say(`${k} gave nothing, lost ${this.isContextLost()}`);
      if (/^(buffer|tex|renderbuffer|link|compile|copy|blit|draw|clientWait)/.test(k) && seen++ < 60) { const e = this.getError(); if (e) say(`${k}(${a.map((x) => x?.byteLength ?? x).join(",")}) error ${e}`); }
      return r;
    };
  }
}
