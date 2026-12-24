/**
 * F6 Web 只读预览壳单测（Node 22 node:test，零外部依赖，docs/84 §7.3 TC-F6-W-01..06）。
 * 覆盖：14 顶层键闭合、禁浮点、canonical 规范化、scene_graph_hash 本地重算（不验 source_hash）、
 * 顶层判别键分派、护栏、SVG DOM 整数线框与防 XSS。
 * 注：fixtures/sample.scene_graph.json 的哈希为示意非黄金值（后端 golden 待联调）。
 * 运行：node --test web/tests/scene_graph.test.mjs
 */

import test from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

import {
  CODES,
  SCENE_GRAPH_DOMAIN_SEP,
  SCENE_GRAPH_GUARDS,
  SCENE_GRAPH_TOP_LEVEL_KEYS,
  SCENE_GRAPH_PREIMAGE_KEYS,
} from '../src/scene/constants.js';
import {
  canonicalJson,
  canonicalSceneGraphJson,
  computeSceneGraphHash,
  detectDescriptionType,
  parseJsonExact,
  validateSceneGraphText,
} from '../src/scene/scene_graph_schema.js';
import { computeSceneGraphWireframe, renderSceneGraphWireframe } from '../src/scene/scene_graph_wireframe.js';

const DIR = path.dirname(fileURLToPath(import.meta.url));
const F6_TEXT = readFileSync(path.join(DIR, 'fixtures/sample.scene_graph.json'), 'utf8');
const F4_TEXT = readFileSync(path.join(DIR, 'fixtures/sample.scene.json'), 'utf8');
const F6 = parseJsonExact(F6_TEXT);

/** 重新序列化 canonical 并补算 scene_graph_hash（用于构造「除被测特征外全合法」的负例） */
function rehash(obj) {
  const copy = structuredClone(obj);
  copy.scene_graph_hash = '';
  copy.scene_graph_hash = computeSceneGraphHash(copy);
  return canonicalSceneGraphJson(copy) + '\n';
}

/** 极简 DOM 桩，仅暴露 createElementNS / appendChild / replaceChildren */
function createDomStub() {
  const makeEl = (tag) => ({
    tagName: tag,
    attrs: Object.create(null),
    children: [],
    setAttribute(k, v) { this.attrs[k] = String(v); },
    getAttribute(k) { return Object.prototype.hasOwnProperty.call(this.attrs, k) ? this.attrs[k] : null; },
    appendChild(child) { this.children.push(child); return child; },
    replaceChildren(...nodes) { this.children = nodes; },
  });
  return {
    createElementNS: (_ns, tag) => makeEl(tag),
    host: makeEl('div'),
  };
}

test('F6 样例合法：14 顶层键、冻结、canonical 逐字节、scene_graph_hash 重算一致（示意非黄金值）', () => {
  assert.equal(SCENE_GRAPH_DOMAIN_SEP, 'VIBELOOM_SCENE_GRAPH_V1');
  assert.equal(Buffer.from(SCENE_GRAPH_DOMAIN_SEP).length, 23);
  assert.equal(Buffer.from(SCENE_GRAPH_DOMAIN_SEP, 'utf8').toString('hex'), '564942454c4f4f4d5f5343454e455f47524150485f5631');
  assert.equal(SCENE_GRAPH_TOP_LEVEL_KEYS.length, 14);
  assert.equal(SCENE_GRAPH_PREIMAGE_KEYS.length, 12);
  const v = validateSceneGraphText(F6_TEXT);
  assert.equal(v.ok, true, `${v.code} ${v.field}`);
  assert.deepEqual(Object.keys(v.sceneGraph), SCENE_GRAPH_TOP_LEVEL_KEYS);
  assert.equal(Object.isFrozen(v.sceneGraph), true);
  assert.equal(canonicalSceneGraphJson(v.sceneGraph) + '\n', F6_TEXT);
  assert.equal(computeSceneGraphHash(v.sceneGraph), F6.scene_graph_hash);
  // 独立 Node crypto 复算，交叉验证纯 JS SHA-256 与域串/LeU32 前缀
  const pre = {};
  for (const k of SCENE_GRAPH_PREIMAGE_KEYS) pre[k] = v.sceneGraph[k];
  const expected = '0x' + createHash('sha256').update(Buffer.concat([
    Buffer.from('VIBELOOM_SCENE_GRAPH_V1'),
    Buffer.from([1, 0, 0, 0]),
    Buffer.from(canonicalJson(pre), 'utf8'),
  ])).digest('hex');
  assert.equal(expected, F6.scene_graph_hash);
});

test('DEF-F6-01：真实 CLI 产出的 i64 AssetRef h0..h3 精确承载，零精度丢失，hash 与 CLI 一致', () => {
  const v = validateSceneGraphText(F6_TEXT);
  assert.equal(v.ok, true, `${v.code} ${v.field}`);
  const sg = v.sceneGraph;
  const h0 = 9205060773577721459n;
  const h1 = -4215767038325158175n;
  const h2 = -4751299288142316067n;
  const h3 = 2898699797620362005n;
  assert.equal(typeof sg.nodes[2].params.h0, 'bigint');
  assert.equal(sg.nodes[2].params.h0, h0);
  assert.equal(sg.nodes[2].params.h1, h1);
  assert.equal(sg.nodes[2].params.h2, h2);
  assert.equal(sg.nodes[2].params.h3, h3);
  assert.equal(sg.nodes[4].params.h0, 6551781105158545445n);
  assert.deepEqual(
    [sg.derived_meshes[2].params.h0, sg.derived_meshes[2].params.h1,
      sg.derived_meshes[2].params.h2, sg.derived_meshes[2].params.h3],
    [h0, h1, h2, h3],
  );
  // 原生 JSON.parse 会精度丢失，证明必须用 parseJsonExact
  assert.notEqual(JSON.parse(F6_TEXT).nodes[2].params.h0, h0);
  assert.equal(computeSceneGraphHash(sg), '0xca1cefd7b822acdd176c14f39b199341112fbea1d73f9019b93ad44f956d354b');
  assert.equal(canonicalSceneGraphJson(sg) + '\n', F6_TEXT);
});

test('A-84-06：Web 仅重算 scene_graph_hash，不验 source_hash == world.hash()（仅展示）', () => {
  const copy = structuredClone(F6);
  copy.source_hash = '0x' + '9'.repeat(64);
  const v = validateSceneGraphText(rehash(copy));
  assert.equal(v.ok, true, `${v.code} ${v.field}`);
  assert.equal(v.sceneGraph.source_hash, copy.source_hash);
});

test('顶层判别键分派：F6 / F4 / 两者皆无或皆有 → null', () => {
  assert.equal(detectDescriptionType(F6), 'f6');
  assert.equal(detectDescriptionType(JSON.parse(F4_TEXT)), 'f4');
  assert.equal(detectDescriptionType({}), null);
  assert.equal(detectDescriptionType({ ...F6, scene_hash: F6.scene_graph_hash, schema_version: 1 }), null);
  assert.equal(detectDescriptionType({ format_version: 1 }), null);
  assert.equal(detectDescriptionType(null), null);
});

test('禁浮点 token / 未知字段 / 浮点字面量 / 重复键 / 键重排 / 缩进 → ERR_SCHEMA_INVALID', () => {
  const cases = [
    F6_TEXT.replace('"fixed_scale":1000', '"fixed_scale":1000.0'),
    F6_TEXT.replace('"units":{', '"unexpected":1,"units":{'),
    F6_TEXT.replace('"format_version":1', '"format_version":1e0'),
    F6_TEXT.replace('"format_version":1,', '"format_version":1,"format_version":1,'),
    JSON.stringify(F6, (_k, v) => (typeof v === 'bigint' ? v.toString() : v), 2) + '\n',
    F6_TEXT.replace('\n', '\r\n'),
    F6_TEXT.replace('"units":{"length":"mm","time":"ms","fixed_scale":1000}',
      '"units":{"time":"ms","length":"mm","fixed_scale":1000}'),
  ];
  for (const text of cases) {
    const r = validateSceneGraphText(text);
    assert.equal(r.code, CODES.ERR_SCHEMA_INVALID, `应拒绝：${text.slice(0, 80)}`);
  }
});

test('原型污染 / 脚本注入字符 / 未知嵌套字段被拦截且不白屏', () => {
  const proto = F6_TEXT.replace('"units":{', '"__proto__":{"polluted":true},"units":{');
  assert.equal(validateSceneGraphText(proto).code, CODES.ERR_SCHEMA_INVALID);

  const xss = structuredClone(F6);
  xss.nodes[0].node_id = '<script>alert(1)</script>';
  const r1 = validateSceneGraphText(rehash(xss));
  assert.equal(r1.code, CODES.ERR_SCHEMA_INVALID);
  assert.equal(r1.field.includes('node_id'), true);

  const extraNested = structuredClone(F6);
  extraNested.shape2d[0].data.evil = '<img src=x onerror=alert(1)>';
  const r2 = validateSceneGraphText(rehash(extraNested));
  assert.equal(r2.code, CODES.ERR_SCHEMA_INVALID);
});

test('版本越界与 scene_graph_hash 篡改（HASH_MISMATCH）、护栏超限（BUDGET_EXCEEDED）', () => {
  const badSg = structuredClone(F6);
  badSg.scene_graph_schema_version = 2;
  assert.equal(validateSceneGraphText(rehash(badSg)).code, CODES.ERR_SCHEMA_VERSION_UNSUPPORTED);
  const badWorld = structuredClone(F6);
  badWorld.world_schema_version = 6;
  assert.equal(validateSceneGraphText(rehash(badWorld)).code, CODES.ERR_SCHEMA_VERSION_UNSUPPORTED);
  const tampered = structuredClone(F6);
  tampered.scene_graph_hash = '0x' + '0'.repeat(64);
  assert.equal(validateSceneGraphText(canonicalSceneGraphJson(tampered) + '\n').code, CODES.HASH_MISMATCH);
  assert.equal(validateSceneGraphText('x'.repeat(SCENE_GRAPH_GUARDS.maxJsonBytes + 1)).code, CODES.BUDGET_EXCEEDED);
});

test('SVG DOM 整数线框：2D 四图元 + 3D faces→棱去重，确定性 viewBox', () => {
  const v = validateSceneGraphText(F6_TEXT);
  const wire = computeSceneGraphWireframe(v.sceneGraph);
  // 真实 CLI 样例：rect 4 line + box_mesh 10 棱 + extrude 10 棱 + asset_ref 0 = 24
  assert.equal(wire.elementCount, 24);
  assert.equal(wire.empty, false);
  const tags = wire.primitives.reduce((acc, p) => { acc[p.tag] = (acc[p.tag] || 0) + 1; return acc; }, {});
  assert.deepEqual(tags, { line: 24 });
  for (const part of wire.viewBox.split(' ')) assert.match(part, /^-?\d+$/);
  // 同输入两次计算逐元素一致
  assert.deepEqual(computeSceneGraphWireframe(v.sceneGraph), wire);
});

test('SVG DOM 渲染：属性白名单、createElementNS、无 innerHTML/eval、恶意 node_id 不产生脚本节点', () => {
  const v = validateSceneGraphText(F6_TEXT);
  const dom = createDomStub();
  globalThis.document = dom;
  try {
    const evilGraph = structuredClone(v.sceneGraph);
    const payload = '<script>alert(1)</script>';
    for (const key of ['nodes', 'shape2d', 'transform', 'material', 'uv', 'mesh_refs', 'derived_meshes']) {
      for (const item of evilGraph[key] || []) item.node_id = payload;
    }
    evilGraph.shape2d[0].data = { ...evilGraph.shape2d[0].data, href: 'javascript:alert(1)' };
    const svg = renderSceneGraphWireframe(evilGraph, dom.host);
    assert.equal(svg.tagName, 'svg');
    assert.equal(dom.host.children[0], svg);
    assert.equal(svg.getAttribute('data-scene-graph-hash'), F6.scene_graph_hash);
    assert.equal(svg.getAttribute('data-source-hash'), F6.source_hash);
    assert.equal(svg.children.length, 24);
    for (const child of svg.children) {
      assert.equal(child.getAttribute('data-node-id'), null, '非法 node_id 不得写入 data-*');
      for (const k of Object.keys(child.attrs)) {
        assert.doesNotMatch(k, /^(href|onclick|onerror|innerHTML|style)$/i);
      }
    }
  } finally {
    delete globalThis.document;
  }
  const src = readFileSync(path.join(DIR, '../src/scene/scene_graph_wireframe.js'), 'utf8');
  const codeLines = src.split('\n').filter((l) => !/^\s*(\*|\/\/)/.test(l)).join('\n');
  assert.doesNotMatch(codeLines, /innerHTML|outerHTML|\beval\s*\(/);
});
