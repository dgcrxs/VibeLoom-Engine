/**
 * F4 独立 QA 真实联调（CLI 真实世界 → preview 双产物 → Web 壳 → Chromium headless CDP）。
 * 覆盖：GH-F4-00/01/02 三源一致、CLI SVG 与 Web SVG DOM 逐元素同源（viewBox/8 顶点/12 棱/
 * frame_summary.visible/坐标映射）、时间轴双端采样、降级提示、只读与异常拦截、零污染、无 JS 错误。
 * 运行：node tests/qa/07_f4_e2e_integration.mjs
 */
import assert from 'node:assert/strict';
import { spawn, spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { copyFileSync, existsSync, mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const V = path.join(ROOT, 'target/debug/vloom');
const WEB = path.join(ROOT, 'web');
const TMP = mkdtempSync(path.join(tmpdir(), 'vloom-f4-qa-'));
const PORT = 4187;
const CDP_PORT = 9247;
const BASE = `http://127.0.0.1:${PORT}`;
const TEMP_FIXTURE = path.join(WEB, 'tests/fixtures/__qa_cli_f0.json');

let PASS = 0;
let FAIL = 0;
const eq = (name, expect, actual) => {
  const e = typeof expect === 'string' ? expect : JSON.stringify(expect);
  const a = typeof actual === 'string' ? actual : JSON.stringify(actual);
  if (e === a) { console.log(`  [PASS] ${name}`); PASS++; }
  else { console.log(`  [FAIL] ${name} (expect=${e} actual=${a})`); FAIL++; }
};
const ok = (name, cond, detail = '') => {
  if (cond) { console.log(`  [PASS] ${name}`); PASS++; }
  else { console.log(`  [FAIL] ${name}${detail ? ' ' + detail : ''}`); FAIL++; }
};
const shaFile = (p) => createHash('sha256').update(readFileSync(p)).digest('hex');
const run = (cmd, args, opts = {}) => spawnSync(cmd, args, { encoding: 'utf8', ...opts });
const jget = (txt, expr) => {
  const r = run('python3', ['-c', `import sys,json;d=json.load(sys.stdin);print(${expr})`], { input: txt });
  return r.status === 0 ? r.stdout.trim() : '';
};
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const waitFor = async (fn, timeoutMs = 10000) => {
  const end = Date.now() + timeoutMs;
  while (Date.now() < end) {
    try { const v = await fn(); if (v) return v; } catch (_) {}
    await sleep(100);
  }
  throw new Error('waitFor timeout');
};
async function cdpConnect(wsUrl, onEvent = null) {
  const ws = new WebSocket(wsUrl);
  let seq = 0;
  const pending = new Map();
  await new Promise((resolve, reject) => {
    ws.addEventListener('open', resolve, { once: true });
    ws.addEventListener('error', reject, { once: true });
  });
  ws.addEventListener('message', (ev) => {
    const msg = JSON.parse(ev.data);
    if (msg.method && onEvent) onEvent(msg);
    if (msg.id && pending.has(msg.id)) {
      const { res, rej } = pending.get(msg.id);
      pending.delete(msg.id);
      if (msg.error) rej(new Error(msg.error.message));
      else res(msg.result);
    }
  });
  return {
    send(method, params = {}) {
      return new Promise((res, rej) => {
        const id = ++seq;
        pending.set(id, { res, rej });
        ws.send(JSON.stringify({ id, method, params }));
      });
    },
    close() { ws.close(); },
  };
}
async function evalJs(cdp, expression) {
  const r = await cdp.send('Runtime.evaluate', { expression, returnByValue: true, awaitPromise: true });
  if (r.exceptionDetails) throw new Error(`${r.exceptionDetails.text}: ${JSON.stringify(r.exceptionDetails.exception)}`);
  return r.result.value;
}

// === 坐标映射独立复算（engine/vibeloom-observe/src/svg.rs:3-20） ===
const EDGES = [[0,1],[1,3],[3,2],[2,0],[4,5],[5,7],[7,6],[6,4],[0,4],[1,5],[2,6],[3,7]];
function refWireframe(scene) {
  const items = scene.render_items;
  let viewBox = '0 0 1000 1000';
  if (items.length > 0) {
    let minX = 0n, minY = 0n, maxX = 0n, maxY = 0n;
    let first = true;
    for (const it of items) {
      const a = it.aabb.map(BigInt);
      const lo = [a[0], a[1], a[2]], hi = [a[0]+a[3], a[1]+a[4], a[2]+a[5]];
      if (first) { minX = lo[0]; minY = lo[1]; maxX = hi[0]; maxY = hi[1]; first = false; }
      else { minX = minX < lo[0] ? minX : lo[0]; minY = minY < lo[1] ? minY : lo[1];
             maxX = maxX > hi[0] ? maxX : hi[0]; maxY = maxY > hi[1] ? maxY : hi[1]; }
    }
    const spanX = maxX - minX, spanY = maxY - minY;
    const padX = spanX / 10n < 1n ? 1n : spanX / 10n;
    const padY = spanY / 10n < 1n ? 1n : spanY / 10n;
    viewBox = `${minX - padX} ${minY - padY} ${spanX + 2n * padX} ${spanY + 2n * padY}`;
  }
  const visible = scene.frame_summary ? scene.frame_summary.visible : [];
  const vset = new Set(visible);
  const groups = items.map((it) => {
    const a = it.aabb.map(BigInt);
    const x = a[0], y = a[1], x1 = x + a[3], y1 = y + a[4];
    const verts = [[x,y],[x1,y],[x,y1],[x1,y1],[x,y],[x1,y],[x,y1],[x1,y1]];
    return {
      nodeId: it.node_id,
      visible: vset.has(it.node_id),
      lines: EDGES.map(([i, j]) => [verts[i][0].toString(), verts[i][1].toString(), verts[j][0].toString(), verts[j][1].toString()]),
      vertices8: verts.map((v) => `${v[0]},${v[1]}`),
    };
  });
  return { viewBox, visible, groups };
}
/** 按 engine/vibeloom-observe/src/svg.rs:100-149 独立复算完整 SVG 文本（用于真实 CLI 产物的字节级三源核对） */
function refSvgText(scene) {
  const w = refWireframe(scene);
  const vis = new Set(w.visible);
  let out = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="${w.viewBox}" `
    + `data-source-hash="${scene.source_hash}" data-scene-hash="${scene.scene_hash}" `
    + `data-render-items="${scene.render_items.length}" data-visible="${w.visible.length}" `
    + `data-fixed-scale="${scene.units.fixed_scale}">\n`;
  for (const g of w.groups) {
    const stroke = g.visible ? '#000000' : '#9ca3af';
    const width = g.visible ? 2 : 1;
    for (const [x1, y1, x2, y2] of g.lines) {
      out += `<line x1="${x1}" y1="${y1}" x2="${x2}" y2="${y2}" stroke="${stroke}" stroke-width="${width}"/>\n`;
    }
  }
  return out + '</svg>\n';
}
function parseCliSvg(text) {
  const head = text.match(/^<svg[^>]*viewBox="([^"]+)"[^>]*data-source-hash="([^"]+)"[^>]*data-scene-hash="([^"]+)"[^>]*data-render-items="(\d+)"[^>]*data-visible="(\d+)"[^>]*data-fixed-scale="(\d+)">\n/);
  assert.ok(head, 'CLI SVG 头解析失败');
  const lines = [...text.matchAll(/<line x1="(-?\d+)" y1="(-?\d+)" x2="(-?\d+)" y2="(-?\d+)" stroke="([^"]+)" stroke-width="(\d+)"\/>/g)]
    .map((m) => ({ coord: [m[1], m[2], m[3], m[4]], stroke: m[5], width: m[6] }));
  return { viewBox: head[1], sourceHash: head[2], sceneHash: head[3], renderItems: Number(head[4]),
           visible: Number(head[5]), fixedScale: Number(head[6]), lines, tail: text.endsWith('</svg>\n') && !text.endsWith('\n\n') };
}
const domSvgExpr = `(() => {
  const svg = document.querySelector('svg[data-backend="fallback"]');
  if (!svg) return null;
  return {
    viewBox: svg.getAttribute('viewBox'),
    sourceHash: svg.getAttribute('data-source-hash'),
    sceneHash: svg.getAttribute('data-scene-hash'),
    renderItems: svg.getAttribute('data-render-items'),
    visible: svg.getAttribute('data-visible'),
    fixedScale: svg.getAttribute('data-fixed-scale'),
    dataT: svg.getAttribute('data-t'),
    eye: svg.getAttribute('data-eye'),
    target: svg.getAttribute('data-target'),
    groups: Array.from(svg.querySelectorAll('g[data-node-id]')).map(g => ({
      nodeId: g.getAttribute('data-node-id'),
      visible: g.getAttribute('data-visible') === 'true',
      lines: Array.from(g.querySelectorAll('line')).map(l => [l.getAttribute('x1'), l.getAttribute('y1'), l.getAttribute('x2'), l.getAttribute('y2')]),
    })),
    allLineCount: svg.querySelectorAll('line').length,
    allLineCoords: Array.from(svg.querySelectorAll('line')).map(l =>
      [l.getAttribute('x1'), l.getAttribute('y1'), l.getAttribute('x2'), l.getAttribute('y2')]),
  };
})()`;

let serve, chrome, cdp, userData;
try {
  console.log('########## L1 真实世界构造与 CLI preview 双产物 ##########');
  const D = path.join(TMP, 'world');
  run('mkdir', ['-p', D]);
  run(V, ['--world', D, 'init', '--json']);
  const nodes = [
    'box x=0 y=0 z=0 sx=1000 sy=1000 sz=200',
    'actor radius=200 height=800 x=500 y=500 z=200',
    'goal x=300 y=300 z=200 sx=400 sy=400 sz=100 horizon=3',
    'camera x=2000 y=500 z=1200 tx=500 ty=500 tz=200 far=4000 half_span=3000',
    'keyframe t=0 x=2000 y=500 z=1200 tx=500 ty=500 tz=200',
    'keyframe t=200 x=2000 y=2400 z=1200 tx=500 ty=2400 tz=200',
    'compositor w=640 h=360 frames=3 t0=0 dt=100',
  ];
  for (const a of nodes) {
    const [type, ...kv] = a.split(' ');
    const args = ['--world', D, 'node', 'add', '--type', type];
    for (const p of kv) args.push('--params', p);
    ok(`node add ${type} → QUEUED`, jget(run(V, args).stdout, "d['code']") === 'QUEUED');
  }
  run(V, ['--world', D, 'step', '--ticks', '1']);
  for (const to of ['n5', 'n6', 'n7']) {
    ok(`link n4→${to}`, jget(run(V, ['--world', D, 'link', '--from', 'n4', '--to', to, '--input', 'camera']).stdout, "d['code']") === 'QUEUED');
  }
  run(V, ['--world', D, 'step', '--ticks', '1']);

  const bBin = shaFile(path.join(D, '.vibeloom/world.bin'));
  const bEv = shaFile(path.join(D, '.vibeloom/events.log'));
  const bHashOut = run(V, ['--world', D, 'hash']).stdout;
  const bHash = jget(bHashOut, "d['data']['hash']");
  const bTick = jget(bHashOut, "d['data']['tick']");
  const bRng = jget(bHashOut, "d['data']['rng_pos']");

  const f0 = path.join(TMP, 'f0.json'), s0 = path.join(TMP, 'f0.svg');
  const f100 = path.join(TMP, 'f100.json');
  const r0 = run(V, ['--world', D, 'preview', '--compositor', 'n7', '--at', '0', '--scene-out', f0, '--svg-out', s0]);
  const r100 = run(V, ['--world', D, 'preview', '--compositor', 'n7', '--at', '100', '--scene-out', f100]);
  ok('preview(at=0) → PREVIEW_OK / exit 0', r0.status === 0 && jget(r0.stdout, "d['code']") === 'PREVIEW_OK');
  ok('preview(at=100) → PREVIEW_OK / exit 0', r100.status === 0 && jget(r100.stdout, "d['code']") === 'PREVIEW_OK');
  const defaultRun = run(V, ['--world', D, 'preview', '--scene-out', path.join(TMP, 'fdef.json'), '--svg-out', path.join(TMP, 'fdef.svg')]);
  ok('preview 默认参数形式（任务书命令）→ PREVIEW_OK', defaultRun.status === 0 && jget(defaultRun.stdout, "d['code']") === 'PREVIEW_OK');

  const scene0 = JSON.parse(readFileSync(f0, 'utf8'));
  const scene100 = JSON.parse(readFileSync(f100, 'utf8'));
  const svg0Text = readFileSync(s0, 'utf8');
  const cliSvg = parseCliSvg(svg0Text);

  // GH-F4-00/01/02 绑定 verify 自包含 H1 场景（docs/62 §8.1），三源 = Python 独立自算 / golden 文件 / Rust verify
  const ghFile = JSON.parse(readFileSync(path.join(ROOT, 'tests/golden/gh_f4.json'), 'utf8'));
  const pyAll = run('python3', [path.join(ROOT, 'scripts/gen_gh_f4.py')]).stdout;
  const pyGet = (k) => (pyAll.match(new RegExp(`^${k} = (\\S+)`, 'm')) || [])[1] || '';
  const vOut = run(V, ['--world', D, 'verify', '--scenario', 'f4-readonly-preview']).stdout;
  eq('GH-F4-00 scene_hash 三源一致（Python == golden == verify）',
     `${pyGet('GH_F4_00_SCENE_HASH')},${ghFile.GH_F4_00_SCENE_HASH}`,
     `${ghFile.GH_F4_00_SCENE_HASH},${jget(vOut, "d['data']['expected']")}`);
  eq('GH-F4-01 scene_hash 三源一致', pyGet('GH_F4_01_SCENE_HASH'), ghFile.GH_F4_01_SCENE_HASH);
  eq('GH-F4-01 frame_hash == GH-P3-02', ghFile.GH_F4_01_FRAME_HASH, '0x67df99196c1c2a70bb527e54ac5a0a3787f4df6541fa4792df523406d8bd75ae');
  eq('GH-F4-02 SVG sha256 三源一致（Python == golden == verify）',
     `${pyGet('GH_F4_02_SVG_SHA256')},${ghFile.GH_F4_02_SVG_SHA256}`,
     `${ghFile.GH_F4_02_SVG_SHA256},${jget(vOut, "d['data']['svg_sha256']")}`);
  eq('GH-F4-01 scene_hash 与 verify 输出一致', ghFile.GH_F4_01_SCENE_HASH, jget(vOut, "d['data']['scene_hash_at_100']"));
  eq('gen_gh_f4.py --check golden PASS', 'THREE_SOURCE_CHECK=PASS',
     run('python3', [path.join(ROOT, 'scripts/gen_gh_f4.py'), '--check',
       path.join(ROOT, 'tests/golden/gh_f4_at0.scene.json'), path.join(ROOT, 'tests/golden/gh_f4_at0.scene.svg')]).stdout.trim().split(' ')[0]);
  // 真实 CLI 世界产物的 scene_hash / SVG 字节级独立复算同源（GH-F4-02 同类算法）
  eq('真实 CLI f0.svg 与 svg.rs 独立复算逐字节一致', createHash('sha256').update(refSvgText(scene0)).digest('hex'), shaFile(s0));
  eq('真实 CLI f100.frame_summary.frame_hash == frame --at 100',
     scene100.frame_summary.frame_hash,
     jget(run(V, ['--world', D, 'frame', '--compositor', 'n7', '--at', '100']).stdout, "d['data']['frame_hash']"));
  eq('source_hash == world.hash()', bHash, scene0.source_hash);
  eq('CLI SVG data-scene-hash == f.json scene_hash', scene0.scene_hash, cliSvg.sceneHash);
  eq('CLI SVG data-source-hash == f.json source_hash', scene0.source_hash, cliSvg.sourceHash);
  eq('CLI SVG 末尾恰一个 LF', true, cliSvg.tail);

  const ref = refWireframe(scene0);
  eq('viewBox 独立复算（svg.rs:3-20）== CLI SVG', ref.viewBox, cliSvg.viewBox);
  eq('frame_summary.visible 独立复算 == CLI SVG data-visible', String(ref.visible.length), String(cliSvg.visible));
  eq('render_items 数 == CLI SVG data-render-items', String(scene0.render_items.length), String(cliSvg.renderItems));
  const cliCoords = cliSvg.lines.map((l) => l.coord);
  const refCoords = ref.groups.flatMap((g) => g.lines);
  eq('8 顶点/12 棱逐元素一致（独立复算 vs CLI SVG）', JSON.stringify(refCoords), JSON.stringify(cliCoords));
  ok('12 棱描边按 visible 集合区分', cliSvg.lines.every((l, i) => {
    const g = ref.groups[Math.floor(i / 12)];
    return l.stroke === (g.visible ? '#000000' : '#9ca3af') && l.width === (g.visible ? '2' : '1');
  }));

  eq('preview 后 world.bin sha256 不变', bBin, shaFile(path.join(D, '.vibeloom/world.bin')));
  eq('preview 后 events.log sha256 不变', bEv, shaFile(path.join(D, '.vibeloom/events.log')));
  const hAfter = run(V, ['--world', D, 'hash']).stdout;
  eq('preview 后 hash/tick/rng 不变', `${bHash},${bTick},${bRng}`,
     `${jget(hAfter, "d['data']['hash']")},${jget(hAfter, "d['data']['tick']")},${jget(hAfter, "d['data']['rng_pos']")}`);

  console.log('########## L2 Web 壳 + Chromium headless 真实联调 ##########');
  userData = mkdtempSync(path.join(tmpdir(), 'vloom-f4-qa-chrome-'));
  serve = spawn(process.execPath, [path.join(WEB, 'serve.mjs'), '--port', String(PORT), '--host', '127.0.0.1'], { cwd: WEB, stdio: 'ignore' });
  chrome = spawn('chromium', ['--headless', '--no-sandbox', '--disable-gpu', '--disable-dev-shm-usage',
    `--remote-debugging-port=${CDP_PORT}`, `--user-data-dir=${userData}`, 'about:blank'], { stdio: 'ignore' });
  await waitFor(async () => (await fetch(BASE + '/')).ok);
  const wsUrl = await waitFor(async () => {
    const r = await fetch(`http://127.0.0.1:${CDP_PORT}/json/list`);
    const list = await r.json();
    const page = list.find((x) => x.type === 'page');
    return page ? page.webSocketDebuggerUrl : null;
  });
  const jsErrors = [];
  let favicon404 = 0;
  cdp = await cdpConnect(wsUrl, (m) => {
    if (m.method === 'Runtime.exceptionThrown') jsErrors.push('exceptionThrown: ' + JSON.stringify(m.params.exceptionDetails));
    if (m.method === 'Runtime.consoleAPICalled' && m.params.type === 'error') jsErrors.push('console.error: ' + JSON.stringify(m.params.args));
    if (m.method === 'Log.entryAdded' && m.params.entry.level === 'error') {
      const e = m.params.entry;
      if (/favicon\.ico/.test(e.url || '')) favicon404++;
      else jsErrors.push('log.error: ' + e.text + ' ' + (e.url || ''));
    }
  });
  await cdp.send('Runtime.enable');
  await cdp.send('Log.enable');
  await cdp.send('DOM.enable');
  await cdp.send('Page.enable');

  // 路径 A：文件选择加载真实 CLI f0.json（零触碰 web/ 目录）
  await cdp.send('Page.navigate', { url: BASE + '/' });
  await waitFor(async () => (await evalJs(cdp, 'window.__f4 && window.__f4.getSnapshot()'))?.phase === 'ready');
  const doc = await cdp.send('DOM.getDocument', { depth: -1 });
  const inputNode = await cdp.send('DOM.querySelector', { nodeId: doc.root.nodeId, selector: 'input.file-input' });
  await cdp.send('DOM.setFileInputFiles', { nodeId: inputNode.nodeId, files: [f0] });
  const snapA = await waitFor(async () => {
    const s = await evalJs(cdp, 'window.__f4.getSnapshot()');
    return s && s.sourceHash === scene0.source_hash ? s : null;
  });
  ok('文件选择加载 CLI 真实 f0.json → 首帧 ready', snapA.phase === 'ready');
  eq('Web snapshot.source_hash == CLI f.json', scene0.source_hash, snapA.sourceHash);
  eq('Web snapshot.scene_hash == CLI f.json', scene0.scene_hash, snapA.sceneHash);
  eq('Web snapshot.renderItemCount == CLI render_items', String(scene0.render_items.length), String(snapA.renderItemCount));
  eq('Web snapshot.backend == fallback（无 GPU 降级）', 'fallback', snapA.backend);
  eq('Web snapshot.degraded == true', true, snapA.degraded);
  const domA = await evalJs(cdp, domSvgExpr);
  ok('Web SVG DOM 存在（无白屏）', domA !== null);
  eq('双端 viewBox 一致（CLI vs Web DOM）', cliSvg.viewBox, domA.viewBox);
  eq('viewBox 独立复算 == Web DOM', ref.viewBox, domA.viewBox);
  eq('双端 data-source-hash 一致', cliSvg.sourceHash, domA.sourceHash);
  eq('双端 data-scene-hash 一致', cliSvg.sceneHash, domA.sceneHash);
  eq('双端 data-render-items 一致', String(cliSvg.renderItems), domA.renderItems);
  eq('双端 data-visible 一致', String(cliSvg.visible), domA.visible);
  eq('双端 data-fixed-scale 一致', String(cliSvg.fixedScale), domA.fixedScale);
  eq('双端 12 棱 × N 项线段总数一致', String(cliSvg.lines.length), String(domA.allLineCount));
  const webCoords = domA.allLineCoords;
  eq('双端 8 顶点/12 棱逐元素一致（CLI vs Web DOM 展平序）', JSON.stringify(cliCoords), JSON.stringify(webCoords));
  eq('12 棱逐元素 == svg.rs 独立复算', JSON.stringify(refCoords), JSON.stringify(webCoords));
  eq('双端 frame_summary.visible 逐项一致', JSON.stringify(ref.visible),
     JSON.stringify(domA.groups.filter((g) => g.visible).map((g) => g.nodeId)));
  eq('双端可见描边集合一致（CSS class 映射）', JSON.stringify(ref.groups.map((g) => g.visible)),
     JSON.stringify(domA.groups.map((g) => g.visible)));
  // D-F4-01 缺陷探测：svg.js:66 误把 <line> 挂到 frag 而非 group，导致 <g data-node-id> 空分组、
  // main.js:387 点选 closest('g[data-node-id]') 恒为 null → 选中高亮死功能（详见 docs/67）
  eq('[D-F4-01] <g data-node-id> 分组各含 12 棱（点选高亮前置条件）',
     JSON.stringify(ref.groups.map(() => 12)), JSON.stringify(domA.groups.map((g) => g.lines.length)));
  const webRecomputedHash = await evalJs(cdp, `(async () => {
    const h = await import('/src/scene/hash.js');
    return h.computeSceneHash(${JSON.stringify(scene0)});
  })()`);
  eq('Web computeSceneHash 独立复算 CLI f0.json scene_hash', scene0.scene_hash, webRecomputedHash);

  const meta = await evalJs(cdp, `(() => ({
    source: document.querySelector('[data-copy-field="source_hash"]')?.parentElement?.querySelector('.meta-value')?.textContent,
    scene: document.querySelector('[data-copy-field="scene_hash"]')?.parentElement?.querySelector('.meta-value')?.textContent,
    readonlyBadge: !!document.querySelector('[data-role="readonly-badge"]'),
    banner: document.querySelector('[data-role="banner"]')?.textContent || '',
    editButtons: Array.from(document.querySelectorAll('button')).filter(b => /保存|提交|添加|删除|修改|撤销|重做|编辑/.test(b.textContent)).length,
  }))()`);
  eq('元信息 source_hash 与 CLI 一致', scene0.source_hash, meta.source);
  eq('元信息 scene_hash 与 CLI 一致', scene0.scene_hash, meta.scene);
  eq('只读徽章常驻', true, meta.readonlyBadge);
  eq('DOM 无写类编辑按钮', 0, meta.editButtons);
  ok('降级提示文案可见且含静态回退/只读', /静态回退|只读/.test(meta.banner), meta.banner);

  // 时间轴采样双端一致 t=0/100/200/250
  for (const t of [0, 100, 200, 250]) {
    const cliT = path.join(TMP, `f${t}.json`);
    const rT = run(V, ['--world', D, 'preview', '--compositor', 'n7', '--at', String(t), '--scene-out', cliT]);
    const scT = JSON.parse(readFileSync(cliT, 'utf8'));
    const webT = await evalJs(cdp, `(() => {
      const inp = document.querySelector('.timeline-t-input');
      inp.value = '${t}'; inp.dispatchEvent(new Event('change', { bubbles: true }));
      const svg = document.querySelector('svg[data-backend="fallback"]');
      return {
        snapshot: window.__f4.getSnapshot(),
        visible: Array.from(svg.querySelectorAll('g[data-visible="true"]')).map(g => g.getAttribute('data-node-id')),
        viewBox: svg.getAttribute('viewBox'),
      };
    })()`);
    eq(`t=${t} 双端 frame_summary.visible 一致`, JSON.stringify(scT.frame_summary.visible), JSON.stringify(webT.visible));
    eq(`t=${t} Web snapshot.currentT`, String(t), webT.snapshot.currentT);
    eq(`t=${t} Web snapshot.sourceHash/sceneHash 不变`, `${scene0.source_hash},${scene0.scene_hash}`, `${webT.snapshot.sourceHash},${webT.snapshot.sceneHash}`);
    const refT = refWireframe(scT);
    eq(`t=${t} 双端 viewBox 一致`, refT.viewBox, webT.viewBox);
    ok(`t=${t} CLI preview exit 0`, rT.status === 0);
  }

  // t < 0 与非整数拦截
  const neg = await evalJs(cdp, `(() => {
    const inp = document.querySelector('.timeline-t-input');
    inp.value = '-1'; inp.dispatchEvent(new Event('change', { bubbles: true }));
    return { code: window.__f4.getSnapshot().lastCode, t: window.__f4.getSnapshot().currentT,
             banner: document.querySelector('[data-role="banner"]').textContent };
  })()`);
  eq('t=-1 拦截 ERR_PARAM_TYPE', 'ERR_PARAM_TYPE', neg.code);
  eq('t=-1 保持上一有效帧 t=250', '250', neg.t);
  ok('t=-1 提示含 ERR_PARAM_TYPE', neg.banner.includes('ERR_PARAM_TYPE'));

  // 非法 JSON 拦截（文件选择）
  const badJson = path.join(TMP, 'bad.json');
  const { writeFileSync } = await import('node:fs');
  writeFileSync(badJson, '{"format_version":999,"broken":');
  const doc2 = await cdp.send('DOM.getDocument', { depth: -1 });
  const inp2 = await cdp.send('DOM.querySelector', { nodeId: doc2.root.nodeId, selector: 'input.file-input' });
  await cdp.send('DOM.setFileInputFiles', { nodeId: inp2.nodeId, files: [badJson] });
  const bad = await waitFor(async () => {
    const s = await evalJs(cdp, `({ code: window.__f4.getSnapshot().lastCode, banner: document.querySelector('[data-role="banner"]')?.textContent || '' })`);
    return s && s.code === 'ERR_SCHEMA_INVALID' ? s : null;
  });
  eq('非法 JSON 拦截 ERR_SCHEMA_INVALID', 'ERR_SCHEMA_INVALID', bad.code);
  ok('非法 JSON 提示含 ERR_SCHEMA_INVALID', bad.banner.includes('ERR_SCHEMA_INVALID'));

  // 路径 B：同源 GET 加载同一 CLI f0.json（临时同源文件，finally 清理）
  copyFileSync(f0, TEMP_FIXTURE);
  await cdp.send('Page.navigate', { url: BASE + '/?scene=/tests/fixtures/__qa_cli_f0.json' });
  const snapB = await waitFor(async () => {
    const s = await evalJs(cdp, 'window.__f4 && window.__f4.getSnapshot()');
    return s && s.phase === 'ready' && s.sourceHash === scene0.source_hash ? s : null;
  });
  eq('同源 GET 加载 CLI f0.json → scene_hash 一致', scene0.scene_hash, snapB.sceneHash);
  const domB = await evalJs(cdp, domSvgExpr);
  eq('同源 GET 路径双端 viewBox 一致', cliSvg.viewBox, domB.viewBox);
  eq('同源 GET 路径双端 12 棱逐元素一致', JSON.stringify(cliCoords), JSON.stringify(domB.allLineCoords));

  // 服务端只读方法守卫
  const post = await fetch(BASE + '/', { method: 'POST', body: '{}' });
  eq('serve.mjs POST → 405 Method Not Allowed', 405, post.status);

  const allJsErrors = [...jsErrors];
  eq('无 JS 运行时错误 / console.error / CDP exceptionThrown', 0, allJsErrors.length);
  if (allJsErrors.length) console.log('   JS errors:', allJsErrors);
  console.log(`  [INFO] 浏览器默认 favicon.ico 404 次数=${favicon404}（非应用 JS 错误）`);

  console.log('');
  console.log(`==== 07 真实联调小计: PASS=${PASS} FAIL=${FAIL} ====`);
} catch (e) {
  console.error('  [FAIL] 联调脚本异常:', e);
  FAIL++;
} finally {
  try { if (cdp) cdp.close(); } catch (_) {}
  try { if (chrome) chrome.kill('SIGKILL'); } catch (_) {}
  try { if (serve) serve.kill('SIGKILL'); } catch (_) {}
  try { if (existsSync(TEMP_FIXTURE)) rmSync(TEMP_FIXTURE); } catch (_) {}
  try { if (userData) rmSync(userData, { recursive: true, force: true }); } catch (_) {}
  try { rmSync(TMP, { recursive: true, force: true }); } catch (_) {}
}
process.exit(FAIL ? 1 : 0);
