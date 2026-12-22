/**
 * 时间轴纯函数采样（P3 §2.3 / docs/64 §6.5 / docs/66 §5.5）。
 * 严格对齐后端 engine/vibeloom-video/src/{time,frustum}.rs 口径：
 *   - 整数 ms、t ≥ 0、排序键 (t, NodeId UTF-8 字节序)、左右端夹取
 *   - BigInt div_euclid（商向 −∞ 取整）、逐坐标独立取整、i64 收窄溢出 → EVAL_ERROR
 *   - 可见集合：乘性锥判据（无除法/浮点），Box 代表点 = (x+(sx>>1), ...)
 * 全程纯函数：只读取冻结的 SceneDescription，不改场景、不写状态、不提交命令。
 */

import { CODES, I64_MAX, I64_MIN } from './constants.js';
import { utf8Compare } from './schema.js';

/** 向 −∞ 整除（BigInt 版 i128::div_euclid，den > 0） */
export function divEuclid(num, den) {
  if (den <= 0n) throw new Error('divEuclid: denominator must be positive');
  let q = num / den;
  const r = num % den;
  if (r !== 0n && (r < 0n) !== (den < 0n)) q -= 1n;
  return q;
}

/** 校验时间参数 t（非负整数毫秒，EX-F4-08） */
export function validateT(t) {
  if (typeof t !== 'number' && typeof t !== 'bigint') {
    return { ok: false, code: CODES.ERR_PARAM_TYPE };
  }
  if (typeof t === 'number' && !Number.isSafeInteger(t)) {
    return { ok: false, code: CODES.ERR_PARAM_TYPE };
  }
  const b = BigInt(t);
  if (b < 0n || b > I64_MAX) return { ok: false, code: CODES.ERR_PARAM_TYPE };
  return { ok: true, t: b };
}

/** 单坐标线性插值（对齐 time.rs::interp_coord） */
export function interpCoord(vLo, vHi, tLo, tHi, t) {
  const den = tHi - tLo;
  if (den <= 0n) return { ok: false, code: CODES.EVAL_ERROR };
  const dv = vHi - vLo;
  const dt = t - tLo;
  const num = dv * dt;
  const q = divEuclid(num, den);
  const out = vLo + q;
  if (out < I64_MIN || out > I64_MAX) return { ok: false, code: CODES.EVAL_ERROR };
  return { ok: true, value: out };
}

/** 主轴与符号（对齐 frustum.rs::axis_and_sign，平局 x→y→z） */
export function axisAndSign(eye, target) {
  const delta = [target[0] - eye[0], target[1] - eye[1], target[2] - eye[2]];
  const abs = delta.map((d) => (d < 0n ? -d : d));
  let best = 0;
  for (let a = 1; a < 3; a++) {
    if (abs[a] > abs[best]) best = a;
  }
  if (abs[best] === 0n) return null;
  return { axis: best, sign: delta[best] > 0n ? 1n : -1n };
}

/** Box 代表点（对齐 frustum.rs::box_center，sx>>1 等为整数右移） */
export function boxCenter(aabb) {
  return [
    BigInt(aabb[0]) + (BigInt(aabb[3]) >> 1n),
    BigInt(aabb[1]) + (BigInt(aabb[4]) >> 1n),
    BigInt(aabb[2]) + (BigInt(aabb[5]) >> 1n),
  ];
}

/** 视野锥判定（对齐 frustum.rs::in_view_point，乘性判据，无除法/浮点） */
export function inViewPoint(eye, target, far, halfSpan, q) {
  const as = axisAndSign(eye, target);
  if (as === null) return { ok: false, code: CODES.EVAL_ERROR };
  const { axis, sign } = as;
  const farW = BigInt(far);
  const hsW = BigInt(halfSpan);
  const d = (q[axis] - eye[axis]) * sign;
  if (d < 0n || d > farW) return { ok: true, visible: false };
  const rhs = hsW * d;
  for (let b = 0; b < 3; b++) {
    if (b === axis) continue;
    const off = q[b] - eye[b];
    const absOff = off < 0n ? -off : off;
    if (absOff * farW > rhs) return { ok: true, visible: false };
  }
  return { ok: true, visible: true };
}

/**
 * 采样相机姿态 pose(C, t)（对齐 time.rs::pose_at）。
 * keyframes 为空时若有 camera 则取 base pose；否则返回 null（空真）。
 * @returns {{ok:true, eye:bigint[]|null, target:bigint[]|null, axis:number|null}|{ok:false, code:string}}
 */
export function samplePose(scene, tBig) {
  const kfs = scene.keyframes;
  const m = kfs.length;
  let eye;
  let target;

  if (m === 0) {
    if (scene.camera === null) {
      return { ok: true, eye: null, target: null, axis: null };
    }
    eye = scene.camera.eye.map(BigInt);
    target = scene.camera.target.map(BigInt);
  } else {
    if (tBig <= BigInt(kfs[0].t)) {
      eye = kfs[0].eye.map(BigInt);
      target = kfs[0].target.map(BigInt);
    } else if (tBig >= BigInt(kfs[m - 1].t)) {
      eye = kfs[m - 1].eye.map(BigInt);
      target = kfs[m - 1].target.map(BigInt);
    } else {
      let lo = 0;
      for (let i = 0; i < m; i++) {
        if (BigInt(kfs[i].t) <= tBig) lo = i;
        else break;
      }
      const a = kfs[lo];
      const b = kfs[lo + 1];
      const tLo = BigInt(a.t);
      const tHi = BigInt(b.t);
      eye = [];
      target = [];
      for (let c = 0; c < 3; c++) {
        const e = interpCoord(BigInt(a.eye[c]), BigInt(b.eye[c]), tLo, tHi, tBig);
        if (!e.ok) return { ok: false, code: e.code };
        const tg = interpCoord(BigInt(a.target[c]), BigInt(b.target[c]), tLo, tHi, tBig);
        if (!tg.ok) return { ok: false, code: tg.code };
        eye.push(e.value);
        target.push(tg.value);
      }
    }
  }

  // 姿态退化 P == T → EVAL_ERROR（EX-F4-10）
  const as = axisAndSign(eye, target);
  if (as === null) return { ok: false, code: CODES.EVAL_ERROR };
  return { ok: true, eye, target, axis: as.axis };
}

/**
 * 采样给定时刻的可见渲染项集合（与后端 frustum 同口径）。
 * 无有效 camera 时返回空集（空真，非异常）。
 */
export function visibleAt(scene, pose) {
  if (!pose || pose.eye === null || scene.camera === null) {
    return { ok: true, visible: [] };
  }
  const { eye, target } = pose;
  const { far, half_span: halfSpan } = scene.camera;
  const visible = [];
  for (const item of scene.render_items) {
    const q = boxCenter(item.aabb);
    const res = inViewPoint(eye, target, far, halfSpan, q);
    if (!res.ok) return res;
    if (res.visible) visible.push(item.node_id);
  }
  visible.sort(utf8Compare);
  return { ok: true, visible };
}

/** 组合采样：姿态 + 可见集合（纯函数，仅更新画面） */
export function sampleFrame(scene, tBig) {
  const pose = samplePose(scene, tBig);
  if (!pose.ok) return pose;
  const vis = visibleAt(scene, pose);
  if (!vis.ok) return vis;
  return {
    ok: true,
    eye: pose.eye,
    target: pose.target,
    axis: pose.axis,
    visible: vis.visible,
    visibleSet: new Set(vis.visible),
  };
}

/** BigInt 数组转字符串（用于等宽展示，避免大整数精度丢失） */
export function formatVec(vec) {
  if (!vec) return '—';
  return '[' + vec.map((v) => v.toString()).join(', ') + ']';
}
