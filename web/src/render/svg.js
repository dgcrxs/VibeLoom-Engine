/**
 * 档 3 · 无 GPU 确定性回退（SVG DOM 保底档）。
 * 与 CLI observe::svg 同源算法（docs/64 §6.4）：整数 mm 坐标、固定棱序、可见项高亮描边。
 * 只使用 document.createElementNS + 属性白名单，禁止 innerHTML / 字符串拼接（防 XSS）。
 * 任何浏览器 / headless 必可用，绝不白屏。
 */

import { BACKENDS } from '../scene/constants.js';
import { computeWireframe } from '../projection/wireframe.js';

const SVG_NS = 'http://www.w3.org/2000/svg';

/** 属性白名单：仅允许以下属性名写入 SVG 元素 */
const ATTR_WHITELIST = new Set([
  'viewBox', 'preserveAspectRatio', 'class', 'data-backend', 'data-render-items',
  'data-t', 'data-node-id', 'data-visible', 'data-source-hash', 'data-scene-hash',
  'data-fixed-scale', 'x1', 'y1', 'x2', 'y2', 'stroke', 'stroke-width',
]);

function setAttr(el, name, value) {
  if (!ATTR_WHITELIST.has(name)) return;
  el.setAttribute(name, String(value));
}

function createSvgEl(tag) {
  return document.createElementNS(SVG_NS, tag);
}

export class SvgFallbackBackend {
  constructor() {
    this.name = BACKENDS.FALLBACK;
    this._lostCb = null;
  }

  async probe() {
    return typeof document !== 'undefined' && typeof document.createElementNS === 'function';
  }

  render(scene, tBig, host, frame) {
    const wire = frame && frame.wireframe ? frame.wireframe : computeWireframe(scene, new Set());
    const svg = createSvgEl('svg');
    setAttr(svg, 'viewBox', wire.viewBox);
    setAttr(svg, 'preserveAspectRatio', 'xMidYMid meet');
    setAttr(svg, 'data-backend', BACKENDS.FALLBACK);
    setAttr(svg, 'data-source-hash', scene.source_hash);
    setAttr(svg, 'data-scene-hash', scene.scene_hash);
    setAttr(svg, 'data-render-items', scene.render_items.length);
    setAttr(svg, 'data-visible', wire.boxes.filter((b) => b.visible).length);
    setAttr(svg, 'data-fixed-scale', scene.units.fixed_scale);
    setAttr(svg, 'data-t', tBig.toString());
    setAttr(svg, 'class', 'scene-svg');

    const frag = document.createDocumentFragment();
    for (const box of wire.boxes) {
      const group = createSvgEl('g');
      setAttr(group, 'data-node-id', box.node_id);
      setAttr(group, 'data-visible', box.visible ? 'true' : 'false');
      for (const [u1, v1, u2, v2] of box.lines) {
        const line = createSvgEl('line');
        setAttr(line, 'x1', u1.toString());
        setAttr(line, 'y1', v1.toString());
        setAttr(line, 'x2', u2.toString());
        setAttr(line, 'y2', v2.toString());
        setAttr(line, 'class', box.visible ? 'wire-visible' : 'wire-dim');
        group.appendChild(line);
      }
      svg.appendChild(group);
    }

    // 选中高亮（外壳私有，仅查看；细描边，不显示属性编辑面板）
    if (frame && frame.selectedNodeId) {
      const sel = createSvgEl('g');
      setAttr(sel, 'data-node-id', frame.selectedNodeId);
      setAttr(sel, 'class', 'wire-selected');
      for (const box of wire.boxes) {
        if (box.node_id !== frame.selectedNodeId) continue;
        for (const [u1, v1, u2, v2] of box.lines) {
          const line = createSvgEl('line');
          setAttr(line, 'x1', u1.toString());
          setAttr(line, 'y1', v1.toString());
          setAttr(line, 'x2', u2.toString());
          setAttr(line, 'y2', v2.toString());
          setAttr(line, 'class', 'wire-selected-line');
          sel.appendChild(line);
        }
      }
      frag.appendChild(sel);
    }

    svg.appendChild(frag);
    host.replaceChildren(svg);
    return svg;
  }

  onDeviceLost(cb) {
    this._lostCb = typeof cb === 'function' ? cb : null;
  }

  dispose() {
    this._lostCb = null;
  }
}
