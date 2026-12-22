/**
 * F4 只读组件装配（docs/63 §3.5 的 11 个只读组件，原生 DOM + CSS 令牌）。
 * 只读边界：写类控件（保存/提交/增删改节点/撤销重做/AI 确认）**不渲染到 DOM**（非置灰）。
 * 所有用户提供文本均用 textContent 写入，禁止 innerHTML / outerHTML / insertAdjacentHTML。
 */

import { COPY } from '../scene/constants.js';
import { isSameOriginHttpAvailable } from '../loader.js';

/** 创建 DOM 元素（文本一律 textContent） */
function el(tag, attrs = {}, text = '') {
  const node = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs)) {
    if (v === undefined || v === null) continue;
    node.setAttribute(k, String(v));
  }
  if (text !== '') node.textContent = String(text);
  return node;
}

function statusDot(status = 'pending') {
  return el('span', { class: `status-dot ${status}`, 'aria-hidden': 'true' });
}

function metaRow(label, value, copyable = false, copyLabel = '') {
  const item = el('div', { class: 'meta-item' });
  item.appendChild(el('span', { class: 'meta-label' }, label));
  const row = el('div', { class: 'meta-value-row' });
  const val = el('span', { class: 'meta-value', 'data-meta-value': value || '' }, value || '—');
  row.appendChild(val);
  let copyBtn = null;
  if (copyable) {
    copyBtn = el('button', {
      type: 'button', class: 'btn btn-sm copy-btn', 'data-copy-field': copyLabel,
      'aria-label': `${copyLabel}`,
    }, '⧉');
    row.appendChild(copyBtn);
  }
  item.appendChild(row);
  return { item, val, copyBtn };
}

/**
 * 装配单页五区块并挂载到 root。
 * @returns {object} refs 供 main.js 绑定事件与更新
 */
export function mountShell(root, lang = 'zh') {
  const c = COPY[lang] || COPY.zh;
  root.replaceChildren();

  // ========== TopBar ==========
  const topbar = el('header', { class: 'topbar' });

  const readonlyBadge = el('div', {
    class: 'readonly-badge', 'data-role': 'readonly-badge',
    'aria-label': c.readonlyBadgeAria, role: 'note', tabindex: '0',
  });
  readonlyBadge.appendChild(el('span', { class: 'icon', 'aria-hidden': 'true' }, '🔒'));
  readonlyBadge.appendChild(el('span', {}, c.readonlyBadge));
  topbar.appendChild(readonlyBadge);

  const brand = el('div', { class: 'brand' });
  brand.appendChild(el('span', { class: 'brand-mark', 'aria-hidden': 'true' }, '◆'));
  brand.appendChild(el('span', {}, c.brand));
  topbar.appendChild(brand);

  // P-01 SceneLoadBar
  const loadBar = el('div', { class: 'scene-load-bar', 'data-region': 'P-01' });
  const fileInput = el('input', {
    type: 'file', accept: '.json,application/json', class: 'file-input', tabindex: '-1',
    'aria-label': c.selectFile,
  });
  const selectFileBtn = el('button', { type: 'button', class: 'btn', 'data-action': 'select-file' }, `📄 ${c.selectFile}`);
  const urlInput = el('input', {
    type: 'text', class: 'url-input', placeholder: c.urlPlaceholder,
    'aria-label': c.urlPlaceholder, spellcheck: 'false',
  });
  const loadUrlBtn = el('button', { type: 'button', class: 'btn btn-primary', 'data-action': 'load-url' }, c.loadUrl);
  const reloadBtn = el('button', { type: 'button', class: 'btn', 'data-action': 'reload', hidden: 'hidden' }, c.reload);
  const loadSummary = el('span', { class: 'load-summary', hidden: 'hidden' });

  loadBar.append(fileInput, selectFileBtn);
  if (isSameOriginHttpAvailable()) {
    loadBar.append(urlInput, loadUrlBtn);
  }
  loadBar.append(reloadBtn, loadSummary);
  topbar.appendChild(loadBar);

  // BackendBadge（复用 StatusDot）
  const backendBadge = el('div', {
    class: 'backend-badge', 'data-backend': 'fallback', 'data-role': 'backend-badge',
    'aria-label': c.backendLabels.fallback,
  });
  const backendDot = statusDot('warn');
  const backendLabel = el('span', {}, c.noBackend);
  backendBadge.append(backendDot, backendLabel);
  topbar.appendChild(backendBadge);
  root.appendChild(topbar);

  // ========== MainStage ==========
  const mainStage = el('main', { class: 'main-stage' });

  // P-02 ViewportStage
  const viewportStage = el('section', {
    class: 'viewport-stage', 'data-region': 'P-02', 'aria-label': 'Viewport / 视口',
  });
  const canvasHost = el('div', { class: 'viewport-canvas-host', 'data-role': 'canvas-host' });
  viewportStage.appendChild(canvasHost);

  const overlay = el('div', { class: 'viewport-overlay' });
  const emptyState = el('div', { class: 'empty-state', role: 'status', 'data-role': 'empty-state' });
  emptyState.appendChild(el('div', { class: 'empty-icon', 'aria-hidden': 'true' }, '◇'));
  const emptyTitle = el('div', { class: 'empty-title' }, c.emptyTitle);
  const emptySub = el('div', { class: 'empty-sub' }, c.emptySub);
  emptyState.append(emptyTitle, emptySub);
  const loadingIndicator = el('div', { class: 'loading-indicator', hidden: 'hidden', role: 'status' });
  loadingIndicator.appendChild(el('span', { class: 'loading-spinner', 'aria-hidden': 'true' }));
  loadingIndicator.appendChild(el('span', {}, c.loading));
  overlay.append(emptyState, loadingIndicator);
  viewportStage.appendChild(overlay);

  // P-05 Banner（叠加于视口顶部，不占位）
  const banner = el('div', { class: 'banner', 'data-level': 'info', role: 'status',
    'aria-live': 'polite', hidden: 'hidden', 'data-role': 'banner' });
  const bannerIcon = el('span', { class: 'banner-icon', 'aria-hidden': 'true' }, 'ⓘ');
  const bannerBody = el('div', { class: 'banner-body' });
  const bannerCode = el('span', { class: 'banner-code' });
  const bannerText = el('span', { 'data-role': 'banner-text' });
  bannerBody.append(bannerCode, bannerText);
  const bannerClose = el('button', { type: 'button', class: 'banner-close', 'aria-label': c.dismiss }, '×');
  banner.append(bannerIcon, bannerBody, bannerClose);
  viewportStage.appendChild(banner);

  // 视图浮层（外壳私有，仅视图）
  const viewControls = el('div', { class: 'view-controls', hidden: 'hidden', 'data-region': 'view-controls' });
  const zoomOutBtn = el('button', { type: 'button', class: 'btn btn-sm', 'data-action': 'zoom-out',
    'aria-label': c.zoomOut, title: c.zoomOut }, '⊖');
  const zoomLabel = el('span', { class: 'view-zoom-label', 'aria-live': 'polite' }, '100%');
  const zoomInBtn = el('button', { type: 'button', class: 'btn btn-sm', 'data-action': 'zoom-in',
    'aria-label': c.zoomIn, title: c.zoomIn }, '⊕');
  const fitBtn = el('button', { type: 'button', class: 'btn btn-sm', 'data-action': 'fit-view' }, c.fitView);
  const viewHint = el('span', { class: 'view-hint' }, c.viewOnlyHint);
  viewControls.append(zoomOutBtn, zoomLabel, zoomInBtn, fitBtn, viewHint);
  viewportStage.appendChild(viewControls);
  mainStage.appendChild(viewportStage);

  // P-04 MetadataPanel（纯展示 + 复制，无编辑控件）
  const metadataPanel = el('aside', { class: 'metadata-panel', 'data-region': 'P-04' });
  const panelTitle = el('div', { class: 'panel-title' });
  panelTitle.appendChild(el('span', {}, c.metadataTitle));
  panelTitle.appendChild(el('span', { class: 'readonly-badge' }, c.readySummary));
  metadataPanel.appendChild(panelTitle);

  const staleNote = el('div', { class: 'meta-value stale-note', hidden: 'hidden' }, c.staleMetadata);
  metadataPanel.appendChild(staleNote);

  const metaList = el('dl', { class: 'meta-list' });
  const mSource = metaRow('source_hash', null, true, 'source_hash');
  const mScene = metaRow('scene_hash', null, true, 'scene_hash');
  const mWorldSv = metaRow('world_schema_version', null, false);
  const mRenderItems = metaRow('render_items', null, false);
  const mCamKf = metaRow('camera / keyframes', null, false);
  const mBackend = metaRow('backend', null, false);
  for (const m of [mSource, mScene, mWorldSv, mRenderItems, mCamKf, mBackend]) {
    metaList.appendChild(m.item);
  }
  metadataPanel.appendChild(metaList);
  metadataPanel.appendChild(el('div', { class: 'metadata-footnote' }, c.metadataFootnote));
  mainStage.appendChild(metadataPanel);
  root.appendChild(mainStage);

  // ========== P-03 TimelineBar ==========
  const timelineBar = el('section', {
    class: 'timeline-bar', 'data-region': 'P-03', 'data-available': 'false',
  });
  const timelineControls = el('div', { class: 'timeline-controls' });
  const playBtn = el('button', { type: 'button', class: 'btn', 'data-action': 'play', 'aria-label': c.play }, `▶ ${c.play}`);
  const stepBtn = el('button', { type: 'button', class: 'btn', 'data-action': 'step', 'aria-label': c.step }, `⏭ ${c.step}`);
  const resetBtn = el('button', { type: 'button', class: 'btn', 'data-action': 'reset', 'aria-label': c.reset }, `⏮ ${c.reset}`);
  timelineControls.append(playBtn, stepBtn, resetBtn);
  timelineBar.appendChild(timelineControls);

  const trackWrap = el('div', { class: 'timeline-track-wrap' });
  const timelineSlider = el('input', {
    type: 'range', class: 'timeline-slider', min: '0', max: '0', step: '1', value: '0',
    'aria-label': 't (ms)',
  });
  const tInput = el('input', {
    type: 'text', inputmode: 'numeric', class: 'timeline-t-input', value: '0',
    'aria-label': 't in ms (non-negative integer)',
  });
  trackWrap.append(timelineSlider, tInput);
  timelineBar.appendChild(trackWrap);

  const readout = el('div', { class: 'timeline-readout' });
  const tReadout = el('span', { 'data-role': 't-readout' }, 't=0ms');
  const visibleChip = el('span', { class: 'visible-chip', 'data-role': 'visible-chip' }, '可见 0/0 项');
  readout.append(tReadout, visibleChip);
  timelineBar.appendChild(readout);

  const noTimelineNote = el('span', { class: 'no-timeline-note', hidden: 'hidden' }, c.noTimeline);
  timelineBar.appendChild(noTimelineNote);
  root.appendChild(timelineBar);

  // ========== StatusBar（P-05 静默态常驻） ==========
  const statusBar = el('footer', { class: 'status-bar', role: 'status', 'aria-live': 'polite', 'data-role': 'status-bar' });
  root.appendChild(statusBar);

  return {
    root, readonlyBadge, brand, fileInput, selectFileBtn, urlInput, loadUrlBtn, reloadBtn, loadSummary,
    backendBadge, backendDot, backendLabel,
    viewportStage, canvasHost, emptyState, emptyTitle, emptySub, loadingIndicator,
    banner, bannerIcon, bannerCode, bannerText, bannerClose,
    viewControls, zoomInBtn, zoomOutBtn, fitBtn, zoomLabel, viewHint,
    metadataPanel, staleNote, meta: { mSource, mScene, mWorldSv, mRenderItems, mCamKf, mBackend },
    timelineBar, playBtn, stepBtn, resetBtn, timelineSlider, tInput, tReadout, visibleChip, noTimelineNote,
    statusBar,
    copy: c,
  };
}
