/**
 * 档 1 · WebGPU 优先探测（line-list 线框，docs/64 §2.2）。
 * 仅探测浏览器本地 API（navigator.gpu），不访问网络；device lost → 降级回调。
 * 沙盒无 GPU 时 probe 失败属预期，自动降级到 WebGL2 / SVG DOM 保底档。
 */

import { BACKENDS } from '../scene/constants.js';
import { toNdcSegments } from './backend.js';

const WGSL = `
@vertex
fn vs(@location(0) pos: vec2<f32>) -> @builtin(position) vec4<f32> {
  return vec4<f32>(pos, 0.0, 1.0);
}
@fragment
fn fs(@location(0) color: vec4<f32>) -> @location(0) vec4<f32> {
  return color;
}
`;

export class WebGpuBackend {
  constructor() {
    this.name = BACKENDS.WEBGPU;
    this._lostCb = null;
    this._device = null;
  }

  async probe() {
    if (typeof navigator === 'undefined' || !navigator.gpu) return false;
    const adapter = await navigator.gpu.requestAdapter();
    if (!adapter) return false;
    const device = await adapter.requestDevice();
    if (!device) return false;
    this._device = device;
    device.lost.then(() => {
      this._device = null;
      if (this._lostCb) this._lostCb();
    }).catch(() => {});
    return true;
  }

  render(scene, tBig, host, frame) {
    const device = this._device;
    if (!device) throw new Error('webgpu device unavailable');
    const canvas = document.createElement('canvas');
    canvas.setAttribute('data-backend', BACKENDS.WEBGPU);
    canvas.setAttribute('data-render-items', String(scene.render_items.length));
    canvas.setAttribute('data-t', tBig.toString());
    host.replaceChildren(canvas);

    const context = canvas.getContext('webgpu');
    if (!context) throw new Error('webgpu context unavailable');
    const format = navigator.gpu.getPreferredCanvasFormat();
    canvas.width = Math.max(1, host.clientWidth || 800);
    canvas.height = Math.max(1, host.clientHeight || 600);
    context.configure({ device, format, alphaMode: 'opaque' });

    const module = device.createShaderModule({ code: WGSL });
    const pipeline = device.createRenderPipeline({
      layout: 'auto',
      vertex: {
        module,
        entryPoint: 'vs',
        buffers: [{ arrayStride: 24, attributes: [
          { shaderLocation: 0, offset: 0, format: 'float32x2' },
          { shaderLocation: 1, offset: 8, format: 'float32x4' },
        ] }],
      },
      fragment: { module, entryPoint: 'fs', targets: [{ format }] },
      primitive: { topology: 'line-list' },
    });

    const wire = frame && frame.wireframe ? frame.wireframe : null;
    const segs = toNdcSegments(wire, scene.units.fixed_scale);
    const pack = (arr, color) => {
      const out = [];
      for (let i = 0; i < arr.length; i += 2) {
        out.push(arr[i], arr[i + 1], color[0], color[1], color[2], 1);
      }
      return out;
    };
    const bg = scene.render_settings ? scene.render_settings.background : [0, 0, 0];
    const vertices = new Float32Array([
      ...pack(segs.dim, [0.23, 0.28, 0.35]),
      ...pack(segs.visible, [0.13, 0.83, 0.93]),
    ]);
    let vbuf = null;
    if (vertices.length > 0) {
      vbuf = device.createBuffer({
        size: vertices.byteLength,
        usage: GPUBufferUsage.VERTEX | GPUBufferUsage.COPY_DST,
      });
      device.queue.writeBuffer(vbuf, 0, vertices);
    }

    const encoder = device.createCommandEncoder();
    const pass = encoder.beginRenderPass({
      colorAttachments: [{
        view: context.getCurrentTexture().createView(),
        clearValue: { r: bg[0] / 255, g: bg[1] / 255, b: bg[2] / 255, a: 1 },
        loadOp: 'clear',
        storeOp: 'store',
      }],
    });
    pass.setPipeline(pipeline);
    if (vbuf) {
      pass.setVertexBuffer(0, vbuf);
      pass.draw(vertices.length / 6);
    }
    pass.end();
    device.queue.submit([encoder.finish()]);
    if (vbuf) vbuf.destroy();
    return canvas;
  }

  onDeviceLost(cb) {
    this._lostCb = typeof cb === 'function' ? cb : null;
  }

  dispose() {
    this._lostCb = null;
    this._device = null;
  }
}
