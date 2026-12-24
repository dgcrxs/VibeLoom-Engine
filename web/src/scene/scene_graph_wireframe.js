/**
 * F6 场景图 SVG DOM 整数线框回退（docs/82 §10.3、docs/84 §8.3，不修改 web/src/render/svg.js）。
 * 与 F4 observe::svg / projection/wireframe.js 同源口径：整数 mm BigInt 正交 XY 投影、
 * viewBox 由 AABB 并集计算（pad = max(1, span/10)，整数截断；空场景 "0 0 1000 1000"）、确定性排序。
 * fixed_scale=1000 仅作为 data-fixed-scale 只读声明，SVG 坐标全程整数 mm，不做除法/浮点。
 *
 * 防 XSS：仅 document.createElementNS(SVG_NS, tag) + 属性白名单；禁 innerHTML / eval / outerHTML；
 * 所有数值经 BigInt 校验后 String() 写入，hash/node_id 经形态白名单校验后写入 data-*。
 * 视图缩放/平移/选中高亮属外壳私有状态，不进哈希、不回写 World。
 */

import { CANON_STR_RE, HASH_RE, MAX_CANON_STR_LEN } from './constants.js';
import { utf8Compare } from './schema.js';

const SVG_NS = 'http://www.w3.org/2000/svg';
const DEFAULT_VIEWBOX = '0 0 1000 1000';

/** SVG 属性白名单（docs/84 §8.3） */
const ATTR_WHITELIST = new Set([
  'viewBox', 'x1', 'y1', 'x2', 'y2', 'cx', 'cy', 'r', 'points',
  'class', 'data-source-hash', 'data-scene-graph-hash', 'data-node-id', 'data-fixed-scale',
]);

function safeAttrValue(name, value) {
  const s = String(value);
  if (name === 'data-node-id') {
    return CANON_STR_RE.test(s) && s.length <= MAX_CANON_STR_LEN ? s : '';
  }
  if (name === 'data-source-hash' || name === 'data-scene-graph-hash') {
    return HASH_RE.test(s) ? s : '';
  }
  return s;
}

function setAttr(el, name, value) {
  if (!ATTR_WHITELIST.has(name)) return;
  const safe = safeAttrValue(name, value);
  if (safe !== '') el.setAttribute(name, safe);
}

function createSvgEl(tag) {
  return document.createElementNS(SVG_NS, tag);
}

function padOf(span) {
  const p = span / 10n;
  return p < 1n ? 1n : p;
}

function bi(v) {
  const b = BigInt(v);
  return b.toString();
}

/**
 * 纯函数计算 F6 SVG 线框图元集合（无 DOM，便于单测）。
 * 返回 { viewBox, primitives, elementCount, empty }。
 * primitives 元素：{ node_id, tag, attrs }，attrs 值均为整数字符串/整数点串，按确定性顺序。
 */
export function computeSceneGraphWireframe(sceneGraph) {
  let minX = null;
  let minY = null;
  let maxX = null;
  let maxY = null;
  const items = [];

  function include(x, y) {
    const bx = BigInt(x);
    const by = BigInt(y);
    if (minX === null || bx < minX) minX = bx;
    if (minY === null || by < minY) minY = by;
    if (maxX === null || bx > maxX) maxX = bx;
    if (maxY === null || by > maxY) maxY = by;
  }

  // 2D 图元（shape2d[]）
  for (const shape of sceneGraph.shape2d || []) {
    const d = shape.data;
    const lines = [];
    let primitive = null;
    if (shape.kind === 'rect') {
      const x = BigInt(d.x);
      const y = BigInt(d.y);
      const x1 = x + BigInt(d.w);
      const y1 = y + BigInt(d.h);
      include(x, y); include(x1, y); include(x1, y1); include(x, y1);
      lines.push([x, y, x1, y], [x1, y, x1, y1], [x1, y1, x, y1], [x, y1, x, y]);
    } else if (shape.kind === 'circle') {
      const cx = BigInt(d.cx);
      const cy = BigInt(d.cy);
      const r = BigInt(d.r);
      include(cx - r, cy - r); include(cx + r, cy + r);
      primitive = { node_id: shape.node_id, tag: 'circle', attrs: { cx: bi(cx), cy: bi(cy), r: bi(r) } };
    } else if (shape.kind === 'polyline') {
      const pts = d.points.map(([x, y]) => [BigInt(x), BigInt(y)]);
      for (const [x, y] of pts) include(x, y);
      primitive = {
        node_id: shape.node_id,
        tag: 'polyline',
        attrs: { points: pts.map(([x, y]) => `${x.toString()},${y.toString()}`).join(' ') },
      };
    } else if (shape.kind === 'line') {
      const x0 = BigInt(d.x0);
      const y0 = BigInt(d.y0);
      const x1 = BigInt(d.x1);
      const y1 = BigInt(d.y1);
      include(x0, y0); include(x1, y1);
      lines.push([x0, y0, x1, y1]);
    }
    if (primitive) items.push({ order: 0, item: primitive });
    for (const [x1, y1, x2, y2] of lines) {
      items.push({
        order: 0,
        item: {
          node_id: shape.node_id,
          tag: 'line',
          attrs: { x1: bi(x1), y1: bi(y1), x2: bi(x2), y2: bi(y2) },
        },
      });
    }
  }

  // 3D 派生网格（derived_meshes[]）：正交 XY 投影，faces → 唯一棱，去重确定性升序
  for (const mesh of sceneGraph.derived_meshes || []) {
    const verts = (mesh.vertices || []).map(([x, y, z]) => [BigInt(x), BigInt(y), BigInt(z)]);
    for (const [x, y] of verts) include(x, y);
    if (verts.length === 0) continue;
    const edgeMap = new Map();
    for (const [i, j, k] of mesh.faces || []) {
      for (const [a, b] of [[i, j], [j, k], [k, i]]) {
        const va = verts[a];
        const vb = verts[b];
        if (!va || !vb) continue;
        const p1 = [va[0], va[1]];
        const p2 = [vb[0], vb[1]];
        if (p1[0] > p2[0] || (p1[0] === p2[0] && p1[1] > p2[1])) {
          edgeMap.set(`${p2[0]},${p2[1]}|${p1[0]},${p1[1]}`, [p2, p1]);
        } else {
          edgeMap.set(`${p1[0]},${p1[1]}|${p2[0]},${p2[1]}`, [p1, p2]);
        }
      }
    }
    const sortedEdges = [...edgeMap.values()].sort((e1, e2) => {
      if (e1[0][0] !== e2[0][0]) return e1[0][0] < e2[0][0] ? -1 : 1;
      if (e1[0][1] !== e2[0][1]) return e1[0][1] < e2[0][1] ? -1 : 1;
      if (e1[1][0] !== e2[1][0]) return e1[1][0] < e2[1][0] ? -1 : 1;
      if (e1[1][1] !== e2[1][1]) return e1[1][1] < e2[1][1] ? -1 : 1;
      return 0;
    });
    for (const [p1, p2] of sortedEdges) {
      items.push({
        order: 1,
        deriveTag: mesh.derive_tag,
        item: {
          node_id: mesh.node_id,
          tag: 'line',
          attrs: { x1: bi(p1[0]), y1: bi(p1[1]), x2: bi(p2[0]), y2: bi(p2[1]) },
        },
      });
    }
  }

  // 统一按 node_id 字节序遍历，同 id 按类别与 derive_tag 固定 tie-break，无顺序歧义
  items.sort((a, b) => {
    const c = utf8Compare(a.item.node_id, b.item.node_id);
    if (c !== 0) return c;
    if (a.order !== b.order) return a.order - b.order;
    return (a.deriveTag || 0) - (b.deriveTag || 0);
  });
  const primitives = items.map((x) => x.item);

  let viewBox = DEFAULT_VIEWBOX;
  if (minX !== null) {
    const spanX = maxX - minX;
    const spanY = maxY - minY;
    const padX = padOf(spanX);
    const padY = padOf(spanY);
    viewBox = [
      (minX - padX).toString(),
      (minY - padY).toString(),
      (spanX + padX * 2n).toString(),
      (spanY + padY * 2n).toString(),
    ].join(' ');
  }
  return { viewBox, primitives, elementCount: primitives.length, empty: primitives.length === 0 };
}

/**
 * 以 SVG DOM 渲染 F6 场景图（首帧必呈现，任何环境不白屏）。
 * @param {object} sceneGraph 冻结的场景图描述
 * @param {HTMLElement} host 画布容器
 * @param {{selectedNodeId?: string}} options 外壳私有选中态
 * @returns {SVGElement | null}
 */
export function renderSceneGraphWireframe(sceneGraph, host, options = {}) {
  if (!host || typeof document === 'undefined' || typeof document.createElementNS !== 'function') {
    return null;
  }
  const wire = computeSceneGraphWireframe(sceneGraph);
  const svg = createSvgEl('svg');
  setAttr(svg, 'viewBox', wire.viewBox);
  setAttr(svg, 'class', 'scene-svg scene-graph-svg');
  setAttr(svg, 'data-source-hash', sceneGraph.source_hash);
  setAttr(svg, 'data-scene-graph-hash', sceneGraph.scene_graph_hash);
  setAttr(svg, 'data-fixed-scale', sceneGraph.units.fixed_scale);

  const selected = options.selectedNodeId && CANON_STR_RE.test(String(options.selectedNodeId))
    ? String(options.selectedNodeId) : null;

  for (const p of wire.primitives) {
    const el = createSvgEl(p.tag);
    setAttr(el, 'data-node-id', p.node_id);
    setAttr(el, 'class', selected && selected === p.node_id ? 'wire-selected-line' : 'wire-visible');
    for (const [name, value] of Object.entries(p.attrs)) {
      setAttr(el, name, value);
    }
    svg.appendChild(el);
  }
  host.replaceChildren(svg);
  return svg;
}
