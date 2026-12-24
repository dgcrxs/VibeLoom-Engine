/**
 * F4 Web 壳单测（Node 22 node:test，零外部依赖）。
 * 覆盖：SHA-256 / canonical scene_hash / 严格 schema 门禁 / 护栏 / P3 §2.3 BigInt 采样 / 只读约束。
 * 运行：node --test web/tests/sampler.test.mjs
 */

import test from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import path from 'node:path';

import { sha256, computeSceneHash, encodeSceneProjection } from '../src/scene/hash.js';
import { validateSceneText } from '../src/scene/schema.js';
import { divEuclid, interpCoord, samplePose, sampleFrame, validateT, visibleAt } from '../src/scene/sampler.js';
import { computeWireframe } from '../src/projection/wireframe.js';
import { CODES, COPY, SUPPORTED_SCENE_SCHEMA_VERSIONS, SUPPORTED_WORLD_SCHEMA_VERSIONS } from '../src/scene/constants.js';

const DIR = path.dirname(fileURLToPath(import.meta.url));
const SAMPLE = readFileSync(path.join(DIR, 'fixtures/sample.scene.json'), 'utf8');
const sampleScene = JSON.parse(SAMPLE);
// F5：world_schema_version=4 的最小夹具（Asset 节点不投影，render_items 仍只含 Box）
const SAMPLE_V4 = readFileSync(path.join(DIR, 'fixtures/sample-v4.scene.json'), 'utf8');
const sampleSceneV4 = JSON.parse(SAMPLE_V4);

test('SHA-256 与 Node crypto 逐字节一致', () => {
  for (const s of ['', 'abc', 'VIBELOOM_SCENE_V1', SAMPLE]) {
    const expected = '0x' + createHash('sha256').update(s).digest('hex');
    assert.equal(sha256(s), expected);
  }
});

test('scene_hash canonical 编码对齐 docs/65 §5.2（域串 + sv:LeU32 + postcard）', () => {
  const proj = encodeSceneProjection(sampleScene);
  const pre = Buffer.concat([Buffer.from('VIBELOOM_SCENE_V1'), Buffer.from([1, 0, 0, 0]), Buffer.from(proj)]);
  const expected = '0x' + createHash('sha256').update(pre).digest('hex');
  assert.equal(computeSceneHash(sampleScene), expected);
  assert.equal(computeSceneHash(sampleScene), sampleScene.scene_hash);
});

test('自带示例通过 14 项加载前校验且 11 顶层键齐全有序', () => {
  const v = validateSceneText(SAMPLE);
  assert.equal(v.ok, true, `${v.code} ${v.field}`);
  assert.deepEqual(Object.keys(v.scene), [
    'format_version', 'schema_version', 'world_schema_version', 'source_hash', 'scene_hash',
    'units', 'render_items', 'camera', 'keyframes', 'frame_summary', 'render_settings',
  ]);
  assert.equal(Object.isFrozen(v.scene), true);
});

test('divEuclid 向 −∞ 取整（FV-P3-17 负数跨零）', () => {
  assert.equal(divEuclid(3n, 2n), 1n);
  assert.equal(divEuclid(-3n, 2n), -2n);
  assert.equal(divEuclid(-4n, 2n), -2n);
  assert.equal(divEuclid(0n, 5n), 0n);
  assert.equal(interpCoord(500n, 2400n, 0n, 200n, 50n).value, 975n);
  assert.equal(interpCoord(0n, -3n, 0n, 2n, 1n).value, -2n);
});

test('P3 §2.3 采样：t=0/100/200/250 夹取与逐坐标独立取整', () => {
  const p0 = samplePose(sampleScene, 0n);
  assert.equal(p0.ok, true);
  assert.deepEqual(p0.eye.map(String), ['2000', '500', '1200']);
  const p100 = samplePose(sampleScene, 100n);
  assert.equal(p100.ok, true);
  assert.deepEqual(p100.eye.map(String), ['2000', '1450', '1200']);
  assert.deepEqual(p100.target.map(String), ['500', '1450', '175']);
  const p200 = samplePose(sampleScene, 200n);
  const p250 = samplePose(sampleScene, 250n); // 右端夹取
  assert.deepEqual(p250.eye, p200.eye);
  assert.deepEqual(p250.target, p200.target);
});

test('可见集合与 frustum 同口径（t=0 → n1,n3；t=200 → n3）', () => {
  const f0 = sampleFrame(sampleScene, 0n);
  assert.equal(f0.ok, true);
  assert.deepEqual(f0.visible, ['n1', 'n3']);
  const f200 = sampleFrame(sampleScene, 200n);
  assert.deepEqual(f200.visible, ['n3']);
  const vis = visibleAt(sampleScene, samplePose(sampleScene, 0n));
  assert.deepEqual(vis.visible, ['n1', 'n3']);
});

test('t < 0 与非整数被拦截（EX-F4-08 / ERR_PARAM_TYPE）', () => {
  assert.equal(validateT(-1).code, CODES.ERR_PARAM_TYPE);
  assert.equal(validateT(1.5).code, CODES.ERR_PARAM_TYPE);
  assert.equal(validateT(NaN).code, CODES.ERR_PARAM_TYPE);
  assert.equal(validateT(0).ok, true);
});

test('姿态退化 P==T → EVAL_ERROR', () => {
  const degenerate = structuredClone(sampleScene);
  degenerate.keyframes[0].eye = [...degenerate.keyframes[0].target];
  degenerate.scene_hash = '0x' + '0'.repeat(64); // 触发 HASH_MISMATCH 前先测采样
  const r = samplePose(degenerate, 0n);
  assert.equal(r.code, CODES.EVAL_ERROR);
});

test('篡改 source_hash → HASH_MISMATCH（docs/66 §4.2 #7）', () => {
  const tampered = structuredClone(sampleScene);
  tampered.source_hash = '0x' + 'f'.repeat(64);
  const v = validateSceneText(JSON.stringify(tampered));
  assert.equal(v.code, CODES.HASH_MISMATCH);
});

test('浮点 token / 原型污染 / 未知键 / 排序异常 → ERR_SCHEMA_INVALID', () => {
  const withFloat = SAMPLE.replace('"fixed_scale":1000', '"fixed_scale":1000.0');
  assert.equal(validateSceneText(withFloat).code, CODES.ERR_SCHEMA_INVALID);

  const withProto = SAMPLE.replace('"units":{', '"__proto__":{"polluted":true},"units":{');
  assert.equal(validateSceneText(withProto).code, CODES.ERR_SCHEMA_INVALID);

  const extra = structuredClone(sampleScene);
  extra.unexpected = 1;
  assert.equal(validateSceneText(JSON.stringify(extra)).code, CODES.ERR_SCHEMA_INVALID);

  const unsorted = structuredClone(sampleScene);
  unsorted.render_items.reverse();
  assert.equal(validateSceneText(JSON.stringify(unsorted)).code, CODES.ERR_SCHEMA_INVALID);
});

test('版本不匹配 → ERR_SCHEMA_VERSION_UNSUPPORTED（C-11：world 6 拒 / scene 2 拒）', () => {
  const sv = structuredClone(sampleScene);
  sv.schema_version = 2;
  assert.equal(validateSceneText(JSON.stringify(sv)).code, CODES.ERR_SCHEMA_VERSION_UNSUPPORTED);
  const wsv = structuredClone(sampleScene);
  wsv.world_schema_version = 6;
  assert.equal(validateSceneText(JSON.stringify(wsv)).code, CODES.ERR_SCHEMA_VERSION_UNSUPPORTED);
  assert.equal(
    validateSceneText(JSON.stringify(wsv)).field,
    'world_schema_version',
    '越界 world 版本应指向 world_schema_version 字段',
  );
  const wsv0 = structuredClone(sampleScene);
  wsv0.world_schema_version = 0;
  assert.equal(validateSceneText(JSON.stringify(wsv0)).code, CODES.ERR_SCHEMA_VERSION_UNSUPPORTED);
});

test('F6 C-11：world_schema_version=5 的 F4 场景描述可加载（scene schema_version 不升）', () => {
  const v5 = structuredClone(sampleScene);
  v5.world_schema_version = 5;
  v5.scene_hash = computeSceneHash(v5); // 重算 F4 域 scene_hash 以保持自洽
  const v = validateSceneText(JSON.stringify(v5));
  assert.equal(v.ok, true, `${v.code} ${v.field}`);
  assert.equal(v.scene.world_schema_version, 5);
  assert.equal(v.scene.schema_version, 1, 'F4 scene schema_version 保持 1');
  assert.equal(v.scene.scene_hash, v5.scene_hash);
  assert.equal(Object.isFrozen(v.scene), true);
});

test('F5：world_schema_version=4 场景描述可加载，render_items 仍只含 Box（INV-F5-13）', () => {
  const v = validateSceneText(SAMPLE_V4);
  assert.equal(v.ok, true, `${v.code} ${v.field}`);
  assert.equal(v.scene.world_schema_version, 4);
  assert.equal(v.scene.schema_version, 1, 'scene schema_version 不随 World 升级');
  assert.equal(Object.isFrozen(v.scene), true);
  assert.deepEqual(Object.keys(v.scene), [
    'format_version', 'schema_version', 'world_schema_version', 'source_hash', 'scene_hash',
    'units', 'render_items', 'camera', 'keyframes', 'frame_summary', 'render_settings',
  ]);
  // Asset 节点不投影为渲染项：render_items 仍只有 Box（与 v3 同形同值）
  assert.equal(v.scene.render_items.length, 3);
  assert.deepEqual(
    v.scene.render_items.map((it) => it.kind),
    ['box', 'box', 'box'],
  );
  assert.deepEqual(v.scene.render_items, sampleScene.render_items);
  assert.deepEqual(sampleSceneV4.render_items, sampleScene.render_items);
  // 采样/线框与 v3 同口径（v4 不改变渲染与投影行为）
  const p0 = samplePose(v.scene, 0n);
  assert.equal(p0.ok, true);
  assert.deepEqual(sampleFrame(v.scene, 0n).visible, ['n1', 'n3']);
  const wire = computeWireframe(v.scene, new Set(['n1', 'n3']));
  assert.equal(wire.viewBox, '-180 -170 2160 2040');
  assert.equal(wire.lineCount, 36);
});

test('F6 C-15：Web 支持集与错误文案口径（World v1~5 / scene v1）', () => {
  assert.deepEqual([...SUPPORTED_WORLD_SCHEMA_VERSIONS], [1, 2, 3, 4, 5]);
  assert.deepEqual([...SUPPORTED_SCENE_SCHEMA_VERSIONS], [1]);
  for (const v of [1, 2, 3, 4, 5]) {
    assert.equal(SUPPORTED_WORLD_SCHEMA_VERSIONS.includes(v), true, `world v${v} 应被接受`);
  }
  assert.equal(SUPPORTED_WORLD_SCHEMA_VERSIONS.includes(6), false);
  const zh = COPY.zh.errors.ERR_SCHEMA_VERSION_UNSUPPORTED;
  const en = COPY.en.errors.ERR_SCHEMA_VERSION_UNSUPPORTED;
  assert.match(zh, /World v1~5/);
  assert.match(zh, /场景描述 v1/);
  assert.match(en, /World v1–5/);
  assert.match(en, /scene v1/);
  // 诚实措辞：只读声明仍在，且不含禁用词
  for (const t of [zh, en]) {
    assert.match(t, /未写入任何状态|no state written/);
    assert.doesNotMatch(t, /渲染引擎|GPU 加速渲染|实时光栅|60fps|资产导入/);
  }
});

test('render_settings 变化不影响 scene_hash（FV-F4-09）', () => {
  const a = structuredClone(sampleScene);
  const b = structuredClone(sampleScene);
  b.render_settings = { backend_hint: 'auto', background: [1, 2, 3] };
  assert.equal(computeSceneHash(a), computeSceneHash(b));
});

test('线框与后端 svg.rs 逐元素同源：AABB 并集 viewBox / 正交 XY / 固定棱序', () => {
  const wire = computeWireframe(sampleScene, new Set(['n1', 'n3']));
  assert.equal(wire.boxes.length, sampleScene.render_items.length);
  assert.equal(wire.lineCount, sampleScene.render_items.length * 12);
  assert.equal(wire.viewBox, '-180 -170 2160 2040');
  assert.equal(wire.boxes[0].visible, true);
  assert.equal(wire.boxes[1].visible, false);
  assert.equal(wire.boxes[2].visible, true);
  // 后端 svg.rs 固定棱序前 4 条与顶点表
  assert.deepEqual(wire.boxes[0].lines.slice(0, 4), [
    [0n, 0n, 1000n, 0n],
    [1000n, 0n, 1000n, 1000n],
    [1000n, 1000n, 0n, 1000n],
    [0n, 1000n, 0n, 0n],
  ]);
  for (const part of wire.viewBox.split(' ')) {
    assert.match(part, /^-?\d+$/);
  }
});
