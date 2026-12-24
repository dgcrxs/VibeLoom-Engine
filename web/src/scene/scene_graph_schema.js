/**
 * F6 场景图描述严格校验与 scene_graph_hash 本地重算（docs/82 §10.1、docs/83 §7.2/§11.1、docs/84 §4.5/§8）。
 * 判据：14 顶层键闭合（render_hints 可选）+ 禁浮点 token + canonical 逐字节规范化 + 护栏 + 独立域哈希重算。
 * Web 不接触 World，按 A-84-06 / D-84-04 **仅重算 scene_graph_hash，不验 source_hash == world.hash()**（source_hash 仅展示）。
 * 零外部依赖；复用 hash.js::sha256；仅白名单字段拷贝到新对象并深度冻结，绝不展开未知键。
 */

import {
  CANON_STR_RE,
  CODES,
  DERIVE_TAGS,
  F4_DISCRIMINATOR_KEYS,
  F6_DISCRIMINATOR_KEYS,
  HASH_RE,
  I64_MAX,
  I64_MIN,
  MESH_KINDS,
  MAX_CANON_STR_LEN,
  SCENE_GRAPH_COPY,
  SCENE_GRAPH_DOMAIN_SEP,
  SCENE_GRAPH_FORMAT_VERSION,
  SCENE_GRAPH_GUARDS,
  SCENE_GRAPH_NODE_KINDS,
  SCENE_GRAPH_PREIMAGE_KEYS,
  SCENE_GRAPH_REQUIRED_TOP_KEYS,
  SCENE_GRAPH_TOP_LEVEL_KEYS,
  SHAPE2D_KINDS,
  SOURCE_KINDS,
  SUPPORTED_SCENE_GRAPH_SCHEMA_VERSIONS,
  SUPPORTED_WORLD_SCHEMA_VERSIONS,
  UNITS,
} from './constants.js';
import { sha256 } from './hash.js';
import { freezeScene } from './scene.js';
import { utf8Compare } from './schema.js';

const EMPTY_OR_HASH_RE = /^(?:|0x[0-9a-f]{64})$/;
const BIND_RE = /^(?:|[A-Za-z0-9_.:-]{1,256})$/;
const PARAM_KEY_RE = /^[A-Za-z0-9_.:-]{1,256}$/;
const FORBIDDEN_KEYS = new Set(['__proto__', 'constructor', 'prototype']);
const G = SCENE_GRAPH_GUARDS;
const I64_MAX_BIG = BigInt(I64_MAX);
const I64_MIN_BIG = BigInt(I64_MIN);

function fail(code, field) {
  return { ok: false, code, field: String(field || '') };
}

function hasOwn(obj, key) {
  return Object.prototype.hasOwnProperty.call(obj, key);
}

function isPlainObject(v) {
  return v !== null && typeof v === 'object' && !Array.isArray(v);
}

/** 递归反原型污染扫描（检出即拒，docs/84 §4.5 L1-1） */
function findForbiddenKey(value, path = '$') {
  if (value === null || typeof value !== 'object') return null;
  if (Array.isArray(value)) {
    for (let i = 0; i < value.length; i++) {
      const hit = findForbiddenKey(value[i], `${path}[${i}]`);
      if (hit) return hit;
    }
    return null;
  }
  for (const k of Object.keys(value)) {
    if (FORBIDDEN_KEYS.has(k)) return `${path}.${k}`;
    const hit = findForbiddenKey(value[k], `${path}.${k}`);
    if (hit) return hit;
  }
  return null;
}

/** 检测 JSON 文本中的浮点/科学计数法数字 token（先剥离字符串字面量） */
function findFloatToken(text) {
  const stripped = text.replace(/"(?:\\.|[^"\\])*"/g, '""');
  const matches = stripped.match(/-?\d+(?:\.\d+)?(?:[eE][+-]?\d+)?/g) || [];
  for (const token of matches) {
    if (/[.eE]/.test(token)) return token;
  }
  return null;
}

/** JS 安全整数边界（BigInt） */
const SAFE_INT_MIN = -9007199254740991n;
const SAFE_INT_MAX = 9007199254740991n;
const MAX_JSON_DEPTH = 64;

/**
 * 精确 JSON 解析（DEF-F6-01）：整数 token 先转 BigInt，仅当落在安全整数范围内才降级为 Number，
 * 否则保留 BigInt，杜绝 i64（如 AssetRef h0..h3）经 JSON.parse 精度丢失。
 * 浮点/科学计数法 token 直接拒绝（保持「禁浮点 token」严格判据）；对象用 null 原型，
 * 令 "__proto__" 成为普通自有键以交由反原型污染扫描检出。严格 RFC 8259 语法 + 深度护栏。
 * @param {string} text
 * @returns {object|array|string|number|bigint|boolean|null}
 */
export function parseJsonExact(text) {
  const src = String(text);
  const len = src.length;
  let pos = 0;

  function syntaxError(msg) {
    throw new SyntaxError(`json:${msg}@${pos}`);
  }

  function skipWs() {
    while (pos < len) {
      const ch = src[pos];
      if (ch === ' ' || ch === '\t' || ch === '\n' || ch === '\r') pos++;
      else break;
    }
  }

  function parseValue(depth) {
    if (depth > MAX_JSON_DEPTH) syntaxError('depth');
    skipWs();
    if (pos >= len) syntaxError('eof');
    const ch = src[pos];
    if (ch === '{') return parseObject(depth + 1);
    if (ch === '[') return parseArray(depth + 1);
    if (ch === '"') return parseString();
    if (ch === '-' || (ch >= '0' && ch <= '9')) return parseNumber();
    if (src.startsWith('true', pos)) { pos += 4; return true; }
    if (src.startsWith('false', pos)) { pos += 5; return false; }
    if (src.startsWith('null', pos)) { pos += 4; return null; }
    return syntaxError('token');
  }

  function parseObject(depth) {
    pos++; // '{'
    const obj = Object.create(null);
    skipWs();
    if (src[pos] === '}') { pos++; return obj; }
    while (true) {
      skipWs();
      if (src[pos] !== '"') syntaxError('key');
      const key = parseString();
      skipWs();
      if (src[pos] !== ':') syntaxError('colon');
      pos++;
      obj[key] = parseValue(depth);
      skipWs();
      if (src[pos] === ',') { pos++; continue; }
      if (src[pos] === '}') { pos++; return obj; }
      return syntaxError('brace');
    }
  }

  function parseArray(depth) {
    pos++; // '['
    const arr = [];
    skipWs();
    if (src[pos] === ']') { pos++; return arr; }
    while (true) {
      arr.push(parseValue(depth));
      skipWs();
      if (src[pos] === ',') { pos++; continue; }
      if (src[pos] === ']') { pos++; return arr; }
      return syntaxError('bracket');
    }
  }

  function parseString() {
    pos++; // '"'
    let out = '';
    let start = pos;
    while (pos < len) {
      const ch = src[pos];
      if (ch === '"') {
        out += src.slice(start, pos);
        pos++;
        return out;
      }
      if (ch === '\\') {
        out += src.slice(start, pos);
        pos++;
        const esc = src[pos++];
        if (esc === '"') out += '"';
        else if (esc === '\\') out += '\\';
        else if (esc === '/') out += '/';
        else if (esc === 'b') out += '\b';
        else if (esc === 'f') out += '\f';
        else if (esc === 'n') out += '\n';
        else if (esc === 'r') out += '\r';
        else if (esc === 't') out += '\t';
        else if (esc === 'u') {
          const hex = src.slice(pos, pos + 4);
          if (!/^[0-9a-fA-F]{4}$/.test(hex)) syntaxError('unicode');
          out += String.fromCharCode(parseInt(hex, 16));
          pos += 4;
        } else return syntaxError('escape');
        start = pos;
      } else if (src.charCodeAt(pos) < 0x20) {
        return syntaxError('control');
      } else {
        pos++;
      }
    }
    return syntaxError('unterminated');
  }

  function parseNumber() {
    const start = pos;
    if (src[pos] === '-') pos++;
    if (pos >= len) syntaxError('number');
    if (src[pos] === '0') pos++;
    else if (src[pos] >= '1' && src[pos] <= '9') {
      while (pos < len && src[pos] >= '0' && src[pos] <= '9') pos++;
    } else return syntaxError('number');
    // 禁浮点 / 科学计数法 token：严格整数判据
    if (src[pos] === '.' || src[pos] === 'e' || src[pos] === 'E') return syntaxError('float');
    const b = BigInt(src.slice(start, pos));
    return b >= SAFE_INT_MIN && b <= SAFE_INT_MAX ? Number(b) : b;
  }

  const value = parseValue(0);
  skipWs();
  if (pos !== len) syntaxError('trailing');
  return value;
}

/**
 * canonical JSON 序列化（docs/83 §6.1 / docs/82 §7.1）：
 * 紧凑无空格、按传入对象的键声明序输出；字符串用 JSON.stringify（本项目字符串全 ASCII，不转义非 ASCII）；
 * 数字必须是安全整数（禁浮点/科学计数/NaN/Infinity）；禁 null。
 */
export function canonicalJson(value) {
  if (value === null || value === undefined) {
    throw new Error('canonical: null/undefined forbidden');
  }
  if (typeof value === 'number' || typeof value === 'bigint') {
    const b = BigInt(value);
    if (b < I64_MIN_BIG || b > I64_MAX_BIG) throw new Error('canonical: integer out of range');
    if (typeof value === 'number' && !Number.isSafeInteger(value)) {
      throw new Error('canonical: non-integer');
    }
    return b.toString();
  }
  if (typeof value === 'string') return JSON.stringify(value);
  if (Array.isArray(value)) {
    return '[' + value.map((item) => canonicalJson(item)).join(',') + ']';
  }
  if (typeof value === 'object') {
    return '{' + Object.keys(value)
      .map((k) => `${JSON.stringify(k)}:${canonicalJson(value[k])}`)
      .join(',') + '}';
  }
  throw new Error('canonical: unsupported type');
}

/** 顶层判别键分派（docs/84 §8.1 A-84-14）：f6 | f4 | null（两者皆无或皆有 → null） */
export function detectDescriptionType(parsed) {
  if (!isPlainObject(parsed)) return null;
  const f6All = F6_DISCRIMINATOR_KEYS.every((k) => hasOwn(parsed, k));
  const f4All = F4_DISCRIMINATOR_KEYS.every((k) => hasOwn(parsed, k));
  const f6Any = F6_DISCRIMINATOR_KEYS.some((k) => hasOwn(parsed, k));
  const f4Any = F4_DISCRIMINATOR_KEYS.some((k) => hasOwn(parsed, k));
  if (f6All && !f4Any) return 'f6';
  if (f4All && !f6Any) return 'f4';
  return null;
}

/** 键集合闭合检查（可选键集合以 allowOptional 声明） */
function checkKeys(obj, expected, field, optional = []) {
  if (!isPlainObject(obj)) return fail(CODES.ERR_SCHEMA_INVALID, field);
  const allowed = expected.length + optional.length;
  const actual = Object.keys(obj);
  if (actual.length > allowed) return fail(CODES.ERR_SCHEMA_INVALID, field);
  for (const k of expected) {
    if (!hasOwn(obj, k)) return fail(CODES.ERR_SCHEMA_INVALID, `${field}.${k}`);
  }
  for (const k of actual) {
    if (!expected.includes(k) && !optional.includes(k)) {
      return fail(CODES.ERR_SCHEMA_INVALID, `${field}.${k}`);
    }
  }
  return null;
}

/** 整数校验（DEF-F6-01：完整 i64 以 BigInt 精确判定，禁经 Number() 降级；拒绝浮点/NaN/Infinity/越界） */
function checkInt(v, field, { min = I64_MIN_BIG, max = I64_MAX_BIG } = {}) {
  let b;
  if (typeof v === 'bigint') {
    b = v;
  } else if (typeof v === 'number' && Number.isSafeInteger(v)) {
    b = BigInt(v);
  } else {
    return fail(CODES.ERR_SCHEMA_INVALID, field);
  }
  if (b < min || b > max) return fail(CODES.ERR_SCHEMA_INVALID, field);
  return null;
}

const INT_SIGNED = { min: -BigInt(G.coordLimit), max: BigInt(G.coordLimit) };
const INT_POS = { min: 1n, max: BigInt(G.coordLimit) };
const INT_COORD = { min: -BigInt(G.coordLimit), max: 2n * BigInt(G.coordLimit) };
const INT_BOOL = { min: 0n, max: 1n };
const INT_RGBA = { min: 0n, max: 255n };
const INT_PBR = { min: 0n, max: 1000n };
const INT_MILLI = { min: -BigInt(G.maxMilliDegree), max: BigInt(G.maxMilliDegree) };
const INT_SCALE = { min: 1n, max: BigInt(G.maxMilliScale) };
const INT_UV_OFFSET = { min: -BigInt(G.maxMilliScale), max: BigInt(G.maxMilliScale) };
const INT_BYTES = { min: 0n, max: BigInt(G.maxJsonBytes) };
const INT_FACE_INDEX = { min: 0n, max: BigInt(G.maxDerivedVerticesPerMesh - 1) };

function checkHash(v, field) {
  if (typeof v !== 'string' || !HASH_RE.test(v)) return fail(CODES.ERR_SCHEMA_INVALID, field);
  return null;
}

function checkEmptyOrHash(v, field) {
  if (typeof v !== 'string' || !EMPTY_OR_HASH_RE.test(v)) return fail(CODES.ERR_SCHEMA_INVALID, field);
  return null;
}

function checkCanonId(v, field, { allowEmpty = false } = {}) {
  if (typeof v !== 'string') return fail(CODES.ERR_SCHEMA_INVALID, field);
  if (allowEmpty && v === '') return null;
  if (v.length === 0 || v.length > MAX_CANON_STR_LEN || !CANON_STR_RE.test(v)) {
    return fail(CODES.ERR_SCHEMA_INVALID, field);
  }
  return null;
}

/** 数组长度护栏 + node_id 升序唯一（derived_meshes 按 (node_id, derive_tag)） */
function checkArrayGuard(arr, max, field) {
  if (!Array.isArray(arr)) return fail(CODES.ERR_SCHEMA_INVALID, field);
  if (arr.length > max) return fail(CODES.BUDGET_EXCEEDED, field);
  return null;
}

function checkSortedUnique(arr, field, tagKey = null) {
  let prevId = null;
  let prevTag = -1;
  for (let i = 0; i < arr.length; i++) {
    const item = arr[i];
    if (!isPlainObject(item)) return fail(CODES.ERR_SCHEMA_INVALID, `${field}[${i}]`);
    const idErr = checkCanonId(item.node_id, `${field}[${i}].node_id`);
    if (idErr) return idErr;
    const cmp = prevId === null ? -1 : utf8Compare(prevId, item.node_id);
    if (cmp > 0) return fail(CODES.ERR_SCHEMA_INVALID, `${field}[${i}].node_id (order)`);
    if (tagKey !== null) {
      const tag = item[tagKey];
      if (cmp === 0 && typeof tag === 'number' && tag < prevTag) {
        return fail(CODES.ERR_SCHEMA_INVALID, `${field}[${i}].${tagKey} (order)`);
      }
      if (cmp === 0 && typeof tag === 'number') prevTag = tag;
      else if (cmp < 0) prevTag = typeof tag === 'number' ? tag : -1;
    } else if (cmp === 0) {
      return fail(CODES.ERR_SCHEMA_INVALID, `${field}[${i}].node_id (duplicate)`);
    }
    prevId = item.node_id;
  }
  return null;
}

/** nodes[].params：键按 UTF-8 字节序升序、全为 JSON 整数、形态白名单 */
function validateParams(params, kind, field) {
  if (!isPlainObject(params)) return fail(CODES.ERR_SCHEMA_INVALID, `${field}.params`);
  const keys = Object.keys(params);
  let prev = null;
  const out = {};
  for (const k of keys) {
    if (!PARAM_KEY_RE.test(k)) return fail(CODES.ERR_SCHEMA_INVALID, `${field}.params.${k}`);
    if (prev !== null && utf8Compare(prev, k) >= 0) {
      return fail(CODES.ERR_SCHEMA_INVALID, `${field}.params (order)`);
    }
    prev = k;
    const err = checkInt(params[k], `${field}.params.${k}`);
    if (err) return err;
    out[k] = params[k];
  }
  // 判别键取值域（docs/83 §3.2，各自独立，严禁互用）
  if (kind === 'shape2d' && hasOwn(out, 'kind') && ![0, 1, 2, 3].includes(out.kind)) {
    return fail(CODES.ERR_SCHEMA_INVALID, `${field}.params.kind`);
  }
  if (kind === 'mesh' && hasOwn(out, 'src') && ![0, 1].includes(out.src)) {
    return fail(CODES.ERR_SCHEMA_INVALID, `${field}.params.src`);
  }
  if (kind === 'material' && hasOwn(out, 'tex') && ![0, 1].includes(out.tex)) {
    return fail(CODES.ERR_SCHEMA_INVALID, `${field}.params.tex`);
  }
  return { ok: true, value: out };
}

function validateNodes(arr) {
  const err = checkArrayGuard(arr, G.maxNodes, 'nodes');
  if (err) return err;
  const orderErr = checkSortedUnique(arr, 'nodes');
  if (orderErr) return orderErr;
  const out = [];
  for (let i = 0; i < arr.length; i++) {
    const item = arr[i];
    const field = `nodes[${i}]`;
    const keyErr = checkKeys(item, ['node_id', 'kind', 'params'], field);
    if (keyErr) return keyErr;
    if (!SCENE_GRAPH_NODE_KINDS.includes(item.kind)) {
      return fail(CODES.ERR_SCHEMA_INVALID, `${field}.kind`);
    }
    const p = validateParams(item.params, item.kind, field);
    if (!p.ok) return p;
    out.push({ node_id: item.node_id, kind: item.kind, params: p.value });
  }
  return { ok: true, value: out };
}

const SHAPE2D_DATA_KEYS = Object.freeze({
  rect: ['h', 'w', 'x', 'y'],
  circle: ['cx', 'cy', 'r'],
  polyline: ['n', 'points'],
  line: ['x0', 'x1', 'y0', 'y1'],
});

function validateShape2D(arr) {
  const err = checkArrayGuard(arr, G.maxNodes, 'shape2d');
  if (err) return err;
  const orderErr = checkSortedUnique(arr, 'shape2d');
  if (orderErr) return orderErr;
  const out = [];
  for (let i = 0; i < arr.length; i++) {
    const item = arr[i];
    const field = `shape2d[${i}]`;
    const keyErr = checkKeys(item, ['node_id', 'kind', 'data'], field);
    if (keyErr) return keyErr;
    if (!SHAPE2D_KINDS.includes(item.kind)) return fail(CODES.ERR_SCHEMA_INVALID, `${field}.kind`);
    const d = item.data;
    const dErr = checkKeys(d, SHAPE2D_DATA_KEYS[item.kind], `${field}.data`);
    if (dErr) return dErr;
    let data = null;
    if (item.kind === 'rect') {
      for (const k of ['h', 'w']) {
        const e = checkInt(d[k], `${field}.data.${k}`, INT_POS);
        if (e) return e;
      }
      for (const k of ['x', 'y']) {
        const e = checkInt(d[k], `${field}.data.${k}`, INT_SIGNED);
        if (e) return e;
      }
      data = { h: d.h, w: d.w, x: d.x, y: d.y };
    } else if (item.kind === 'circle') {
      for (const k of ['cx', 'cy']) {
        const e = checkInt(d[k], `${field}.data.${k}`, INT_SIGNED);
        if (e) return e;
      }
      const e = checkInt(d.r, `${field}.data.r`, INT_POS);
      if (e) return e;
      data = { cx: d.cx, cy: d.cy, r: d.r };
    } else if (item.kind === 'polyline') {
      const e = checkInt(d.n, `${field}.data.n`, { min: 2n, max: BigInt(G.maxPolylinePoints) });
      if (e) return e;
      if (!Array.isArray(d.points)) return fail(CODES.ERR_SCHEMA_INVALID, `${field}.data.points`);
      if (d.points.length > G.maxPolylinePoints) return fail(CODES.BUDGET_EXCEEDED, `${field}.data.points`);
      if (d.points.length !== d.n) return fail(CODES.ERR_SCHEMA_INVALID, `${field}.data.points`);
      const points = [];
      for (let j = 0; j < d.points.length; j++) {
        const pt = d.points[j];
        if (!Array.isArray(pt) || pt.length !== 2) {
          return fail(CODES.ERR_SCHEMA_INVALID, `${field}.data.points[${j}]`);
        }
        const ex = checkInt(pt[0], `${field}.data.points[${j}][0]`, INT_SIGNED);
        if (ex) return ex;
        const ey = checkInt(pt[1], `${field}.data.points[${j}][1]`, INT_SIGNED);
        if (ey) return ey;
        points.push([pt[0], pt[1]]);
      }
      data = { n: d.n, points };
    } else {
      for (const k of SHAPE2D_DATA_KEYS.line) {
        const e = checkInt(d[k], `${field}.data.${k}`, INT_SIGNED);
        if (e) return e;
      }
      data = { x0: d.x0, x1: d.x1, y0: d.y0, y1: d.y1 };
    }
    out.push({ node_id: item.node_id, kind: item.kind, data });
  }
  return { ok: true, value: out };
}

function validateTransform(arr) {
  const err = checkArrayGuard(arr, G.maxNodes, 'transform');
  if (err) return err;
  const orderErr = checkSortedUnique(arr, 'transform');
  if (orderErr) return orderErr;
  const keys = ['node_id', 'bind', 'tx', 'ty', 'tz', 'rx', 'ry', 'rz', 'sx', 'sy', 'sz'];
  const out = [];
  for (let i = 0; i < arr.length; i++) {
    const item = arr[i];
    const field = `transform[${i}]`;
    const keyErr = checkKeys(item, keys, field);
    if (keyErr) return keyErr;
    if (typeof item.bind !== 'string' || !BIND_RE.test(item.bind)) {
      return fail(CODES.ERR_SCHEMA_INVALID, `${field}.bind`);
    }
    const bounds = {
      tx: INT_SIGNED, ty: INT_SIGNED, tz: INT_SIGNED,
      rx: INT_MILLI, ry: INT_MILLI, rz: INT_MILLI,
      sx: INT_SCALE, sy: INT_SCALE, sz: INT_SCALE,
    };
    for (const [k, b] of Object.entries(bounds)) {
      const e = checkInt(item[k], `${field}.${k}`, b);
      if (e) return e;
    }
    const row = { node_id: item.node_id, bind: item.bind };
    for (const k of keys.slice(2)) row[k] = item[k];
    out.push(row);
  }
  return { ok: true, value: out };
}

function validateMaterial(arr) {
  const err = checkArrayGuard(arr, G.maxNodes, 'material');
  if (err) return err;
  const orderErr = checkSortedUnique(arr, 'material');
  if (orderErr) return orderErr;
  const keys = ['node_id', 'r', 'g', 'b', 'a', 'metallic', 'roughness', 'tex', 'tex_len', 'tex_sha256'];
  const out = [];
  for (let i = 0; i < arr.length; i++) {
    const item = arr[i];
    const field = `material[${i}]`;
    const keyErr = checkKeys(item, keys, field);
    if (keyErr) return keyErr;
    for (const k of ['r', 'g', 'b', 'a']) {
      const e = checkInt(item[k], `${field}.${k}`, INT_RGBA);
      if (e) return e;
    }
    for (const k of ['metallic', 'roughness']) {
      const e = checkInt(item[k], `${field}.${k}`, INT_PBR);
      if (e) return e;
    }
    const eTex = checkInt(item.tex, `${field}.tex`, INT_BOOL);
    if (eTex) return eTex;
    const eLen = checkInt(item.tex_len, `${field}.tex_len`, INT_BYTES);
    if (eLen) return eLen;
    const eHash = checkEmptyOrHash(item.tex_sha256, `${field}.tex_sha256`);
    if (eHash) return eHash;
    if (item.tex === 0 && (item.tex_len !== 0 || item.tex_sha256 !== '')) {
      return fail(CODES.ERR_SCHEMA_INVALID, `${field}.tex`);
    }
    if (item.tex === 1 && (item.tex_len < 1 || !HASH_RE.test(item.tex_sha256))) {
      return fail(CODES.ERR_SCHEMA_INVALID, `${field}.tex_sha256`);
    }
    const row = { node_id: item.node_id };
    for (const k of keys.slice(1)) row[k] = item[k];
    out.push(row);
  }
  return { ok: true, value: out };
}

function validateUv(arr) {
  const err = checkArrayGuard(arr, G.maxNodes, 'uv');
  if (err) return err;
  const orderErr = checkSortedUnique(arr, 'uv');
  if (orderErr) return orderErr;
  const keys = ['node_id', 'us', 'ut', 'ou', 'ot'];
  const out = [];
  for (let i = 0; i < arr.length; i++) {
    const item = arr[i];
    const field = `uv[${i}]`;
    const keyErr = checkKeys(item, keys, field);
    if (keyErr) return keyErr;
    for (const k of ['us', 'ut']) {
      const e = checkInt(item[k], `${field}.${k}`, INT_SCALE);
      if (e) return e;
    }
    for (const k of ['ou', 'ot']) {
      const e = checkInt(item[k], `${field}.${k}`, INT_UV_OFFSET);
      if (e) return e;
    }
    const row = { node_id: item.node_id };
    for (const k of keys.slice(1)) row[k] = item[k];
    out.push(row);
  }
  return { ok: true, value: out };
}

function validateMeshRefs(arr) {
  const err = checkArrayGuard(arr, G.maxNodes, 'mesh_refs');
  if (err) return err;
  const orderErr = checkSortedUnique(arr, 'mesh_refs');
  if (orderErr) return orderErr;
  const keys = ['node_id', 'src', 'kind', 'sha256', 'byte_len', 'av', 'sx', 'sy', 'sz'];
  const out = [];
  for (let i = 0; i < arr.length; i++) {
    const item = arr[i];
    const field = `mesh_refs[${i}]`;
    const keyErr = checkKeys(item, keys, field);
    if (keyErr) return keyErr;
    const eSrc = checkInt(item.src, `${field}.src`, INT_BOOL);
    if (eSrc) return eSrc;
    if (!MESH_KINDS.includes(item.kind)) return fail(CODES.ERR_SCHEMA_INVALID, `${field}.kind`);
    const eHash = checkEmptyOrHash(item.sha256, `${field}.sha256`);
    if (eHash) return eHash;
    const eLen = checkInt(item.byte_len, `${field}.byte_len`, INT_BYTES);
    if (eLen) return eLen;
    const eAv = checkInt(item.av, `${field}.av`, INT_BOOL);
    if (eAv) return eAv;
    for (const k of ['sx', 'sy', 'sz']) {
      const e = checkInt(item[k], `${field}.${k}`, { min: 0n, max: BigInt(G.coordLimit) });
      if (e) return e;
    }
    if (item.src === 0) {
      if (!['gltf', 'obj'].includes(item.kind) || item.av !== 1 || item.byte_len < 1
        || item.sx !== 0 || item.sy !== 0 || item.sz !== 0 || !HASH_RE.test(item.sha256)) {
        return fail(CODES.ERR_SCHEMA_INVALID, `${field}.src`);
      }
    } else {
      if (item.kind !== 'box' || item.av !== 0 || item.sha256 !== '' || item.byte_len !== 0
        || item.sx < 1 || item.sy < 1 || item.sz < 1) {
        return fail(CODES.ERR_SCHEMA_INVALID, `${field}.src`);
      }
    }
    const row = { node_id: item.node_id };
    for (const k of keys.slice(1)) row[k] = item[k];
    out.push(row);
  }
  return { ok: true, value: out };
}

const DERIVED_PARAMS_KEYS = Object.freeze({
  101: ['sx', 'sy', 'sz'],
  102: ['bevel', 'contour_kind', 'depth'],
  103: ['bevel', 'contour_kind', 'depth'],
  104: ['av', 'h0', 'h1', 'h2', 'h3', 'kind', 'len'],
});

function validateDerivedParams(params, tag, field) {
  const f = `${field}.params`;
  const keyErr = checkKeys(params, DERIVED_PARAMS_KEYS[tag], f);
  if (keyErr) return keyErr;
  if (tag === 101) {
    for (const k of ['sx', 'sy', 'sz']) {
      const e = checkInt(params[k], `${f}.${k}`, INT_POS);
      if (e) return e;
    }
    return { ok: true, value: { sx: params.sx, sy: params.sy, sz: params.sz } };
  }
  if (tag === 102 || tag === 103) {
    const expectedContour = tag === 102 ? 0 : 2;
    const e1 = checkInt(params.bevel, `${f}.bevel`, { min: 0n, max: BigInt(G.coordLimit) });
    if (e1) return e1;
    const e2 = checkInt(params.contour_kind, `${f}.contour_kind`, { min: BigInt(expectedContour), max: BigInt(expectedContour) });
    if (e2) return e2;
    const e3 = checkInt(params.depth, `${f}.depth`, INT_POS);
    if (e3) return e3;
    return { ok: true, value: { bevel: params.bevel, contour_kind: params.contour_kind, depth: params.depth } };
  }
  // tag === 104
  const eAv = checkInt(params.av, `${f}.av`, { min: 1n, max: 1n });
  if (eAv) return eAv;
  for (const k of ['h0', 'h1', 'h2', 'h3']) {
    const e = checkInt(params[k], `${f}.${k}`);
    if (e) return e;
  }
  const eKind = checkInt(params.kind, `${f}.kind`, INT_BOOL);
  if (eKind) return eKind;
  const eLen = checkInt(params.len, `${f}.len`, { min: 1n, max: BigInt(G.maxJsonBytes) });
  if (eLen) return eLen;
  const out = { av: params.av };
  for (const k of ['h0', 'h1', 'h2', 'h3', 'kind', 'len']) out[k] = params[k];
  return { ok: true, value: out };
}

function validateDerivedMeshes(arr) {
  const err = checkArrayGuard(arr, G.maxDerivedMeshes, 'derived_meshes');
  if (err) return err;
  const orderErr = checkSortedUnique(arr, 'derived_meshes', 'derive_tag');
  if (orderErr) return orderErr;
  const keys = ['node_id', 'source_kind', 'derive_tag', 'vertex_count', 'face_count',
    'vertices', 'faces', 'params', 'derived_hash'];
  const out = [];
  for (let i = 0; i < arr.length; i++) {
    const item = arr[i];
    const field = `derived_meshes[${i}]`;
    const keyErr = checkKeys(item, keys, field);
    if (keyErr) return keyErr;
    if (!SOURCE_KINDS.includes(item.source_kind)) return fail(CODES.ERR_SCHEMA_INVALID, `${field}.source_kind`);
    if (!DERIVE_TAGS.includes(item.derive_tag)) return fail(CODES.ERR_SCHEMA_INVALID, `${field}.derive_tag`);
    const eVc = checkInt(item.vertex_count, `${field}.vertex_count`,
      { min: 0n, max: BigInt(G.maxDerivedVerticesPerMesh) });
    if (eVc) return eVc;
    const eFc = checkInt(item.face_count, `${field}.face_count`,
      { min: 0n, max: BigInt(G.maxDerivedFacesPerMesh) });
    if (eFc) return eFc;
    const eH = checkHash(item.derived_hash, `${field}.derived_hash`);
    if (eH) return eH;
    if (!Array.isArray(item.vertices) || item.vertices.length > G.maxDerivedVerticesPerMesh
      || item.vertices.length !== item.vertex_count) {
      return fail(CODES.ERR_SCHEMA_INVALID, `${field}.vertices`);
    }
    const vertices = [];
    for (let j = 0; j < item.vertices.length; j++) {
      const v = item.vertices[j];
      const vErr = checkIntArray3(v, `${field}.vertices[${j}]`, INT_COORD);
      if (vErr) return vErr;
      vertices.push([v[0], v[1], v[2]]);
    }
    if (!Array.isArray(item.faces) || item.faces.length > G.maxDerivedFacesPerMesh
      || item.faces.length !== item.face_count) {
      return fail(CODES.ERR_SCHEMA_INVALID, `${field}.faces`);
    }
    const faces = [];
    for (let j = 0; j < item.faces.length; j++) {
      const f = item.faces[j];
      const fErr = checkIntArray3(f, `${field}.faces[${j}]`, INT_FACE_INDEX);
      if (fErr) return fErr;
      if (f[0] >= item.vertex_count || f[1] >= item.vertex_count || f[2] >= item.vertex_count) {
        return fail(CODES.ERR_SCHEMA_INVALID, `${field}.faces[${j}] (index)`);
      }
      faces.push([f[0], f[1], f[2]]);
    }
    const p = validateDerivedParams(item.params, item.derive_tag, field);
    if (!p.ok) return p;
    // 派生标签 ↔ source_kind / 顶点面数条件（docs/83 §11.1 allOf）
    const tag = item.derive_tag;
    const expectedSource = tag === 101 ? 'box_mesh' : (tag === 104 ? 'asset_ref' : 'extrude');
    if (item.source_kind !== expectedSource) return fail(CODES.ERR_SCHEMA_INVALID, `${field}.source_kind`);
    if ((tag === 101 || tag === 102) && (item.vertex_count !== 8 || item.face_count !== 12)) {
      return fail(CODES.ERR_SCHEMA_INVALID, `${field}.vertex_count`);
    }
    if (tag === 104 && (item.vertex_count !== 0 || item.face_count !== 0)) {
      return fail(CODES.ERR_SCHEMA_INVALID, `${field}.vertices`);
    }
    out.push({
      node_id: item.node_id,
      source_kind: item.source_kind,
      derive_tag: tag,
      vertex_count: item.vertex_count,
      face_count: item.face_count,
      vertices,
      faces,
      params: p.value,
      derived_hash: item.derived_hash,
    });
  }
  return { ok: true, value: out };
}

function checkIntArray3(v, field, bounds) {
  if (!Array.isArray(v) || v.length !== 3) return fail(CODES.ERR_SCHEMA_INVALID, field);
  for (let i = 0; i < 3; i++) {
    const e = checkInt(v[i], `${field}[${i}]`, bounds);
    if (e) return e;
  }
  return null;
}

function validateRenderHints(rs) {
  const err = checkKeys(rs, ['backend_hint', 'line_width'], 'render_hints');
  if (err) return err;
  if (rs.backend_hint !== 'svg-dom-fallback') return fail(CODES.ERR_SCHEMA_INVALID, 'render_hints.backend_hint');
  const e = checkInt(rs.line_width, 'render_hints.line_width', { min: 1n, max: 1n });
  if (e) return e;
  return { ok: true, value: { backend_hint: rs.backend_hint, line_width: rs.line_width } };
}

/**
 * 本地重算 scene_graph_hash（docs/82 §7.4 / docs/84 §8.2）：
 * SHA256(b"VIBELOOM_SCENE_GRAPH_V1"(23B) ‖ 1:LeU32(4B) ‖ utf8(canonical_json(SceneGraphPreimage 12 字段)))
 */
export function computeSceneGraphHash(sceneGraph) {
  const preimage = {};
  for (const k of SCENE_GRAPH_PREIMAGE_KEYS) preimage[k] = sceneGraph[k];
  const domain = new TextEncoder().encode(SCENE_GRAPH_DOMAIN_SEP); // 23B
  const sv = new Uint8Array([1, 0, 0, 0]); // LeU32 1
  const body = new TextEncoder().encode(canonicalJson(preimage));
  const buf = new Uint8Array(domain.length + sv.length + body.length);
  buf.set(domain, 0);
  buf.set(sv, domain.length);
  buf.set(body, domain.length + sv.length);
  return sha256(buf);
}

/** 完整 14 键 canonical JSON 文本（不含末尾 LF） */
export function canonicalSceneGraphJson(sceneGraph) {
  return canonicalJson(sceneGraph);
}

/**
 * 校验原始 F6 场景图描述文本并产出冻结只读对象。
 * @param {string} rawText
 * @returns {{ok:true, sceneGraph:object}|{ok:false, code:string, field:string}}
 */
export function validateSceneGraphText(rawText) {
  if (typeof rawText !== 'string') return fail(CODES.ERR_SCHEMA_INVALID, 'body');
  const rawBytes = new TextEncoder().encode(rawText);
  if (rawBytes.length > G.maxJsonBytes) return fail(CODES.BUDGET_EXCEEDED, 'json_bytes');

  const floatToken = findFloatToken(rawText);
  if (floatToken) return fail(CODES.ERR_SCHEMA_INVALID, `float:${floatToken}`);

  let parsed;
  try {
    parsed = parseJsonExact(rawText);
  } catch (_) {
    return fail(CODES.ERR_SCHEMA_INVALID, 'json');
  }
  if (!isPlainObject(parsed)) return fail(CODES.ERR_SCHEMA_INVALID, 'root');
  const badKey = findForbiddenKey(parsed);
  if (badKey) return fail(CODES.ERR_SCHEMA_INVALID, badKey);

  // 顶层 14 键闭合（render_hints 可选）
  const keyErr = checkKeys(parsed, SCENE_GRAPH_REQUIRED_TOP_KEYS, 'root', ['render_hints']);
  if (keyErr) return keyErr;
  for (const k of Object.keys(parsed)) {
    if (!SCENE_GRAPH_TOP_LEVEL_KEYS.includes(k)) return fail(CODES.ERR_SCHEMA_INVALID, k);
  }

  // 版本位独立（docs/83 §9.3）
  if (parsed.format_version !== SCENE_GRAPH_FORMAT_VERSION) {
    return fail(CODES.ERR_SCHEMA_INVALID, 'format_version');
  }
  if (!SUPPORTED_SCENE_GRAPH_SCHEMA_VERSIONS.includes(parsed.scene_graph_schema_version)) {
    return fail(CODES.ERR_SCHEMA_VERSION_UNSUPPORTED, 'scene_graph_schema_version');
  }
  if (!SUPPORTED_WORLD_SCHEMA_VERSIONS.includes(parsed.world_schema_version)) {
    return fail(CODES.ERR_SCHEMA_VERSION_UNSUPPORTED, 'world_schema_version');
  }
  for (const k of ['format_version', 'scene_graph_schema_version', 'world_schema_version']) {
    const e = checkInt(parsed[k], k, { min: 0n });
    if (e) return e;
  }

  for (const h of ['source_hash', 'scene_graph_hash']) {
    const e = checkHash(parsed[h], h);
    if (e) return e;
  }

  const unitsErr = checkKeys(parsed.units, ['length', 'time', 'fixed_scale'], 'units');
  if (unitsErr) return unitsErr;
  if (parsed.units.length !== UNITS.length || parsed.units.time !== UNITS.time) {
    return fail(CODES.ERR_SCHEMA_INVALID, 'units');
  }
  const fsErr = checkInt(parsed.units.fixed_scale, 'units.fixed_scale', { min: BigInt(UNITS.fixed_scale), max: BigInt(UNITS.fixed_scale) });
  if (fsErr) return fsErr;

  const validators = [
    ['nodes', validateNodes],
    ['shape2d', validateShape2D],
    ['transform', validateTransform],
    ['material', validateMaterial],
    ['uv', validateUv],
    ['mesh_refs', validateMeshRefs],
    ['derived_meshes', validateDerivedMeshes],
  ];
  const sceneGraph = {
    format_version: parsed.format_version,
    scene_graph_schema_version: parsed.scene_graph_schema_version,
    world_schema_version: parsed.world_schema_version,
    source_hash: parsed.source_hash,
    scene_graph_hash: parsed.scene_graph_hash,
    units: { length: parsed.units.length, time: parsed.units.time, fixed_scale: parsed.units.fixed_scale },
  };
  for (const [key, fn] of validators) {
    const r = fn(parsed[key]);
    if (!r.ok) return r;
    sceneGraph[key] = r.value;
  }
  if (hasOwn(parsed, 'render_hints')) {
    const r = validateRenderHints(parsed.render_hints);
    if (!r.ok) return r;
    sceneGraph.render_hints = r.value;
  }

  // L1-4 规范化逐字节断言：键序/缩进/重复键/CRLF/多余空格/末尾 LF 全由此兜住
  try {
    if (canonicalJson(sceneGraph) + '\n' !== rawText) {
      return fail(CODES.ERR_SCHEMA_INVALID, 'canonical');
    }
  } catch (_) {
    return fail(CODES.ERR_SCHEMA_INVALID, 'canonical');
  }

  // L1-7 scene_graph_hash 本地重算（Web 不验 source_hash == world.hash()，A-84-06）
  const recomputed = computeSceneGraphHash(sceneGraph);
  if (recomputed !== sceneGraph.scene_graph_hash) {
    return fail(CODES.HASH_MISMATCH, 'scene_graph_hash');
  }

  return { ok: true, sceneGraph: freezeScene(sceneGraph) };
}

/** F6 只读文案取值（与 F4 messageForCode 分离，不污染 F4 文案表） */
export function sceneGraphMessageForCode(code, lang = 'zh', field = '') {
  const dict = SCENE_GRAPH_COPY[lang] || SCENE_GRAPH_COPY.zh;
  let text = dict.errors[code] || dict.unknownCode.replace('{code}', code);
  if (field) text = text.replace('{field}', field);
  return text;
}
