/**
 * F4 Web 壳端到端自检（Node 22 node:test + Chromium headless CDP，零外部依赖）。
 * 覆盖：自带示例首帧、无 GPU SVG 回退、元信息、只读约束、t<0 与非法场景拦截、视图状态不进哈希。
 * 运行：node --test web/tests/e2e.mjs
 */

import test from 'node:test';
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { mkdtempSync, rmSync, readFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseJsonExact } from '../src/scene/scene_graph_schema.js';

const WEB_ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const SAMPLE = JSON.parse(readFileSync(path.join(WEB_ROOT, 'tests/fixtures/sample.scene.json'), 'utf8'));
const SAMPLE_F6 = parseJsonExact(readFileSync(path.join(WEB_ROOT, 'tests/fixtures/sample.scene_graph.json'), 'utf8'));
const PORT = 4179;
const CDP_PORT = 9233;
const BASE = `http://127.0.0.1:${PORT}`;
const F6_PORT = 4180;
const F6_CDP_PORT = 9234;
const F6_BASE = `http://127.0.0.1:${F6_PORT}`;

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function waitFor(fn, timeoutMs = 8000) {
  const end = Date.now() + timeoutMs;
  while (Date.now() < end) {
    try {
      const v = await fn();
      if (v) return v;
    } catch (_) {}
    await sleep(100);
  }
  throw new Error('waitFor timeout');
}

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
    if (msg.id && pending.has(msg.id)) {
      const { res, rej } = pending.get(msg.id);
      pending.delete(msg.id);
      if (msg.error) rej(new Error(msg.error.message));
      else res(msg.result);
    } else if (!msg.id && onEvent) {
      onEvent(msg);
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
  if (r.exceptionDetails) {
    throw new Error(`${r.exceptionDetails.text}: ${JSON.stringify(r.exceptionDetails.exception)}`);
  }
  return r.result.value;
}

test('Chromium headless 无 GPU：首帧 / 降级 / 只读 / 异常拦截', async (t) => {
  const userData = mkdtempSync(path.join(tmpdir(), 'vloom-f4-'));
  const serve = spawn(process.execPath, [path.join(WEB_ROOT, 'serve.mjs'), '--port', String(PORT), '--host', '127.0.0.1'], {
    cwd: WEB_ROOT, stdio: 'ignore',
  });
  const chrome = spawn('chromium', [
    '--headless', '--no-sandbox', '--disable-gpu', '--disable-dev-shm-usage',
    `--remote-debugging-port=${CDP_PORT}`, `--user-data-dir=${userData}`, 'about:blank',
  ], { stdio: 'ignore' });

  t.after(() => {
    try { chrome.kill('SIGKILL'); } catch (_) {}
    try { serve.kill('SIGKILL'); } catch (_) {}
    try { rmSync(userData, { recursive: true, force: true }); } catch (_) {}
  });

  await waitFor(async () => (await fetch(BASE + '/')).ok);
  const version = await waitFor(async () => {
    const r = await fetch(`http://127.0.0.1:${CDP_PORT}/json/list`);
    const list = await r.json();
    const page = list.find((x) => x.type === 'page');
    return page ? page.webSocketDebuggerUrl : null;
  });
  const cdp = await cdpConnect(version);
  await cdp.send('Page.enable');
  await cdp.send('Runtime.enable');
  await cdp.send('Page.navigate', { url: BASE + '/' });

  const snap = await waitFor(async () => {
    const s = await evalJs(cdp, 'window.__f4 && window.__f4.getSnapshot()');
    return s && s.phase === 'ready' ? s : null;
  });

  // 1. 降级路径与首帧
  assert.equal(snap.backend, 'fallback');
  assert.equal(snap.degraded, true);
  assert.equal(snap.renderItemCount, SAMPLE.render_items.length);
  assert.equal(snap.sourceHash, SAMPLE.source_hash);
  assert.equal(snap.sceneHash, SAMPLE.scene_hash);
  assert.equal(snap.visibleCount, 2); // t=0 → n1, n3

  const dom = await evalJs(cdp, `(() => {
    const svg = document.querySelector('svg[data-backend="fallback"]');
    return {
      svgExists: !!svg,
      renderItems: svg && svg.getAttribute('data-render-items'),
      lineCount: svg ? svg.querySelectorAll('line').length : 0,
      readonlyBadge: !!document.querySelector('[data-role="readonly-badge"]'),
      editButtons: Array.from(document.querySelectorAll('button')).filter(b =>
        /保存|提交|添加|删除|修改|撤销|重做|编辑|AI/.test(b.textContent)).length,
      metaSource: document.querySelector('[data-copy-field="source_hash"]')?.parentElement?.querySelector('.meta-value')?.textContent,
      metaScene: document.querySelector('[data-copy-field="scene_hash"]')?.parentElement?.querySelector('.meta-value')?.textContent,
    };
  })()`);
  assert.equal(dom.svgExists, true, 'SVG 保底档必须渲染，绝不白屏');
  assert.equal(dom.renderItems, '3');
  assert.equal(dom.lineCount, 36); // 3 Box × 12 棱
  assert.equal(dom.readonlyBadge, true, '常驻只读徽章');
  assert.equal(dom.editButtons, 0, 'DOM 无写类控件');
  assert.equal(dom.metaSource, SAMPLE.source_hash);
  assert.equal(dom.metaScene, SAMPLE.scene_hash);

  // 2. t < 0 输入拦截（EX-F4-08）
  const neg = await evalJs(cdp, `(() => {
    const inp = document.querySelector('.timeline-t-input');
    inp.value = '-1';
    inp.dispatchEvent(new Event('change', { bubbles: true }));
    return {
      code: document.querySelector('[data-role="banner"]').textContent.includes('ERR_PARAM_TYPE'),
      lastCode: window.__f4.getSnapshot().lastCode,
      t: window.__f4.getSnapshot().currentT,
    };
  })()`);
  assert.equal(neg.code, true, 'P-05 应显示 ERR_PARAM_TYPE');
  assert.equal(neg.lastCode, 'ERR_PARAM_TYPE');
  assert.equal(neg.t, '0', '保持上一有效帧');

  // 3. 逐帧步进（纯函数采样，仅更新画面）
  const stepped = await evalJs(cdp, `(() => {
    document.querySelector('[data-action="step"]').click();
    return window.__f4.getSnapshot();
  })()`);
  assert.equal(stepped.currentT, '100');
  assert.equal(stepped.visibleCount, 2); // t=100 → n1, n3
  assert.equal(stepped.sourceHash, SAMPLE.source_hash);
  assert.equal(stepped.sceneHash, SAMPLE.scene_hash);

  // 4. 视图缩放不影响哈希（外壳私有状态）
  const afterZoom = await evalJs(cdp, `(() => {
    document.querySelector('[data-action="zoom-in"]').click();
    return window.__f4.getSnapshot();
  })()`);
  assert.equal(afterZoom.viewport.zoom, 1.25);
  assert.equal(afterZoom.sourceHash, SAMPLE.source_hash);
  assert.equal(afterZoom.sceneHash, SAMPLE.scene_hash);

  // 5. 非法场景描述拦截（EX-F4-04，保持安全空态）
  await cdp.send('Page.navigate', { url: BASE + '/?scene=/tests/fixtures/invalid-schema.scene.json' });
  const invalid = await waitFor(async () => {
    const s = await evalJs(cdp, `(() => {
      const txt = document.querySelector('[data-role="banner"]')?.textContent || '';
      return { code: window.__f4?.getSnapshot()?.lastCode, txt, svg: !!document.querySelector('svg[data-backend]') };
    })()`);
    return s && s.code === 'ERR_SCHEMA_INVALID' ? s : null;
  });
  assert.match(invalid.txt, /ERR_SCHEMA_INVALID/);
  assert.equal(invalid.svg, false, '非法场景描述不渲染，保持安全空态');

  cdp.close();
});

test('Chromium headless F6：场景图 SVG DOM 首帧 / 只读 / 防 XSS / F4 路径零漂移', async (t) => {
  const userData = mkdtempSync(path.join(tmpdir(), 'vloom-f6-'));
  const serve = spawn(process.execPath, [path.join(WEB_ROOT, 'serve.mjs'), '--port', String(F6_PORT), '--host', '127.0.0.1'], {
    cwd: WEB_ROOT, stdio: 'ignore',
  });
  const chrome = spawn('chromium', [
    '--headless', '--no-sandbox', '--disable-gpu', '--disable-dev-shm-usage',
    `--remote-debugging-port=${F6_CDP_PORT}`, `--user-data-dir=${userData}`, 'about:blank',
  ], { stdio: 'ignore' });

  t.after(() => {
    try { chrome.kill('SIGKILL'); } catch (_) {}
    try { serve.kill('SIGKILL'); } catch (_) {}
    try { rmSync(userData, { recursive: true, force: true }); } catch (_) {}
  });

  await waitFor(async () => (await fetch(F6_BASE + '/')).ok);
  const version = await waitFor(async () => {
    const r = await fetch(`http://127.0.0.1:${F6_CDP_PORT}/json/list`);
    const list = await r.json();
    const page = list.find((x) => x.type === 'page');
    return page ? page.webSocketDebuggerUrl : null;
  });
  const jsErrors = [];
  const cdp = await cdpConnect(version, (msg) => {
    if (msg.method === 'Runtime.exceptionThrown') jsErrors.push(msg.params.exceptionDetails.text);
  });
  await cdp.send('Page.enable');
  await cdp.send('Runtime.enable');
  await cdp.send('Page.navigate', { url: F6_BASE + '/?scene=f6' });

  const snap = await waitFor(async () => {
    const s = await evalJs(cdp, 'window.__f4 && window.__f4.getSnapshot()');
    return s && s.phase === 'ready' && s.descriptionType === 'f6' ? s : null;
  });
  assert.equal(snap.backend, 'fallback');
  assert.equal(snap.sourceHash, SAMPLE_F6.source_hash);
  assert.equal(snap.sceneGraphHash, SAMPLE_F6.scene_graph_hash);
  assert.equal(snap.nodeCount, SAMPLE_F6.nodes.length);
  assert.equal(snap.derivedMeshCount, SAMPLE_F6.derived_meshes.length);
  assert.equal(snap.elementCount, 24);
  assert.equal(SAMPLE_F6.nodes[2].params.h0, 9205060773577721459n, '夹具 i64 精度');

  // 真实 CLI 黄金场景图（含 i64 h0..h3）hash 一致即证明整条链路零精度丢失
  assert.equal(snap.sceneGraphHash, '0xca1cefd7b822acdd176c14f39b199341112fbea1d73f9019b93ad44f956d354b');

  const dom = await evalJs(cdp, `(() => {
    const svg = document.querySelector('svg[data-scene-graph-hash]');
    return {
      svgExists: !!svg,
      viewBox: svg && svg.getAttribute('viewBox'),
      fixedScale: svg && svg.getAttribute('data-fixed-scale'),
      primitiveCount: svg ? svg.children.length : 0,
      readonlyBadge: !!document.querySelector('[data-role="readonly-badge"]'),
      editButtons: Array.from(document.querySelectorAll('button')).filter(b =>
        /保存|提交|添加|删除|修改|撤销|重做|编辑|AI/.test(b.textContent)).length,
      metaScene: document.querySelector('[data-copy-field="scene_hash"]')?.parentElement?.querySelector('.meta-value')?.textContent,
      hasScriptNode: !!document.querySelector('svg script'),
      bodyText: document.body.innerText.length,
    };
  })()`);
  assert.equal(dom.svgExists, true, 'F6 SVG DOM 回退首帧必须呈现，不白屏');
  assert.equal(dom.fixedScale, '1000');
  assert.equal(dom.primitiveCount, 24);
  assert.equal(dom.readonlyBadge, true);
  assert.equal(dom.editButtons, 0, 'DOM 无写类控件');
  assert.equal(dom.metaScene, SAMPLE_F6.scene_graph_hash);
  assert.equal(dom.hasScriptNode, false);
  assert.equal(dom.bodyText > 0, true, '页面非空，不白屏');
  assert.match(dom.viewBox, /^-?\d+ -?\d+ \d+ \d+$/);

  // F6 非法描述（浮点 token）拦截，保持安全空态/上一有效画面，不白屏、无 JS 异常
  await cdp.send('Page.navigate', { url: F6_BASE + '/?scene=/tests/fixtures/f6-invalid.scene_graph.json' });
  const invalid = await waitFor(async () => {
    const s = await evalJs(cdp, `(() => ({
      code: window.__f4?.getSnapshot()?.lastCode,
      txt: document.querySelector('[data-role="banner"]')?.textContent || '',
      svg: !!document.querySelector('svg[data-scene-graph-hash]'),
    }))()`);
    return s && s.code === 'ERR_SCHEMA_INVALID' ? s : null;
  });
  assert.match(invalid.txt, /ERR_SCHEMA_INVALID/);
  assert.equal(invalid.svg, false);

  // F4 fixture 路径不受影响（同会话切回 F4 场景描述）
  await cdp.send('Page.navigate', { url: F6_BASE + '/?scene=/tests/fixtures/sample.scene.json' });
  const f4 = await waitFor(async () => {
    const s = await evalJs(cdp, 'window.__f4 && window.__f4.getSnapshot()');
    return s && s.phase === 'ready' && s.descriptionType === 'f4' ? s : null;
  });
  assert.equal(f4.sourceHash, SAMPLE.source_hash);
  assert.equal(f4.sceneHash, SAMPLE.scene_hash);
  assert.equal(f4.renderItemCount, SAMPLE.render_items.length);
  const f4Lines = await evalJs(cdp, `document.querySelectorAll('svg[data-backend="fallback"] line').length`);
  assert.equal(f4Lines, 36); // 3 Box × 12 棱，F4 零漂移
  assert.deepEqual(jsErrors, [], 'Chromium 无未捕获 JS 错误');

  cdp.close();
});
