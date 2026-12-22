/**
 * 整数 AABB → 2D 线框折线（与后端 engine/vibeloom-observe/src/svg.rs 逐元素同源）。
 * 全程整数（BigInt），无浮点、无时间戳/随机/路径；固定顶点序与 12 棱序。
 *
 * 后端 svg.rs 顶部注释锁定的坐标映射公式（docs/64 §6.4 / INV-F4-04/06）：
 *   1. viewBox：对所有 Box aabb=[x,y,z,sx,sy,sz] 取 min/max 并集（i128 加宽），
 *      span = max − min（x/y 轴），pad_a = max(1, span_a / 10)（整数截断），
 *      vb = (min_x − pad_x, min_y − pad_y, span_x + 2·pad_x, span_y + 2·pad_y)；
 *      空场景确定性默认 "0 0 1000 1000"。
 *   2. 屏幕坐标：正交沿 Z 轴投影，screen_x = px, screen_y = py（不投影相机姿态、无透视除法）。
 *   3. 顶点序与 12 棱序：与后端固定表逐项一致。
 *   4. 可见集合：frame_summary.visible（NodeId 字节序升序）；Web 播放时按 frustum 同口径采样。
 */

/** 8 顶点固定序（正交 XY 投影，z 仅说明棱属于哪一层；与后端 svg.rs 同表） */
export const VERTEX_ORDER = Object.freeze([
  [0, 0], [1, 0], [0, 1], [1, 1],
  [0, 0], [1, 0], [0, 1], [1, 1],
]);

/** Box 12 条棱固定序（与后端 svg.rs EDGES 逐项一致） */
export const EDGES = Object.freeze([
  [0, 1], [1, 3], [3, 2], [2, 0],
  [4, 5], [5, 7], [7, 6], [6, 4],
  [0, 4], [1, 5], [2, 6], [3, 7],
]);

/** 生成单个 Box 的 8 个 2D 顶点（BigInt 对，正交沿 Z 投影） */
export function boxVertices(aabb) {
  const x = BigInt(aabb[0]);
  const y = BigInt(aabb[1]);
  const sx = BigInt(aabb[3]);
  const sy = BigInt(aabb[4]);
  const x1 = x + sx;
  const y1 = y + sy;
  return VERTEX_ORDER.map(([ox, oy]) => [ox ? x1 : x, oy ? y1 : y]);
}

/** pad = max(1, span / 10)（整数截断，与后端 pad_of 一致） */
function padOf(span) {
  const p = span / 10n;
  return p < 1n ? 1n : p;
}

/**
 * 计算整场景线框数据（整数 mm 坐标，与 CLI SVG 同源）。
 * @param {object} scene 冻结场景描述
 * @param {Set<string>} visibleSet 当前时刻可见 node_id 集合
 */
export function computeWireframe(scene, visibleSet = new Set()) {
  const boxes = [];
  let minX = null;
  let minY = null;
  let maxX = null;
  let maxY = null;
  let lineCount = 0;

  if (scene.render_items.length > 0) {
    // viewBox 由 AABB 并集计算（x/y 轴，z 仅参与 min/max 一致性说明）
    for (const item of scene.render_items) {
      const a = item.aabb;
      const loX = BigInt(a[0]);
      const loY = BigInt(a[1]);
      const hiX = loX + BigInt(a[3]);
      const hiY = loY + BigInt(a[4]);
      if (minX === null || loX < minX) minX = loX;
      if (minY === null || loY < minY) minY = loY;
      if (maxX === null || hiX > maxX) maxX = hiX;
      if (maxY === null || hiY > maxY) maxY = hiY;
    }
  }

  for (const item of scene.render_items) {
    const verts = boxVertices(item.aabb);
    const lines = EDGES.map(([i, j]) => {
      const [u1, v1] = verts[i];
      const [u2, v2] = verts[j];
      return [u1, v1, u2, v2];
    });
    lineCount += lines.length;
    boxes.push({
      node_id: item.node_id,
      lines,
      visible: visibleSet.has(item.node_id),
    });
  }

  let viewBox = '0 0 1000 1000'; // 空场景确定性默认
  if (minX !== null) {
    const spanX = maxX - minX;
    const spanY = maxY - minY;
    const padX = padOf(spanX);
    const padY = padOf(spanY);
    const vx = minX - padX;
    const vy = minY - padY;
    const vw = spanX + padX * 2n;
    const vh = spanY + padY * 2n;
    viewBox = `${vx.toString()} ${vy.toString()} ${vw.toString()} ${vh.toString()}`;
  }

  return { viewBox, boxes, lineCount, empty: boxes.length === 0 };
}
