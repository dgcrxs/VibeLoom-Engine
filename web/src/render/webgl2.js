/**
 * 档 2 · WebGL2 回退（gl.LINES 线框，docs/64 §2.2）。
 * 消费与 SVG 回退档相同的整数线框数据，浮点归一化仅在本渲染层发生。
 * webglcontextlost → 触发降级回调，由 RendererChain 自动降一档；不写任何状态。
 */

import { BACKENDS } from '../scene/constants.js';
import { toNdcSegments } from './backend.js';

const VS = `#version 300 es
in vec2 a_pos;
void main() { gl_Position = vec4(a_pos, 0.0, 1.0); }
`;

const FS = `#version 300 es
precision mediump float;
uniform vec4 u_color;
out vec4 outColor;
void main() { outColor = u_color; }
`;

function compile(gl, type, src) {
  const sh = gl.createShader(type);
  gl.shaderSource(sh, src);
  gl.compileShader(sh);
  if (!gl.getShaderParameter(sh, gl.COMPILE_STATUS)) {
    gl.deleteShader(sh);
    return null;
  }
  return sh;
}

export class WebGl2Backend {
  constructor() {
    this.name = BACKENDS.WEBGL2;
    this._lostCb = null;
    this._canvas = null;
    this._gl = null;
    this._onLostEvent = null;
  }

  async probe() {
    if (typeof document === 'undefined') return false;
    const probeCanvas = document.createElement('canvas');
    const gl = probeCanvas.getContext('webgl2');
    return gl !== null;
  }

  render(scene, tBig, host, frame) {
    let canvas = this._canvas;
    let gl = this._gl;
    if (!canvas || canvas.parentNode !== host) {
      if (this._onLostEvent && this._canvas) {
        this._canvas.removeEventListener('webglcontextlost', this._onLostEvent);
      }
      canvas = document.createElement('canvas');
      canvas.setAttribute('data-backend', BACKENDS.WEBGL2);
      canvas.setAttribute('data-render-items', String(scene.render_items.length));
      canvas.setAttribute('data-t', tBig.toString());
      host.replaceChildren(canvas);
      gl = canvas.getContext('webgl2', { antialias: false, preserveDrawingBuffer: true });
      if (!gl) throw new Error('webgl2 context unavailable');
      this._canvas = canvas;
      this._gl = gl;
      this._onLostEvent = (ev) => {
        ev.preventDefault();
        if (this._lostCb) this._lostCb();
      };
      canvas.addEventListener('webglcontextlost', this._onLostEvent, false);
    }

    canvas.setAttribute('data-t', tBig.toString());
    canvas.setAttribute('data-render-items', String(scene.render_items.length));
    canvas.width = Math.max(1, host.clientWidth || 800);
    canvas.height = Math.max(1, host.clientHeight || 600);
    gl.viewport(0, 0, canvas.width, canvas.height);

    const vs = compile(gl, gl.VERTEX_SHADER, VS);
    const fs = compile(gl, gl.FRAGMENT_SHADER, FS);
    if (!vs || !fs) throw new Error('webgl2 shader compile failed');
    const prog = gl.createProgram();
    gl.attachShader(prog, vs);
    gl.attachShader(prog, fs);
    gl.linkProgram(prog);
    if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) throw new Error('webgl2 program link failed');
    gl.useProgram(prog);
    gl.deleteShader(vs);
    gl.deleteShader(fs);

    const buf = gl.createBuffer();
    const loc = gl.getAttribLocation(prog, 'a_pos');
    const colorLoc = gl.getUniformLocation(prog, 'u_color');
    const wire = frame && frame.wireframe ? frame.wireframe : null;
    const segs = toNdcSegments(wire, scene.units.fixed_scale);

    gl.enableVertexAttribArray(loc);
    gl.bindBuffer(gl.ARRAY_BUFFER, buf);
    gl.vertexAttribPointer(loc, 2, gl.FLOAT, false, 0, 0);

    // 确定性背景与描边色（仅表现层，不进哈希）
    const bg = scene.render_settings ? scene.render_settings.background : [0, 0, 0];
    gl.clearColor(bg[0] / 255, bg[1] / 255, bg[2] / 255, 1);
    gl.clear(gl.COLOR_BUFFER_BIT);

    const draw = (arr, color) => {
      if (!arr || arr.length === 0) return;
      gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(arr), gl.STATIC_DRAW);
      gl.uniform4f(colorLoc, color[0], color[1], color[2], 1);
      gl.drawArrays(gl.LINES, 0, arr.length / 2);
    };
    draw(segs.dim, [0.23, 0.28, 0.35]);   // --color-border-strong
    draw(segs.visible, [0.13, 0.83, 0.93]); // --color-primary

    gl.deleteBuffer(buf);
    gl.deleteProgram(prog);
    return canvas;
  }

  onDeviceLost(cb) {
    this._lostCb = typeof cb === 'function' ? cb : null;
  }

  dispose() {
    if (this._onLostEvent && this._canvas) {
      this._canvas.removeEventListener('webglcontextlost', this._onLostEvent);
    }
    this._lostCb = null;
  }
}
