/**
 * 场景描述严格校验（docs/66 §4.2 加载前门禁 14 项）。
 * 拒绝浮点/科学计数法/NaN/Infinity、原型污染、未知键、错误排序、护栏超限、scene_hash 不自洽。
 * 仅白名单字段拷贝到新对象，绝不展开未知键；最终由 scene.js 深度冻结。
 */

import {
  CANON_STR_RE,
  CODES,
  FORMAT_VERSION,
  GUARDS,
  HASH_RE,
  I64_MAX,
  I64_MIN,
  MAX_CANON_STR_LEN,
  SUPPORTED_SCENE_SCHEMA_VERSIONS,
  SUPPORTED_WORLD_SCHEMA_VERSIONS,
  TOP_LEVEL_KEYS,
  UNITS,
} from './constants.js';
import { computeSceneHash } from './hash.js';
import { freezeScene } from './scene.js';

const FORBIDDEN_KEYS = new Set(['__proto__', 'constructor', 'prototype']);
const REQUIRED_TOP_KEYS = TOP_LEVEL_KEYS.filter((k) => k !== 'render_settings');

function fail(code, field) {
  return { ok: false, code, field: String(field || '') };
}

/** 递归反原型污染扫描（检出即拒，docs/66 §4.2 #11） */
function findForbiddenKey(value, path = '$') {
  if (value === null || typeof value !== 'object') return null;
  if (Array.isArray(value)) {
    for (let i = 0; i < value.length; i++) {
      const hit = findForbiddenKey(value[i], `${path}[${i}]`);
      if (hit) return hit;
    }
    return null;
  }
  const keys = Object.keys(value);
  for (const k of keys) {
    if (FORBIDDEN_KEYS.has(k)) return `${path}.${k}`;
    const hit = findForbiddenKey(value[k], `${path}.${k}`);
    if (hit) return hit;
  }
  return null;
}

/**
 * 检测 JSON 文本中的浮点/科学计数法数字 token。
 * 先剥离所有字符串字面量（避免 hash hex 中的 e 字符误报），再扫描剩余数字。
 */
function findFloatToken(text) {
  const stripped = text.replace(/"(?:\\.|[^"\\])*"/g, '""');
  const matches = stripped.match(/-?\d+(?:\.\d+)?(?:[eE][+-]?\d+)?/g) || [];
  for (const token of matches) {
    if (/[.eE]/.test(token)) return token;
  }
  return null;
}

/** UTF-8 字节序比较（NodeId 字节序，docs/65 §5.1） */
export function utf8Compare(a, b) {
  const ea = new TextEncoder().encode(a);
  const eb = new TextEncoder().encode(b);
  const n = Math.min(ea.length, eb.length);
  for (let i = 0; i < n; i++) {
    if (ea[i] !== eb[i]) return ea[i] - eb[i];
  }
  return ea.length - eb.length;
}

function isPlainObject(v) {
  return v !== null && typeof v === 'object' && !Array.isArray(v);
}

/** 键集合闭合检查 */
function checkKeys(obj, expected, field) {
  if (!isPlainObject(obj)) return fail(CODES.ERR_SCHEMA_INVALID, field);
  const actual = Object.keys(obj);
  if (actual.length !== expected.length) return fail(CODES.ERR_SCHEMA_INVALID, field);
  for (const k of expected) {
    if (!Object.prototype.hasOwnProperty.call(obj, k)) {
      return fail(CODES.ERR_SCHEMA_INVALID, `${field}.${k}`);
    }
  }
  return null;
}

/** 整数校验（拒绝浮点/NaN/Infinity/超 i64 范围） */
function checkInteger(v, field, { min = I64_MIN, max = I64_MAX, unsigned = false } = {}) {
  if (typeof v !== 'number' || !Number.isSafeInteger(v)) {
    return fail(CODES.ERR_SCHEMA_INVALID, field);
  }
  const b = BigInt(v);
  if (b < min || b > max) return fail(CODES.ERR_SCHEMA_INVALID, field);
  if (unsigned && b < 0n) return fail(CODES.ERR_SCHEMA_INVALID, field);
  return null;
}

/** 整数数组校验 */
function checkIntArray(v, len, field, opts) {
  if (!Array.isArray(v) || v.length !== len) return fail(CODES.ERR_SCHEMA_INVALID, field);
  for (let i = 0; i < len; i++) {
    const err = checkInteger(v[i], `${field}[${i}]`, opts);
    if (err) return err;
  }
  return null;
}

/** 哈希形态校验 */
function checkHash(v, field) {
  if (typeof v !== 'string' || !HASH_RE.test(v)) return fail(CODES.ERR_SCHEMA_INVALID, field);
  return null;
}

/** node_id 白名单校验 */
function checkNodeId(v, field) {
  if (typeof v !== 'string' || v.length === 0 || v.length > MAX_CANON_STR_LEN || !CANON_STR_RE.test(v)) {
    return fail(CODES.ERR_SCHEMA_INVALID, field);
  }
  return null;
}

/**
 * 校验原始场景描述文本并产出冻结只读对象。
 * @param {string} rawText
 * @returns {{ok:true, scene:object}|{ok:false, code:string, field:string}}
 */
export function validateSceneText(rawText) {
  if (typeof rawText !== 'string') return fail(CODES.ERR_SCHEMA_INVALID, 'body');

  // #14 字节上限（JSON <= 1 MiB）
  const rawBytes = new TextEncoder().encode(rawText);
  if (rawBytes.length > GUARDS.maxJsonBytes) return fail(CODES.BUDGET_EXCEEDED, 'json_bytes');

  // #1 JSON 可解析
  let parsed;
  try {
    parsed = JSON.parse(rawText);
  } catch (_) {
    return fail(CODES.ERR_SCHEMA_INVALID, 'json');
  }
  if (!isPlainObject(parsed)) return fail(CODES.ERR_SCHEMA_INVALID, 'root');

  // #11 反原型污染
  const badKey = findForbiddenKey(parsed);
  if (badKey) return fail(CODES.ERR_SCHEMA_INVALID, badKey);

  // #8 浮点 / 科学计数法 / NaN / Infinity 禁止（文本层 + 值层双检）
  const floatToken = findFloatToken(rawText);
  if (floatToken) return fail(CODES.ERR_SCHEMA_INVALID, `float:${floatToken}`);

  // #2 顶层键集合闭合（render_settings 可选）
  const topKeys = Object.keys(parsed);
  for (const k of topKeys) {
    if (!TOP_LEVEL_KEYS.includes(k)) return fail(CODES.ERR_SCHEMA_INVALID, k);
  }
  for (const k of REQUIRED_TOP_KEYS) {
    if (!Object.prototype.hasOwnProperty.call(parsed, k)) return fail(CODES.ERR_SCHEMA_INVALID, k);
  }

  // #3 format_version
  if (parsed.format_version !== FORMAT_VERSION) {
    return fail(CODES.ERR_SCHEMA_INVALID, 'format_version');
  }

  // #4 schema_version（场景描述）
  if (!SUPPORTED_SCENE_SCHEMA_VERSIONS.includes(parsed.schema_version)) {
    return fail(CODES.ERR_SCHEMA_VERSION_UNSUPPORTED, 'schema_version');
  }
  let err = checkInteger(parsed.schema_version, 'schema_version', { unsigned: true });
  if (err) return err;

  // #5 world_schema_version
  if (!SUPPORTED_WORLD_SCHEMA_VERSIONS.includes(parsed.world_schema_version)) {
    return fail(CODES.ERR_SCHEMA_VERSION_UNSUPPORTED, 'world_schema_version');
  }
  err = checkInteger(parsed.world_schema_version, 'world_schema_version', { unsigned: true });
  if (err) return err;

  // #6 哈希形态
  for (const h of ['source_hash', 'scene_hash']) {
    err = checkHash(parsed[h], h);
    if (err) return err;
  }

  // units（3 子字段，确定性常量）
  err = checkKeys(parsed.units, ['length', 'time', 'fixed_scale'], 'units');
  if (err) return err;
  if (parsed.units.length !== UNITS.length || parsed.units.time !== UNITS.time) {
    return fail(CODES.ERR_SCHEMA_INVALID, 'units');
  }
  err = checkInteger(parsed.units.fixed_scale, 'units.fixed_scale', { unsigned: true });
  if (err) return err;
  if (parsed.units.fixed_scale !== UNITS.fixed_scale) {
    return fail(CODES.ERR_SCHEMA_INVALID, 'units.fixed_scale');
  }

  // #10 护栏：render_items 数量
  if (!Array.isArray(parsed.render_items)) return fail(CODES.ERR_SCHEMA_INVALID, 'render_items');
  if (parsed.render_items.length > GUARDS.maxRenderItems) {
    return fail(CODES.BUDGET_EXCEEDED, 'render_items');
  }
  const renderItems = [];
  let prevId = null;
  for (let i = 0; i < parsed.render_items.length; i++) {
    const item = parsed.render_items[i];
    const field = `render_items[${i}]`;
    err = checkKeys(item, ['node_id', 'kind', 'aabb'], field);
    if (err) return err;
    err = checkNodeId(item.node_id, `${field}.node_id`);
    if (err) return err;
    if (item.kind !== 'box') return fail(CODES.ERR_SCHEMA_INVALID, `${field}.kind`);
    err = checkIntArray(item.aabb, 6, `${field}.aabb`);
    if (err) return err;
    // #9 容器排序键：NodeId UTF-8 字节序升序
    if (prevId !== null && utf8Compare(prevId, item.node_id) > 0) {
      return fail(CODES.ERR_SCHEMA_INVALID, `${field}.node_id (order)`);
    }
    prevId = item.node_id;
    renderItems.push({
      node_id: item.node_id,
      kind: item.kind,
      aabb: [item.aabb[0], item.aabb[1], item.aabb[2], item.aabb[3], item.aabb[4], item.aabb[5]],
    });
  }

  // camera（对象 | null）
  let camera = null;
  if (parsed.camera !== null) {
    err = checkKeys(parsed.camera, ['node_id', 'eye', 'target', 'far', 'half_span', 'axis'], 'camera');
    if (err) return err;
    err = checkNodeId(parsed.camera.node_id, 'camera.node_id');
    if (err) return err;
    err = checkIntArray(parsed.camera.eye, 3, 'camera.eye');
    if (err) return err;
    err = checkIntArray(parsed.camera.target, 3, 'camera.target');
    if (err) return err;
    err = checkInteger(parsed.camera.far, 'camera.far', { min: 1n });
    if (err) return err;
    err = checkInteger(parsed.camera.half_span, 'camera.half_span', { min: 1n });
    if (err) return err;
    err = checkInteger(parsed.camera.axis, 'camera.axis', { min: 0n, max: 2n, unsigned: true });
    if (err) return err;
    camera = {
      node_id: parsed.camera.node_id,
      eye: [...parsed.camera.eye],
      target: [...parsed.camera.target],
      far: parsed.camera.far,
      half_span: parsed.camera.half_span,
      axis: parsed.camera.axis,
    };
  }

  // #10 护栏：keyframes 数量
  if (!Array.isArray(parsed.keyframes)) return fail(CODES.ERR_SCHEMA_INVALID, 'keyframes');
  if (parsed.keyframes.length > GUARDS.maxKeyframes) {
    return fail(CODES.BUDGET_EXCEEDED, 'keyframes');
  }
  const keyframes = [];
  let prevK = null;
  for (let i = 0; i < parsed.keyframes.length; i++) {
    const kf = parsed.keyframes[i];
    const field = `keyframes[${i}]`;
    err = checkKeys(kf, ['node_id', 't', 'eye', 'target'], field);
    if (err) return err;
    err = checkNodeId(kf.node_id, `${field}.node_id`);
    if (err) return err;
    err = checkInteger(kf.t, `${field}.t`, { min: 0n });
    if (err) return err;
    err = checkIntArray(kf.eye, 3, `${field}.eye`);
    if (err) return err;
    err = checkIntArray(kf.target, 3, `${field}.target`);
    if (err) return err;
    // #9 排序键：(t, NodeId UTF-8 字节序)
    if (prevK !== null) {
      const cmpT = prevK.t - kf.t;
      if (cmpT > 0 || (cmpT === 0 && utf8Compare(prevK.node_id, kf.node_id) > 0)) {
        return fail(CODES.ERR_SCHEMA_INVALID, `${field} (order)`);
      }
    }
    prevK = kf;
    keyframes.push({
      node_id: kf.node_id,
      t: kf.t,
      eye: [...kf.eye],
      target: [...kf.target],
    });
  }

  // frame_summary（对象 | null）
  let frameSummary = null;
  if (parsed.frame_summary !== null) {
    const fs = parsed.frame_summary;
    err = checkKeys(fs, [
      'compositor', 'width', 'height', 'frames', 't0', 'dt', 't', 'visible', 'frame_hash', 'seq_hash',
    ], 'frame_summary');
    if (err) return err;
    err = checkNodeId(fs.compositor, 'frame_summary.compositor');
    if (err) return err;
    err = checkInteger(fs.width, 'frame_summary.width', { min: 1n, max: BigInt(GUARDS.maxWidth) });
    if (err) return err;
    err = checkInteger(fs.height, 'frame_summary.height', { min: 1n, max: BigInt(GUARDS.maxHeight) });
    if (err) return err;
    err = checkInteger(fs.frames, 'frame_summary.frames', { min: 1n, max: BigInt(GUARDS.maxFrames), unsigned: true });
    if (err) return err;
    err = checkInteger(fs.t0, 'frame_summary.t0', { min: 0n, max: BigInt(GUARDS.maxT0) });
    if (err) return err;
    err = checkInteger(fs.dt, 'frame_summary.dt', { min: 1n, max: BigInt(GUARDS.maxDt) });
    if (err) return err;
    err = checkInteger(fs.t, 'frame_summary.t', { min: 0n });
    if (err) return err;
    err = checkHash(fs.frame_hash, 'frame_summary.frame_hash');
    if (err) return err;
    err = checkHash(fs.seq_hash, 'frame_summary.seq_hash');
    if (err) return err;
    if (!Array.isArray(fs.visible)) return fail(CODES.ERR_SCHEMA_INVALID, 'frame_summary.visible');
    const visible = [];
    let prevV = null;
    for (let i = 0; i < fs.visible.length; i++) {
      err = checkNodeId(fs.visible[i], `frame_summary.visible[${i}]`);
      if (err) return err;
      if (prevV !== null && utf8Compare(prevV, fs.visible[i]) > 0) {
        return fail(CODES.ERR_SCHEMA_INVALID, `frame_summary.visible[${i}] (order)`);
      }
      prevV = fs.visible[i];
      visible.push(fs.visible[i]);
    }
    frameSummary = {
      compositor: fs.compositor,
      width: fs.width,
      height: fs.height,
      frames: fs.frames,
      t0: fs.t0,
      dt: fs.dt,
      t: fs.t,
      visible,
      frame_hash: fs.frame_hash,
      seq_hash: fs.seq_hash,
    };
  }

  // render_settings（可选，2 子字段；外壳私有，不进 scene_hash）
  let renderSettings = undefined;
  if (Object.prototype.hasOwnProperty.call(parsed, 'render_settings')) {
    const rs = parsed.render_settings;
    err = checkKeys(rs, ['backend_hint', 'background'], 'render_settings');
    if (err) return err;
    if (rs.backend_hint !== 'auto') return fail(CODES.ERR_SCHEMA_INVALID, 'render_settings.backend_hint');
    err = checkIntArray(rs.background, 3, 'render_settings.background');
    if (err) return err;
    renderSettings = {
      backend_hint: rs.backend_hint,
      background: [...rs.background],
    };
  }

  // 白名单拷贝（绝不 Object.assign 展开未知键）
  const scene = {
    format_version: parsed.format_version,
    schema_version: parsed.schema_version,
    world_schema_version: parsed.world_schema_version,
    source_hash: parsed.source_hash,
    scene_hash: parsed.scene_hash,
    units: {
      length: parsed.units.length,
      time: parsed.units.time,
      fixed_scale: parsed.units.fixed_scale,
    },
    render_items: renderItems,
    camera,
    keyframes,
    frame_summary: frameSummary,
  };
  if (renderSettings !== undefined) scene.render_settings = renderSettings;

  // #7 scene_hash 自洽（含 source_hash 绑定，篡改即 HASH_MISMATCH）
  const recomputed = computeSceneHash(scene);
  if (recomputed !== scene.scene_hash) {
    return fail(CODES.HASH_MISMATCH, 'scene_hash');
  }

  return { ok: true, scene: freezeScene(scene) };
}
