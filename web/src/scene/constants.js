/**
 * F4 只读预览壳常量：版本、护栏、单位、错误码与中英双语文案。
 * 权威来源：docs/62 §3.2/§5.1/§六、docs/64 §6.2/§6.3、docs/63 §3.6、docs/65 §三/§七。
 * 只读边界：本文件只声明常量，不执行任何读写。
 */

/** 场景描述格式版本（≠1 → ERR_SCHEMA_INVALID） */
export const FORMAT_VERSION = 1;

/** 支持的场景描述 schema_version（从 1 起只追加） */
export const SUPPORTED_SCENE_SCHEMA_VERSIONS = Object.freeze([1]);

/** 支持的源 World schema_version（F5 追加 4，F6 追加 5，docs/81 C-15 / docs/84 §8.2） */
export const SUPPORTED_WORLD_SCHEMA_VERSIONS = Object.freeze([1, 2, 3, 4, 5]);

/** scene_hash 独立域串（17 字节，裸拼、无长度前缀） */
export const SCENE_DOMAIN_SEP = 'VIBELOOM_SCENE_V1';

/** 单位与定点比例常量（docs/64 §6.2，冻结值） */
export const UNITS = Object.freeze({
  length: 'mm',
  time: 'ms',
  fixed_scale: 1000,
});

/** 规模护栏（docs/64 §6.3、docs/65 §七，与后端 observe::guards 双端同阈值） */
export const GUARDS = Object.freeze({
  maxRenderItems: 4096,
  maxKeyframes: 256,
  maxCameras: 256,
  maxJsonBytes: 1048576, // 1 MiB
  maxWidth: 4096,
  maxHeight: 4096,
  maxFrames: 120,
  maxT0: 3600000,
  maxDt: 60000,
  minT: 0,
});

/** i64 范围（BigInt） */
export const I64_MIN = -(1n << 63n);
export const I64_MAX = (1n << 63n) - 1n;

/** node_id 白名单（CanonStr，docs/64 §8.2、docs/65 §3.3） */
export const CANON_STR_RE = /^[A-Za-z0-9_.:-]+$/;
export const MAX_CANON_STR_LEN = 256;

/** 哈希形态："0x" + 64 小写 hex */
export const HASH_RE = /^0x[0-9a-f]{64}$/;

/** 顶层 11 键固定声明序（docs/65 §3.1） */
export const TOP_LEVEL_KEYS = Object.freeze([
  'format_version',
  'schema_version',
  'world_schema_version',
  'source_hash',
  'scene_hash',
  'units',
  'render_items',
  'camera',
  'keyframes',
  'frame_summary',
  'render_settings',
]);

/** 只读错误码（全部复用既有码，零新增，docs/62 §5.1） */
export const CODES = Object.freeze({
  ERR_SCHEMA_INVALID: 'ERR_SCHEMA_INVALID',
  ERR_SCHEMA_VERSION_UNSUPPORTED: 'ERR_SCHEMA_VERSION_UNSUPPORTED',
  ERR_NODE_NOT_FOUND: 'ERR_NODE_NOT_FOUND',
  ERR_PARAM_TYPE: 'ERR_PARAM_TYPE',
  BUDGET_EXCEEDED: 'BUDGET_EXCEEDED',
  RESTORE_FAIL: 'RESTORE_FAIL',
  HASH_MISMATCH: 'HASH_MISMATCH',
  EVAL_ERROR: 'EVAL_ERROR',
});

/** 后端标识固定字面量（docs/64 §2.2、docs/65 §4.1） */
export const BACKENDS = Object.freeze({
  WEBGPU: 'webgpu',
  WEBGL2: 'webgl2',
  FALLBACK: 'fallback',
});

/**
 * 中英双语文案（docs/63 §3.6，确定性语气三要素，措辞诚实）。
 * 禁用「渲染引擎 / GPU 加速渲染 / 实时光栅 / 60fps / 资产导入」。
 */
export const COPY = Object.freeze({
  zh: Object.freeze({
    readonlyBadge: '只读预览 · 不写入 World',
    readonlyBadgeAria: '只读预览，不写入 World',
    readonlyShort: '🔒 只读',
    brand: '织界 ◆ 场景预览',
    selectFile: '选择 JSON 文件',
    loadUrl: '加载同源 URL',
    loading: '正在校验场景描述并探测渲染后端…',
    urlPlaceholder: '同源只读 URL（/…/*.scene.json）',
    reload: '重新选择',
    emptyTitle: '拖入或选择场景描述 JSON 以开始只读预览',
    emptySub: '由 CLI preview 导出 · 只读呈现，不修改源 World',
    noTimeline: '无时间轴（未绑定 Compositor 或空场景）· 只读预览',
    viewOnlyHint: '仅视图调整 · 不影响哈希或状态',
    viewOnlyBadge: '仅查看',
    fitView: '全览',
    zoomIn: '放大视图',
    zoomOut: '缩小视图',
    play: '播放',
    pause: '暂停',
    step: '逐帧步进',
    reset: '重置 t0',
    metadataTitle: '场景元信息',
    metadataFootnote: '本页仅展示场景描述 JSON，不接触 world.bin / events.log',
    staleMetadata: '以下元信息来自上一有效场景',
    emptySceneInfo: '场景无可见渲染项（空场景）· 只读预览，未报错',
    emptyBindingInfo: 'Compositor 未绑定有效相机或节点不存在 · 已按空真只读呈现',
    readySummary: '只读',
    noBackend: '探测中',
    backendLabels: Object.freeze({
      webgpu: 'WebGPU',
      webgl2: 'WebGL2',
      fallback: '静态回退（同源 SVG）',
    }),
    degradeWebgpuToWebgl2: 'WebGPU 不可用，已切换至 WebGL2 · 只读预览，未写入任何状态',
    degradeToFallback: '无可用 GPU，已切换至确定性静态回退（与 CLI SVG 同源）· 未写入任何状态',
    degradeLost: '渲染后端中断，已自动降级到 {backend} · 未写入任何状态',
    visibleCount: '可见 {n}/{m} 项',
    sampleReadout: '只读采样 t={t}ms',
    dismiss: '关闭提示',
    copy: '复制',
    copied: '已复制',
    errors: Object.freeze({
      ERR_SCHEMA_VERSION_UNSUPPORTED: '✖ 不支持的 schema_version，仅支持场景描述 v1 / World v1~5 · 已拒绝加载，未写入任何状态 · 请用 vloom preview 重新导出',
      ERR_SCHEMA_INVALID: '✖ 场景描述 JSON 非法：{field} · 已拒绝加载，未写入任何状态 · 保持上一有效画面或请修正后重新选择',
      BUDGET_EXCEEDED: '⚠ 场景规模超出预览上限 · 已拒绝渲染，未写入任何状态 · 请缩小场景后重新导出',
      ERR_PARAM_TYPE: '✖ 时间参数非法：t 必须为非负整数毫秒 · 保持上一有效帧，未写入任何状态 · 请输入 t ≥ 0',
      EVAL_ERROR: '✖ 相机姿态退化或求值溢出，无法采样该时刻 · 保持上一有效帧，未写入任何状态 · 请调整 t',
      HASH_MISMATCH: '✖ scene_hash 自洽校验失败，场景描述可能被篡改 · 已拒绝加载，未写入任何状态 · 请用 vloom preview 重新导出',
      RESTORE_FAIL: '✖ World 快照损坏或校验失败，无法投影场景描述 · 未写入任何状态 · 请修复快照后重新导出',
      ERR_NODE_NOT_FOUND: '✖ 引用的节点不存在 · 已拒绝加载，未写入任何状态 · 请重新导出场景描述',
    }),
    unknownCode: '✖ {code} · 只读预览，未写入任何状态',
  }),
  en: Object.freeze({
    readonlyBadge: 'Read-only preview · Does not write to World',
    readonlyBadgeAria: 'Read-only preview, does not write to World',
    readonlyShort: '🔒 Read-only',
    brand: 'VibeLoom ◆ Scene Preview',
    selectFile: 'Choose JSON file',
    loadUrl: 'Load same-origin URL',
    loading: 'Validating scene description and probing render backend…',
    urlPlaceholder: 'Same-origin read-only URL (/…/*.scene.json)',
    reload: 'Re-select',
    emptyTitle: 'Drop or choose a scene-description JSON to start read-only preview',
    emptySub: 'Exported by CLI preview · Read-only; never modifies the source World',
    noTimeline: 'No timeline (no Compositor bound or empty scene) · read-only preview',
    viewOnlyHint: 'View only · Does not affect hashes or state',
    viewOnlyBadge: 'View only',
    fitView: 'Fit view',
    zoomIn: 'Zoom in',
    zoomOut: 'Zoom out',
    play: 'Play',
    pause: 'Pause',
    step: 'Step',
    reset: 'Reset t0',
    metadataTitle: 'Scene metadata',
    metadataFootnote: 'Displays scene-description JSON only; never touches world.bin / events.log',
    staleMetadata: 'Metadata below is from the last valid scene',
    emptySceneInfo: 'No visible render items (empty scene) · read-only preview, no error',
    emptyBindingInfo: 'Compositor has no valid camera or node not found · shown as empty/truthy read-only',
    readySummary: 'read-only',
    noBackend: 'Probing',
    backendLabels: Object.freeze({
      webgpu: 'WebGPU',
      webgl2: 'WebGL2',
      fallback: 'Deterministic static fallback (same-source SVG)',
    }),
    degradeWebgpuToWebgl2: 'WebGPU unavailable; switched to WebGL2 · read-only, no state written',
    degradeToFallback: 'No GPU available; switched to deterministic static fallback (same source as CLI SVG) · no state written',
    degradeLost: 'Render backend lost; degraded automatically to {backend} · no state written',
    visibleCount: '{n}/{m} visible',
    sampleReadout: 'Read-only sampling t={t}ms',
    dismiss: 'Dismiss',
    copy: 'Copy',
    copied: 'Copied',
    errors: Object.freeze({
      ERR_SCHEMA_VERSION_UNSUPPORTED: 'Unsupported schema_version (scene v1 / World v1–5 only) · Load rejected, no state written · Re-export via vloom preview',
      ERR_SCHEMA_INVALID: 'Invalid scene-description JSON: {field} · Load rejected, no state written · Last valid view kept; fix and re-select',
      BUDGET_EXCEEDED: 'Scene exceeds preview size limit · Render rejected, no state written · Reduce scene and re-export',
      ERR_PARAM_TYPE: 'Invalid time parameter: t must be a non-negative integer in ms · Last valid frame kept, no state written · Enter t ≥ 0',
      EVAL_ERROR: 'Degenerate camera pose or evaluation overflow at this t · Last valid frame kept, no state written · Adjust t',
      HASH_MISMATCH: 'scene_hash self-consistency failed; scene description may be tampered · Load rejected, no state written · Re-export via vloom preview',
      RESTORE_FAIL: 'World snapshot corrupted or checksum failed; cannot project scene description · No state written · Repair snapshot and re-export',
      ERR_NODE_NOT_FOUND: 'Referenced node not found · Load rejected, no state written · Re-export scene description',
    }),
    unknownCode: '✖ {code} · Read-only preview, no state written',
  }),
});

/**
 * F6 新增常量（docs/82 §10.2 / docs/84 §8；F4 常量零改动）。
 * 顶层判别键按 docs/84 §8.1 A-84-14：F4 与 F6 顶层键集合天然互斥。
 */
export const SCENE_GRAPH_FORMAT_VERSION = 1;
export const SUPPORTED_SCENE_GRAPH_SCHEMA_VERSIONS = Object.freeze([1]);
/** 场景图独立哈希域串（23 字节，docs/82 §3.3 hex 5649…5631） */
export const SCENE_GRAPH_DOMAIN_SEP = 'VIBELOOM_SCENE_GRAPH_V1';
/** 顶层 14 键固定声明序（render_hints 可选，docs/83 §11.1） */
export const SCENE_GRAPH_TOP_LEVEL_KEYS = Object.freeze([
  'format_version',
  'scene_graph_schema_version',
  'world_schema_version',
  'source_hash',
  'scene_graph_hash',
  'units',
  'nodes',
  'shape2d',
  'transform',
  'material',
  'uv',
  'mesh_refs',
  'derived_meshes',
  'render_hints',
]);
export const SCENE_GRAPH_REQUIRED_TOP_KEYS = Object.freeze(
  SCENE_GRAPH_TOP_LEVEL_KEYS.filter((k) => k !== 'render_hints'),
);
/** 进 scene_graph_hash 的 12 字段（声明序 = canonical 键序，docs/82 §7.4） */
export const SCENE_GRAPH_PREIMAGE_KEYS = Object.freeze(
  SCENE_GRAPH_TOP_LEVEL_KEYS.filter((k) => k !== 'scene_graph_hash' && k !== 'render_hints'),
);
/** 顶层判别键集合（docs/84 §8.1） */
export const F4_DISCRIMINATOR_KEYS = Object.freeze(['scene_hash', 'schema_version', 'render_items']);
export const F6_DISCRIMINATOR_KEYS = Object.freeze(['scene_graph_hash', 'scene_graph_schema_version']);
/** F6 规模护栏（docs/82 §9.1，与 CLI / verify / gen_gh_f6.py 同阈值） */
export const SCENE_GRAPH_GUARDS = Object.freeze({
  maxJsonBytes: 8388608, // 8 MiB
  maxNodes: 4096,
  maxPolylinePoints: 4096,
  maxDerivedMeshes: 4096,
  maxDerivedVerticesPerMesh: 8192,
  maxDerivedFacesPerMesh: 16384,
  coordLimit: 1000000000,
  maxMilliDegree: 360000,
  maxMilliScale: 1000000,
});
/** F6 类型词表与派生标签 */
export const SCENE_GRAPH_NODE_KINDS = Object.freeze(['shape2d', 'mesh', 'transform', 'material', 'uv', 'extrude']);
export const SHAPE2D_KINDS = Object.freeze(['rect', 'circle', 'polyline', 'line']);
export const MESH_KINDS = Object.freeze(['gltf', 'obj', 'box']);
export const SOURCE_KINDS = Object.freeze(['box_mesh', 'extrude', 'asset_ref']);
export const DERIVE_TAGS = Object.freeze([101, 102, 103, 104]);

/** F6 只读提示与错误文案（docs/81 §六 EX-F6-11/12/14，docs/62 §六风格） */
export const SCENE_GRAPH_COPY = Object.freeze({
  zh: Object.freeze({
    emptySceneInfo: '当前世界无 F6 场景图节点（空场景图）· 只读预览，未报错',
    loadSummary: 'source_hash {short} · scene_graph v{sv} · 只读',
    errors: Object.freeze({
      ERR_SCHEMA_VERSION_UNSUPPORTED: '✖ 不支持的 schema_version，仅支持场景图 v1 / World v1~5 · 已拒绝加载，未写入任何状态 · 请用 vloom scene describe 重新导出',
      ERR_SCHEMA_INVALID: '✖ 场景图描述 JSON 非法：{field} · 已拒绝加载，未写入任何状态 · 保持上一有效画面或请修正后重新选择',
      BUDGET_EXCEEDED: '✖ 场景图规模超出上限：{field} · 已拒绝渲染，未写入任何状态 · 请缩小场景后重新导出',
      HASH_MISMATCH: '✖ scene_graph_hash 自洽校验失败，场景图描述可能被篡改 · 已拒绝加载，未写入任何状态 · 请用 vloom scene describe 重新导出',
      ERR_PARAM_TYPE: '✖ 场景图描述参数非法：{field} · 已拒绝加载，未写入任何状态 · 请重新导出',
      EVAL_ERROR: '✖ 场景图派生溢出或退化，无法投影 · 保持上一有效画面，未写入任何状态',
      RESTORE_FAIL: '✖ 场景图描述不可用或回退渲染失败 · 已拒绝加载，未写入任何状态',
      ERR_NODE_NOT_FOUND: '✖ 引用的节点不存在 · 已拒绝加载，未写入任何状态 · 请重新导出场景图描述',
    }),
    unknownCode: '✖ {code} · 只读预览，未写入任何状态',
  }),
  en: Object.freeze({
    emptySceneInfo: 'No F6 scene-graph nodes (empty scene graph) · read-only preview, no error',
    loadSummary: 'source_hash {short} · scene_graph v{sv} · read-only',
    errors: Object.freeze({
      ERR_SCHEMA_VERSION_UNSUPPORTED: 'Unsupported schema_version (scene graph v1 / World v1–5 only) · Load rejected, no state written · Re-export via vloom scene describe',
      ERR_SCHEMA_INVALID: 'Invalid scene-graph JSON: {field} · Load rejected, no state written · Last valid view kept; fix and re-select',
      BUDGET_EXCEEDED: 'Scene graph exceeds size limit: {field} · Render rejected, no state written · Reduce scene and re-export',
      HASH_MISMATCH: 'scene_graph_hash self-consistency failed; scene graph may be tampered · Load rejected, no state written · Re-export via vloom scene describe',
      ERR_PARAM_TYPE: 'Invalid scene-graph parameter: {field} · Load rejected, no state written · Re-export',
      EVAL_ERROR: 'Scene-graph derivation overflow or degeneracy · Last valid view kept, no state written',
      RESTORE_FAIL: 'Scene graph unavailable or fallback render failed · Load rejected, no state written',
      ERR_NODE_NOT_FOUND: 'Referenced node not found · Load rejected, no state written · Re-export scene graph',
    }),
    unknownCode: '✖ {code} · Read-only preview, no state written',
  }),
});

/** 文案缺失兜底：任何 code 无对应文案时回退到 code 本身 + 只读声明（docs/63 §3.6.4） */
export function messageForCode(code, lang = 'zh', field = '', descriptionType = 'f4') {
  const dict = descriptionType === 'f6'
    ? (SCENE_GRAPH_COPY[lang] || SCENE_GRAPH_COPY.zh)
    : (COPY[lang] || COPY.zh);
  let text = dict.errors[code] || dict.unknownCode.replace('{code}', code);
  if (field) {
    text = text.replace('{field}', field);
  }
  return text;
}
