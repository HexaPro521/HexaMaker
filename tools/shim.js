// For the iPhone test: one instance is drawn with the ordinary command.
{
  const p = WebGL2RenderingContext.prototype, elements = p.drawElementsInstanced, arrays = p.drawArraysInstanced;
  p.drawElementsInstanced = function (m, n, t, o, i) { i === 1 ? this.drawElements(m, n, t, o) : elements.call(this, m, n, t, o, i); };
  p.drawArraysInstanced = function (m, f, n, i) { i === 1 ? this.drawArrays(m, f, n) : arrays.call(this, m, f, n, i); };
}
