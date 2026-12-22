/**
 * 纯 JS SHA-256 + docs/65 §5.2 `SceneProjection` canonical 编码。
 * 用于 Web 壳加载前重算 scene_hash 并与 JSON 声明值比对（docs/66 §4.2 #7）。
 * 零外部依赖、同步执行、浏览器与 Node 22 共用；不触碰任何 World 文件。
 *
 * 口径（docs/65 §5.1/§5.2）：
 *   scene_hash = SHA256(
 *     b"VIBELOOM_SCENE_V1"(17B)
 *     ‖ schema_version:LeU32(4B)
 *     ‖ postcard(SceneProjection 字段 1..10)
 *   )
 *   整数定长 LE（LeU32 4B / LeU64 8B / LeI64 8B）；CanonStr = LeU32 长度 + UTF8；
 *   容器长度用 postcard varint；Option = 1B tag；定长数组无长度前缀。
 */

import { SCENE_DOMAIN_SEP } from './constants.js';

/** 可变字节缓冲（仅使用整数运算） */
class ByteWriter {
  constructor() {
    this.bytes = [];
  }

  u8(v) {
    this.bytes.push(v & 0xff);
  }

  /** postcard 无符号 varint（LEB128） */
  varint(v) {
    let n = BigInt(v);
    while (n >= 0x80n) {
      this.u8(Number((n & 0x7fn) | 0x80n));
      n >>= 7n;
    }
    this.u8(Number(n));
  }

  /** LeU32 定长 4 字节 */
  leU32(v) {
    let n = BigInt(v) & 0xffffffffn;
    for (let i = 0; i < 4; i++) {
      this.u8(Number(n & 0xffn));
      n >>= 8n;
    }
  }

  /** LeU64 定长 8 字节 */
  leU64(v) {
    let n = BigInt(v);
    for (let i = 0; i < 8; i++) {
      this.u8(Number(n & 0xffn));
      n >>= 8n;
    }
  }

  /** LeI64 定长 8 字节（补码） */
  leI64(v) {
    let n = BigInt(v);
    if (n < 0n) n += 1n << 64n;
    for (let i = 0; i < 8; i++) {
      this.u8(Number(n & 0xffn));
      n >>= 8n;
    }
  }

  /** CanonStr = LeU32 长度 + UTF-8 裸字节 */
  canonStr(s) {
    const utf8 = new TextEncoder().encode(s);
    this.leU32(utf8.length);
    for (let i = 0; i < utf8.length; i++) this.u8(utf8[i]);
  }

  /** 裸 32B 哈希（"0x" + 64 hex） */
  hash32(hex) {
    const body = hex.slice(2);
    for (let i = 0; i < 64; i += 2) {
      this.u8(parseInt(body.slice(i, i + 2), 16));
    }
  }

  fixedI64Array(arr) {
    for (let i = 0; i < arr.length; i++) this.leI64(arr[i]);
  }

  rawBytes(u8arr) {
    for (let i = 0; i < u8arr.length; i++) this.u8(u8arr[i]);
  }

  toU8() {
    return new Uint8Array(this.bytes);
  }
}

const SHA256_K = new Uint32Array([
  0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
  0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
  0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
  0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
  0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
  0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
  0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
  0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
]);

function rotr(x, n) {
  return (x >>> n) | (x << (32 - n));
}

/** 标准 FIPS 180-4 SHA-256，返回 "0x" + 64 小写 hex */
export function sha256(input) {
  const bytes = input instanceof Uint8Array ? input : new TextEncoder().encode(String(input));
  const bitLen = BigInt(bytes.length) * 8n;
  const paddedLen = (((bytes.length + 9 + 63) >> 6) << 6);
  const padded = new Uint8Array(paddedLen);
  padded.set(bytes);
  padded[bytes.length] = 0x80;
  // 末尾 8 字节为 64 位大端比特长度
  for (let i = 0; i < 8; i++) {
    padded[paddedLen - 1 - i] = Number((bitLen >> BigInt(8 * i)) & 0xffn);
  }

  let h0 = 0x6a09e667, h1 = 0xbb67ae85, h2 = 0x3c6ef372, h3 = 0xa54ff53a;
  let h4 = 0x510e527f, h5 = 0x9b05688c, h6 = 0x1f83d9ab, h7 = 0x5be0cd19;
  const w = new Uint32Array(64);

  for (let off = 0; off < paddedLen; off += 64) {
    for (let i = 0; i < 16; i++) {
      const j = off + i * 4;
      w[i] = ((padded[j] << 24) | (padded[j + 1] << 16) | (padded[j + 2] << 8) | padded[j + 3]) >>> 0;
    }
    for (let i = 16; i < 64; i++) {
      const s0 = rotr(w[i - 15], 7) ^ rotr(w[i - 15], 18) ^ (w[i - 15] >>> 3);
      const s1 = rotr(w[i - 2], 17) ^ rotr(w[i - 2], 19) ^ (w[i - 2] >>> 10);
      w[i] = (w[i - 16] + s0 + w[i - 7] + s1) >>> 0;
    }
    let a = h0, b = h1, c = h2, d = h3, e = h4, f = h5, g = h6, h = h7;
    for (let i = 0; i < 64; i++) {
      const S1 = rotr(e, 6) ^ rotr(e, 11) ^ rotr(e, 25);
      const ch = (e & f) ^ (~e & g);
      const t1 = (h + S1 + ch + SHA256_K[i] + w[i]) >>> 0;
      const S0 = rotr(a, 2) ^ rotr(a, 13) ^ rotr(a, 22);
      const maj = (a & b) ^ (a & c) ^ (b & c);
      const t2 = (S0 + maj) >>> 0;
      h = g; g = f; f = e; e = (d + t1) >>> 0;
      d = c; c = b; b = a; a = (t1 + t2) >>> 0;
    }
    h0 = (h0 + a) >>> 0; h1 = (h1 + b) >>> 0; h2 = (h2 + c) >>> 0; h3 = (h3 + d) >>> 0;
    h4 = (h4 + e) >>> 0; h5 = (h5 + f) >>> 0; h6 = (h6 + g) >>> 0; h7 = (h7 + h) >>> 0;
  }

  const out = new Uint8Array(32);
  const hs = [h0, h1, h2, h3, h4, h5, h6, h7];
  for (let i = 0; i < 8; i++) {
    out[i * 4] = (hs[i] >>> 24) & 0xff;
    out[i * 4 + 1] = (hs[i] >>> 16) & 0xff;
    out[i * 4 + 2] = (hs[i] >>> 8) & 0xff;
    out[i * 4 + 3] = hs[i] & 0xff;
  }
  return '0x' + Array.from(out, (b) => b.toString(16).padStart(2, '0')).join('');
}

/** 枚举字面量 → LeU32 编码 */
const UNIT_CODES = Object.freeze({ mm: 0, ms: 0 });
const KIND_CODES = Object.freeze({ box: 0 });

/**
 * 按 docs/65 §5.2 编码 SceneProjection 字段 1..10（不含 scene_hash 自身、render_settings、布局字段）。
 */
export function encodeSceneProjection(scene) {
  const w = new ByteWriter();
  // #1 format_version
  w.leU32(scene.format_version);
  // #2 world_schema_version
  w.leU32(scene.world_schema_version);
  // #3 source_hash（裸 32B）
  w.hash32(scene.source_hash);
  // #4 units.length / #5 units.time
  w.leU32(UNIT_CODES[scene.units.length]);
  w.leU32(UNIT_CODES[scene.units.time]);
  // #6 units.fixed_scale
  w.leU64(scene.units.fixed_scale);

  // #7 render_items
  w.varint(scene.render_items.length);
  for (const item of scene.render_items) {
    w.canonStr(item.node_id);
    w.leU32(KIND_CODES[item.kind]);
    w.fixedI64Array(item.aabb);
  }

  // #8 camera (Option)
  if (scene.camera === null) {
    w.u8(0);
  } else {
    w.u8(1);
    w.canonStr(scene.camera.node_id);
    w.fixedI64Array(scene.camera.eye);
    w.fixedI64Array(scene.camera.target);
    w.leI64(scene.camera.far);
    w.leI64(scene.camera.half_span);
    w.leU32(scene.camera.axis);
  }

  // #9 keyframes
  w.varint(scene.keyframes.length);
  for (const kf of scene.keyframes) {
    w.canonStr(kf.node_id);
    w.leI64(kf.t);
    w.fixedI64Array(kf.eye);
    w.fixedI64Array(kf.target);
  }

  // #10 frame_summary (Option)
  if (scene.frame_summary === null) {
    w.u8(0);
  } else {
    const fs = scene.frame_summary;
    w.u8(1);
    w.canonStr(fs.compositor);
    w.leI64(fs.width);
    w.leI64(fs.height);
    w.leU32(fs.frames);
    w.leI64(fs.t0);
    w.leI64(fs.dt);
    w.leI64(fs.t);
    w.varint(fs.visible.length);
    for (const id of fs.visible) w.canonStr(id);
    w.hash32(fs.frame_hash);
    w.hash32(fs.seq_hash);
  }
  return w.toU8();
}

/** 计算 scene_hash（返回 "0x"+64hex） */
export function computeSceneHash(scene) {
  const prefix = new TextEncoder().encode(SCENE_DOMAIN_SEP); // 17B
  const sv = new ByteWriter();
  sv.leU32(scene.schema_version);
  const proj = encodeSceneProjection(scene);
  const preimage = new Uint8Array(prefix.length + 4 + proj.length);
  preimage.set(prefix, 0);
  preimage.set(sv.toU8(), prefix.length);
  preimage.set(proj, prefix.length + 4);
  return sha256(preimage);
}
