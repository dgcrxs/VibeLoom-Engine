/**
 * VibeLoom / 织界 · F4 Web 只读预览壳引导（web/ 单页五区块）。
 * 只读铁律：无节点/边增删改、无命令提交、无撤销重做、无 AI 确认；
 * 写控件不渲染到 DOM；视图缩放/平移/选中/当前 t/后端均外壳私有内存态，不进哈希、不回写 World。
 * 顶层错误边界保证任何环境不白屏（docs/63 §3.7.2）。
 */

import { BACKENDS, CODES, COPY, SCENE_GRAPH_COPY, messageForCode } from './scene/constants.js';
import { validateSceneText } from './scene/schema.js';
import { detectDescriptionType, parseJsonExact, sceneGraphMessageForCode, validateSceneGraphText } from './scene/scene_graph_schema.js';
import { renderSceneGraphWireframe } from './scene/scene_graph_wireframe.js';
import { getSceneMeta, hasTimeline, timelineRange } from './scene/scene.js';
import { sampleFrame, validateT } from './scene/sampler.js';
import { isSameOriginHttpAvailable, loadFromFile, loadFromSameOriginUrl } from './loader.js';
import { RendererChain, buildFrame } from './render/backend.js';
import { createShellState } from './ui/state.js';
import { mountShell } from './ui/components.js';

const DEFAULT_SCENE_URL = './tests/fixtures/sample.scene.json';
const F6_SAMPLE_URL = './tests/fixtures/sample.scene_graph.json';

function bootstrap() {
  const root = document.getElementById('app');
  if (!root) return;

  const params = new URLSearchParams(location.search);
  const lang = params.get('lang') === 'en' ? 'en' : 'zh';
  const c = COPY[lang] || COPY.zh;
  const state = createShellState(lang);
  const refs = mountShell(root, lang);
  let renderer = null;
  let playTimer = null;
  let dragStart = null;
  let lastRenderedFrame = null;
  let descriptionType = 'f4'; // f4 | f6，仅外壳私有分派态
  let f6ElementCount = 0;

  // hidden 属性存在即隐藏（与值无关），显示必须 removeAttribute
  function setHidden(node, hidden) {
    if (hidden) node.setAttribute('hidden', 'hidden');
    else node.removeAttribute('hidden');
  }

  // ---------- 只读状态与提示 ----------
  function showBanner({ level = 'info', code = null, message = '', dismissible = false }) {
    if (!message) {
      refs.banner.setAttribute('hidden', 'hidden');
      state.banner = null;
      return;
    }
    state.banner = { level, code, message, dismissible };
    refs.banner.setAttribute('data-level', level);
    refs.banner.setAttribute('role', level === 'error' ? 'alert' : 'status');
    refs.banner.setAttribute('aria-live', level === 'error' ? 'assertive' : 'polite');
    refs.bannerIcon.textContent = level === 'error' ? '✖' : (level === 'warning' ? '⚠' : 'ⓘ');
    refs.bannerCode.textContent = code ? `${code} ` : '';
    refs.bannerText.textContent = message; // textContent，防 XSS
    setHidden(refs.bannerClose, !dismissible);
    refs.banner.removeAttribute('hidden');
  }

  function showCodeError(code, field = '') {
    state.lastCode = code;
    showBanner({
      level: 'error',
      code,
      message: descriptionType === 'f6'
        ? sceneGraphMessageForCode(code, lang, field)
        : messageForCode(code, lang, field),
      dismissible: false,
    });
    updateStatusBar();
  }

  function updateBackendBadge() {
    const name = state.backend;
    const label = c.backendLabels[name] || name;
    refs.backendBadge.setAttribute('data-backend', name);
    refs.backendBadge.setAttribute('aria-label', label);
    refs.backendLabel.textContent = label;
    refs.backendDot.className = 'status-dot ' + (
      name === BACKENDS.WEBGPU ? 'success' : (name === BACKENDS.WEBGL2 ? 'info' : 'warn')
    );
    refs.meta.mBackend.val.textContent = label;
  }

  function updateStatusBar() {
    const parts = descriptionType === 'f6'
      ? [
        `${c.backendLabels[state.backend] || state.backend}`,
        c.visibleCount.replace('{n}', String(f6ElementCount))
          .replace('{m}', String(f6ElementCount)),
        c.readonlyShort,
      ]
      : [
        `${c.backendLabels[state.backend] || state.backend}`,
        `t ${state.currentT.toString()}ms`,
        c.visibleCount.replace('{n}', String(state.visible.length))
          .replace('{m}', String(state.scene ? state.scene.render_items.length : 0)),
        c.readonlyShort,
      ];
    if (state.lastCode) parts.push(`code: ${state.lastCode}`);
    else parts.push('code: —');
    refs.statusBar.replaceChildren();
    parts.forEach((p, i) => {
      if (i > 0) refs.statusBar.appendChild(document.createTextNode(' · '));
      const span = document.createElement('span');
      if (state.lastCode && p === `code: ${state.lastCode}`) span.className = 'status-code-error';
      span.textContent = p;
      refs.statusBar.appendChild(span);
    });
  }

  function updateMetadata() {
    const m = state.meta;
    const labels = descriptionType === 'f6'
      ? { count: 'nodes / elements', extra: 'shape2d / derived' }
      : { count: 'render_items', extra: 'camera / keyframes' };
    refs.meta.mRenderItems.item.querySelector('.meta-label').textContent = labels.count;
    refs.meta.mCamKf.item.querySelector('.meta-label').textContent = labels.extra;
    if (!m) {
      refs.meta.mSource.val.textContent = '—';
      refs.meta.mScene.val.textContent = '—';
      refs.meta.mWorldSv.val.textContent = '—';
      refs.meta.mRenderItems.val.textContent = '—';
      refs.meta.mCamKf.val.textContent = '—';
      refs.meta.mBackend.val.textContent = c.backendLabels[state.backend];
      return;
    }
    setHidden(refs.staleNote, !state.staleMeta);
    refs.meta.mSource.val.textContent = m.sourceHash;
    refs.meta.mScene.val.textContent = m.sceneHash;
    refs.meta.mWorldSv.val.textContent = String(m.worldSchemaVersion);
    refs.meta.mRenderItems.val.textContent = descriptionType === 'f6'
      ? `${m.nodeCount} / ${f6ElementCount}`
      : String(m.renderItemCount);
    refs.meta.mCamKf.val.textContent = descriptionType === 'f6'
      ? `${m.shape2dCount} / ${m.derivedMeshCount}`
      : `${m.cameraCount} / ${m.keyframeCount}`;
    refs.meta.mBackend.val.textContent = c.backendLabels[state.backend] || state.backend;
    refs.meta.mSource.val.setAttribute('data-meta-value', m.sourceHash);
    refs.meta.mScene.val.setAttribute('data-meta-value', m.sceneHash);
  }

  function updateLoadSummary() {
    const ready = state.scene !== null;
    setHidden(refs.loadSummary, !ready);
    setHidden(refs.reloadBtn, !ready);
    if (ready) {
      const short = state.scene.source_hash.slice(0, 10) + '…';
      if (descriptionType === 'f6') {
        const sc = SCENE_GRAPH_COPY[lang] || SCENE_GRAPH_COPY.zh;
        refs.loadSummary.textContent = sc.loadSummary
          .replace('{short}', short)
          .replace('{sv}', String(state.scene.scene_graph_schema_version));
      } else {
        refs.loadSummary.textContent = `source_hash ${short} · schema v${state.scene.schema_version} · ${c.readySummary}`;
      }
    } else {
      refs.loadSummary.textContent = '';
    }
  }

  function updateTimelineControls() {
    if (descriptionType === 'f6') {
      refs.timelineBar.setAttribute('data-available', 'false');
      setHidden(refs.noTimelineNote, true);
      setHidden(refs.viewControls, state.scene === null);
      return;
    }
    const available = state.scene !== null && hasTimeline(state.scene);
    const range = timelineRange(state.scene);
    refs.timelineBar.setAttribute('data-available', available ? 'true' : 'false');
    setHidden(refs.noTimelineNote, available);
    refs.timelineSlider.min = String(range.t0);
    refs.timelineSlider.max = String(range.tMax);
    refs.timelineSlider.step = String(range.dt);
    refs.timelineSlider.value = state.currentT.toString();
    refs.playBtn.textContent = state.playing ? `⏸ ${c.pause}` : `▶ ${c.play}`;
    refs.tReadout.textContent = c.sampleReadout.replace('{t}', state.currentT.toString());
    refs.visibleChip.textContent = c.visibleCount
      .replace('{n}', String(state.visible.length))
      .replace('{m}', String(state.scene ? state.scene.render_items.length : 0));
    setHidden(refs.viewControls, state.scene === null);
  }

  function applyViewportTransform() {
    const { zoom, panX, panY } = state.viewport;
    refs.canvasHost.style.transform = `translate(${panX}px, ${panY}px) scale(${zoom})`;
    refs.zoomLabel.textContent = `${Math.round(zoom * 100)}%`;
  }

  // ---------- 渲染当前帧（纯函数采样，仅更新画面） ----------
  function renderCurrentFrame({ keepBanner = false } = {}) {
    if (!state.scene || !renderer) return;
    const sampled = sampleFrame(state.scene, state.currentT);
    if (!sampled.ok) {
      // EX-F4-10：保持上一有效帧，提示 EVAL_ERROR，不崩溃
      showCodeError(sampled.code);
      return;
    }
    // 与 CLI SVG 同源：t == frame_summary.t 时直接采用 frame_summary.visible（NodeId 字节序升序）
    const fs = state.scene.frame_summary;
    if (fs !== null && state.currentT === BigInt(fs.t)) {
      state.visible = [...fs.visible];
      state.visibleSet = new Set(fs.visible);
    } else {
      state.visible = sampled.visible;
      state.visibleSet = sampled.visibleSet;
    }
    const frame = buildFrame(state.scene, state.currentT, state.visibleSet, state.selectedNodeId);
    lastRenderedFrame = frame;
    const svg = renderer.render(state.scene, state.currentT, refs.canvasHost, frame);
    // SVG DOM 回退档：点击渲染项仅查看 node_id（外壳私有选中高亮）
    if (svg && svg.tagName.toLowerCase() === 'svg') {
      svg.setAttribute('data-eye', sampled.eye ? sampled.eye.map(String).join(',') : '');
      svg.setAttribute('data-target', sampled.target ? sampled.target.map(String).join(',') : '');
    }
    applyViewportTransform();
    updateTimelineControls();
    updateStatusBar();
    if (!keepBanner && state.banner && state.banner.level === 'error' && !state.lastCode) {
      showBanner({});
    }
  }

  // ---------- 加载流程（顶层判别键分派 F4 / F6，docs/84 §8.1） ----------
  async function handleLoadResult(loadRes) {
    if (!loadRes.ok) {
      refs.loadingIndicator.setAttribute('hidden', 'hidden');
      showCodeError(loadRes.code, loadRes.field);
      return;
    }
    let parsed;
    try {
      parsed = parseJsonExact(loadRes.text);
    } catch (_) {
      refs.loadingIndicator.setAttribute('hidden', 'hidden');
      showCodeError(CODES.ERR_SCHEMA_INVALID, 'json');
      return;
    }
    const kind = detectDescriptionType(parsed);
    if (kind === 'f6') {
      handleF6SceneGraph(loadRes.text);
    } else if (kind === 'f4') {
      handleF4Scene(loadRes.text);
    } else {
      // 两者皆无或皆有 → 拒绝加载，保持上一有效画面或安全空态，不白屏
      refs.loadingIndicator.setAttribute('hidden', 'hidden');
      showCodeError(CODES.ERR_SCHEMA_INVALID, 'description_type');
    }
  }

  function handleF6SceneGraph(rawText) {
    const validated = validateSceneGraphText(rawText);
    if (!validated.ok) {
      refs.loadingIndicator.setAttribute('hidden', 'hidden');
      showCodeError(validated.code, validated.field);
      return;
    }
    stopPlay();
    descriptionType = 'f6';
    const sg = validated.sceneGraph;
    f6ElementCount = 0;
    state.scene = sg;
    state.meta = Object.freeze({
      sourceHash: sg.source_hash,
      sceneHash: sg.scene_graph_hash,
      worldSchemaVersion: sg.world_schema_version,
      nodeCount: sg.nodes.length,
      shape2dCount: sg.shape2d.length,
      derivedMeshCount: sg.derived_meshes.length,
    });
    state.staleMeta = false;
    state.phase = 'ready';
    state.selectedNodeId = null;
    state.viewport = { panX: 0, panY: 0, zoom: 1 };
    state.lastCode = null;
    state.currentT = 0n;
    state.visible = [];
    state.visibleSet = new Set();
    state.backend = BACKENDS.FALLBACK;
    state.degraded = false;

    refs.emptyState.setAttribute('hidden', 'hidden');
    refs.loadingIndicator.removeAttribute('hidden');
    setHidden(refs.viewControls, false);
    updateBackendBadge();

    try {
      const svg = renderSceneGraphWireframe(sg, refs.canvasHost, {
        selectedNodeId: state.selectedNodeId,
      });
      if (!svg) throw new Error('svg-dom-fallback unavailable');
      f6ElementCount = svg.children.length;
      applyViewportTransform();
      showBanner({});
      updateLoadSummary();
      updateMetadata();
      updateTimelineControls();
      updateStatusBar();
      const sc = SCENE_GRAPH_COPY[lang] || SCENE_GRAPH_COPY.zh;
      if (sg.nodes.length === 0 && !state.banner) {
        showBanner({ level: 'info', code: null, message: sc.emptySceneInfo, dismissible: true });
      }
    } catch (_) {
      refs.loadingIndicator.setAttribute('hidden', 'hidden');
      showCodeError(CODES.EVAL_ERROR, 'svg-dom-fallback');
    } finally {
      refs.loadingIndicator.setAttribute('hidden', 'hidden');
    }
  }

  async function handleF4Scene(rawText) {
    descriptionType = 'f4';
    const validated = validateSceneText(rawText);
    if (!validated.ok) {
      // 失败即零副作用：保持上一有效画面或安全空态
      refs.loadingIndicator.setAttribute('hidden', 'hidden');
      showCodeError(validated.code, validated.field);
      return;
    }

    stopPlay();
    state.scene = validated.scene;
    state.meta = getSceneMeta(state.scene);
    state.staleMeta = false;
    state.phase = 'ready';
    state.selectedNodeId = null;
    state.viewport = { panX: 0, panY: 0, zoom: 1 };
    state.lastCode = null;

    const range = timelineRange(state.scene);
    const initialT = state.scene.frame_summary !== null
      ? BigInt(state.scene.frame_summary.t)
      : BigInt(range.t0);
    state.currentT = initialT >= 0n ? initialT : 0n;

    refs.emptyState.setAttribute('hidden', 'hidden');
    refs.loadingIndicator.removeAttribute('hidden');
    refs.viewControls.setAttribute('hidden', 'hidden');

    try {
      if (!renderer) {
        renderer = new RendererChain({
          lang,
          onDegrade: (info) => {
            state.backend = info.backend;
            state.degraded = true;
            updateBackendBadge();
            showBanner({ level: info.level, code: info.code, message: info.message, dismissible: true });
            renderCurrentFrame({ keepBanner: true });
          },
        });
        const backend = await renderer.probe();
        state.backend = backend;
        state.degraded = renderer.degraded;
        if (renderer.lastNotice) {
          showBanner({ level: 'warning', code: null, message: renderer.lastNotice, dismissible: true });
        } else {
          showBanner({});
        }
      } else {
        showBanner({});
      }
      state.backend = renderer.active.name;
      updateBackendBadge();
      updateLoadSummary();
      updateMetadata();
      renderCurrentFrame({ keepBanner: true });

      // EX-F4-12 空场景提示（info 级，不报错）
      if (state.scene.render_items.length === 0 && (!state.banner || state.banner.level !== 'warning')) {
        showBanner({ level: 'info', code: null, message: c.emptySceneInfo, dismissible: true });
      }
      // EX-F4-09 空真绑定提示
      if ((state.scene.frame_summary === null || state.scene.camera === null) &&
          state.scene.render_items.length > 0 && !state.banner) {
        showBanner({ level: 'info', code: null, message: c.emptyBindingInfo, dismissible: true });
      }
    } catch (err) {
      // 顶层兜底：能力探测/渲染异常也不白屏
      state.backend = BACKENDS.FALLBACK;
      updateBackendBadge();
      refs.loadingIndicator.setAttribute('hidden', 'hidden');
      showBanner({
        level: 'error', code: CODES.EVAL_ERROR,
        message: messageForCode(CODES.EVAL_ERROR, lang), dismissible: false,
      });
    } finally {
      refs.loadingIndicator.setAttribute('hidden', 'hidden');
    }
  }

  // ---------- 时间轴播放 ----------
  function stopPlay() {
    state.playing = false;
    if (playTimer !== null) {
      clearInterval(playTimer);
      playTimer = null;
    }
    refs.playBtn.textContent = `▶ ${c.play}`;
  }

  function seekFromInput(raw) {
    const trimmed = String(raw).trim();
    // 严格非负整数文本（拒绝 "-1"、"1.5"、"abc"、""、"1e3"）
    if (!/^\d+$/.test(trimmed)) {
      showCodeError(CODES.ERR_PARAM_TYPE, 't');
      return;
    }
    const check = validateT(Number(trimmed));
    if (!check.ok) {
      showCodeError(check.code, 't');
      return;
    }
    state.currentT = check.t;
    state.lastCode = null;
    showBanner({});
    renderCurrentFrame();
  }

  function togglePlay() {
    if (descriptionType === 'f6') return;
    if (!state.scene || !hasTimeline(state.scene)) return;
    if (state.playing) {
      stopPlay();
      return;
    }
    const range = timelineRange(state.scene);
    if (state.currentT >= BigInt(range.tMax)) state.currentT = BigInt(range.t0);
    state.playing = true;
    refs.playBtn.textContent = `⏸ ${c.pause}`;
    // 仅外壳播放调度（整 ms 推进，纯函数采样），不写状态、不提交命令
    playTimer = setInterval(() => {
      if (!state.scene) return stopPlay();
      const next = state.currentT + BigInt(range.dt);
      if (next > BigInt(range.tMax)) {
        state.currentT = BigInt(range.tMax);
        renderCurrentFrame();
        stopPlay();
        return;
      }
      state.currentT = next;
      renderCurrentFrame();
    }, 140);
  }

  // ---------- 事件绑定 ----------
  refs.selectFileBtn.addEventListener('click', () => refs.fileInput.click());
  refs.fileInput.addEventListener('change', async () => {
    const file = refs.fileInput.files && refs.fileInput.files[0];
    if (!file) return;
    refs.loadingIndicator.removeAttribute('hidden');
    const res = await loadFromFile(file);
    await handleLoadResult(res);
  });

  refs.loadUrlBtn.addEventListener('click', async () => {
    const val = refs.urlInput.value.trim();
    if (!val) {
      showCodeError(CODES.ERR_PARAM_TYPE, 'url');
      return;
    }
    refs.loadingIndicator.removeAttribute('hidden');
    const res = await loadFromSameOriginUrl(val);
    await handleLoadResult(res);
  });

  refs.urlInput.addEventListener('keydown', (ev) => {
    if (ev.key === 'Enter') refs.loadUrlBtn.click();
  });

  refs.reloadBtn.addEventListener('click', () => refs.fileInput.click());
  refs.bannerClose.addEventListener('click', () => showBanner({}));

  // 拖放场景描述 JSON 到视口
  refs.viewportStage.addEventListener('dragover', (ev) => ev.preventDefault());
  refs.viewportStage.addEventListener('drop', async (ev) => {
    ev.preventDefault();
    const file = ev.dataTransfer && ev.dataTransfer.files && ev.dataTransfer.files[0];
    if (!file) return;
    refs.loadingIndicator.removeAttribute('hidden');
    const res = await loadFromFile(file);
    await handleLoadResult(res);
  });

  // 视图浮层（外壳私有，仅视图；不进哈希、不回写）
  refs.zoomInBtn.addEventListener('click', () => {
    state.viewport.zoom = Math.min(4, state.viewport.zoom + 0.25);
    applyViewportTransform();
  });
  refs.zoomOutBtn.addEventListener('click', () => {
    state.viewport.zoom = Math.max(0.25, state.viewport.zoom - 0.25);
    applyViewportTransform();
  });
  refs.fitBtn.addEventListener('click', () => {
    state.viewport = { panX: 0, panY: 0, zoom: 1 };
    applyViewportTransform();
    if (lastRenderedFrame) renderCurrentFrame({ keepBanner: true });
  });
  refs.canvasHost.addEventListener('pointerdown', (ev) => {
    if (descriptionType === 'f6') {
      const picked = ev.target.closest && ev.target.closest('[data-node-id]');
      if (picked) {
        state.selectedNodeId = picked.getAttribute('data-node-id');
        if (state.scene) {
          const svg = renderSceneGraphWireframe(state.scene, refs.canvasHost, {
            selectedNodeId: state.selectedNodeId,
          });
          if (svg) f6ElementCount = svg.children.length;
        }
        applyViewportTransform();
        updateStatusBar();
        return;
      }
    } else if (ev.target.closest && ev.target.closest('line')) {
      const g = ev.target.closest('g[data-node-id]');
      if (g) {
        state.selectedNodeId = g.getAttribute('data-node-id');
        renderCurrentFrame({ keepBanner: true });
        return;
      }
    }
    dragStart = { x: ev.clientX, y: ev.clientY, panX: state.viewport.panX, panY: state.viewport.panY };
    refs.viewportStage.style.cursor = 'grabbing';
  });
  window.addEventListener('pointermove', (ev) => {
    if (!dragStart) return;
    state.viewport.panX = dragStart.panX + (ev.clientX - dragStart.x);
    state.viewport.panY = dragStart.panY + (ev.clientY - dragStart.y);
    applyViewportTransform();
  });
  window.addEventListener('pointerup', () => {
    if (dragStart) {
      dragStart = null;
      refs.viewportStage.style.cursor = 'default';
    }
  });

  // 时间轴控件
  refs.playBtn.addEventListener('click', togglePlay);
  refs.stepBtn.addEventListener('click', () => {
    if (!state.scene || !hasTimeline(state.scene)) return;
    const range = timelineRange(state.scene);
    const next = state.currentT + BigInt(range.dt);
    if (next > BigInt(range.tMax)) return;
    state.currentT = next;
    seekFromInput(state.currentT.toString());
  });
  refs.resetBtn.addEventListener('click', () => {
    if (!state.scene) return;
    stopPlay();
    const range = timelineRange(state.scene);
    seekFromInput(String(range.t0));
  });
  refs.timelineSlider.addEventListener('input', () => seekFromInput(refs.timelineSlider.value));
  refs.tInput.addEventListener('change', () => seekFromInput(refs.tInput.value));
  refs.tInput.addEventListener('keydown', (ev) => {
    if (ev.key === 'Enter') seekFromInput(refs.tInput.value);
  });

  // 复制哈希（唯一输出动作，不写源）
  for (const btn of [refs.meta.mSource.copyBtn, refs.meta.mScene.copyBtn]) {
    btn.addEventListener('click', async () => {
      const field = btn.getAttribute('data-copy-field');
      const value = field === 'source_hash' ? state.meta?.sourceHash : state.meta?.sceneHash;
      if (!value || !navigator.clipboard) return;
      try {
        await navigator.clipboard.writeText(value);
        btn.textContent = '✓';
        setTimeout(() => { btn.textContent = '⧉'; }, 900);
      } catch (_) {
        // 无剪贴板权限时静默忽略，不写状态
      }
    });
  }

  // 键盘：Space 播放/暂停（焦点不在输入框时）
  window.addEventListener('keydown', (ev) => {
    if (ev.code !== 'Space') return;
    const tag = (document.activeElement && document.activeElement.tagName || '').toLowerCase();
    if (tag === 'input' || tag === 'textarea' || tag === 'button') return;
    ev.preventDefault();
    togglePlay();
  });

  // 只读诊断快照（供 headless 自检；不提供任何写接口）
  window.__f4 = Object.freeze({
    getSnapshot: () => Object.freeze({
      phase: state.phase,
      backend: state.backend,
      degraded: state.degraded,
      lastCode: state.lastCode,
      currentT: state.currentT.toString(),
      visibleCount: state.visible.length,
      renderItemCount: descriptionType === 'f4' && state.scene ? state.scene.render_items.length : 0,
      sourceHash: state.scene ? state.scene.source_hash : null,
      sceneHash: descriptionType === 'f6' && state.scene
        ? state.scene.scene_graph_hash
        : (state.scene ? state.scene.scene_hash : null),
      descriptionType,
      sceneGraphHash: descriptionType === 'f6' && state.scene ? state.scene.scene_graph_hash : null,
      nodeCount: descriptionType === 'f6' && state.scene ? state.scene.nodes.length : 0,
      derivedMeshCount: descriptionType === 'f6' && state.scene ? state.scene.derived_meshes.length : 0,
      elementCount: descriptionType === 'f6' ? f6ElementCount : 0,
      viewport: Object.freeze({ ...state.viewport }),
    }),
  });

  // ---------- 首屏自动加载自带示例（同源只读 GET；?scene=f6 加载 F6 样例，不新增控件） ----------
  const sceneParam = params.get('scene');
  const initialUrl = sceneParam === 'f6' ? F6_SAMPLE_URL : (sceneParam || DEFAULT_SCENE_URL);
  updateBackendBadge();
  updateMetadata();
  updateLoadSummary();
  updateTimelineControls();
  updateStatusBar();
  if (isSameOriginHttpAvailable()) {
    refs.loadingIndicator.removeAttribute('hidden');
    loadFromSameOriginUrl(initialUrl).then(handleLoadResult).catch((err) => {
      refs.loadingIndicator.setAttribute('hidden', 'hidden');
      showCodeError(CODES.RESTORE_FAIL, String(err));
    });
  }
}

try {
  bootstrap();
} catch (err) {
  // 顶层错误边界：即使装配异常也呈现深色空底 + 可读提示，绝不白屏
  const root = document.getElementById('app');
  if (root) {
    root.textContent = '';
    const box = document.createElement('div');
    box.setAttribute('role', 'alert');
    box.style.cssText = 'padding:24px;color:var(--color-text);background:var(--color-canvas);font-family:var(--font-ui);';
    box.textContent = `✖ ${CODES.RESTORE_FAIL} · 只读预览初始化失败，未写入任何状态`;
    root.appendChild(box);
  }
}
