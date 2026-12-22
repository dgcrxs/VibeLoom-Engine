/**
 * RendererBackend 稳定接缝与三级确定性降级链（docs/64 §2.2 / §9.2）。
 * 档1 WebGPU → 档2 WebGL2 → 档3 SVG DOM 保底；device/context lost 自动降一档并提示。
 * 三档消费同一份场景描述与同一线框数据，降级不改 scene_hash / source_hash / 渲染项 / 可见集合。
 * 后端标识仅外壳私有内存态，不进任何哈希、不落盘。
 */

import { BACKENDS, COPY } from '../scene/constants.js';
import { computeWireframe } from '../projection/wireframe.js';
import { SvgFallbackBackend } from './svg.js';
import { WebGl2Backend } from './webgl2.js';
import { WebGpuBackend } from './webgpu.js';

/**
 * 将整数 mm 线框投影到 NDC（[-1,1]），浮点转换仅发生在渲染层。
 * 使用 units.fixed_scale（1000）做 mm→米换算，再由 viewBox 归一化；
 * 顺序与坐标在三档一致，保证同源同帧（INV-F4-05/06）。
 */
export function toNdcSegments(wire, fixedScale = 1000) {
  const parts = wire.viewBox.split(' ').map(BigInt);
  const [bx, by, bw, bh] = parts;
  const scale = Number(fixedScale);
  const halfW = bw / 2n;
  const halfH = bh / 2n;
  const cx = bx + halfW;
  const cy = by + halfH;
  // NDC 归一化：先把整数 mm 除以 fixed_scale 换算为米（渲染层浮点），再按 viewBox 半宽/半高归一化。
  // 浮点仅在此渲染层出现，SVG 回退档全程整数。
  const out = { visible: [], dim: [] };
  const toNdc = (v, center, half) => {
    if (half === 0n) return 0;
    const meters = Number(v - center) / scale;
    const halfMeters = Number(half) / scale;
    const num = meters / halfMeters;
    return Math.max(-1, Math.min(1, num));
  };
  for (const box of wire.boxes) {
    const bucket = box.visible ? out.visible : out.dim;
    for (const [u1, v1, u2, v2] of box.lines) {
      bucket.push(
        toNdc(u1, cx, halfW), toNdc(-v1, -cy, halfH),
        toNdc(u2, cx, halfW), toNdc(-v2, -cy, halfH),
      );
    }
  }
  return out;
}

/** 计算当前帧三档共用的线框数据 */
export function buildFrame(scene, tBig, visibleSet, selectedNodeId) {
  return {
    t: tBig,
    wireframe: computeWireframe(scene, visibleSet),
    selectedNodeId: selectedNodeId || null,
  };
}

export class RendererChain {
  constructor({ onDegrade, lang = 'zh' } = {}) {
    this.onDegrade = typeof onDegrade === 'function' ? onDegrade : () => {};
    this.lang = lang;
    this.backends = [new WebGpuBackend(), new WebGl2Backend(), new SvgFallbackBackend()];
    this.index = this.backends.length - 1; // 初始安全指向保底档，绝不白屏
    this.active = this.backends[this.index];
    this.degraded = false;
    this.lastNotice = null;
    for (const b of this.backends) {
      b.onDeviceLost(() => this._handleDeviceLost(b.name));
    }
  }

  /** 依次探测：WebGPU → WebGL2 → SVG DOM 保底 */
  async probe() {
    let firstAvailable = -1;
    for (let i = 0; i < this.backends.length; i++) {
      const b = this.backends[i];
      try {
        const ok = await b.probe();
        if (ok) {
          if (firstAvailable === -1) firstAvailable = i;
          break;
        }
      } catch (_) {
        // 探测抛错视为该档不可用，继续降级
      }
    }
    this.index = firstAvailable === -1 ? this.backends.length - 1 : firstAvailable;
    this.active = this.backends[this.index];
    this.degraded = this.index > 0;
    if (this.degraded) {
      this.lastNotice = this._degradeMessage(this.index, false);
    } else {
      this.lastNotice = null;
    }
    return this.active.name;
  }

  render(scene, tBig, host, frame) {
    try {
      return this.active.render(scene, tBig, host, frame);
    } catch (_) {
      // 运行期渲染异常 → 自动降级一档，绝不白屏
      this._handleDeviceLost(this.active.name);
      return this.active.render(scene, tBig, host, frame);
    }
  }

  _handleDeviceLost(fromName) {
    if (this.index >= this.backends.length - 1) return;
    this.index += 1;
    this.active = this.backends[this.index];
    this.degraded = true;
    this.lastNotice = this._degradeMessage(this.index, true, fromName);
    this.onDegrade({
      backend: this.active.name,
      message: this.lastNotice,
      level: 'warning',
      code: null,
    });
  }

  _degradeMessage(index, lost, fromName) {
    const c = COPY[this.lang] || COPY.zh;
    const target = this.backends[index].name;
    const backendLabel = c.backendLabels[target] || target;
    if (lost) return c.degradeLost.replace('{backend}', backendLabel);
    if (fromName === undefined && target === BACKENDS.WEBGL2) return c.degradeWebgpuToWebgl2;
    return c.degradeToFallback;
  }

  dispose() {
    for (const b of this.backends) {
      if (typeof b.dispose === 'function') b.dispose();
    }
  }
}
