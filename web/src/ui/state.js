/**
 * 外壳私有内存态（docs/63 §3.7.4 / INV-F4-01/03/04）。
 * viewport / selectedNodeId / currentT / playing / backend / degraded 全部仅内存，
 * 不进逻辑哈希、不进 scene_hash、不落盘、不回写 World、不回写场景描述 JSON。
 */

export function createShellState(lang = 'zh') {
  return {
    lang,
    phase: 'unloaded', // unloaded | loading | ready | invalid
    scene: null,       // 冻结的 SceneDescription，永不修改
    meta: null,        // P-04 元信息（加载失败时保留上一有效场景并标 stale）
    staleMeta: false,
    backend: 'fallback',
    degraded: false,
    lastCode: null,
    banner: null,      // { level, code, message, dismissible }
    currentT: 0n,      // BigInt，非负整数 ms
    playing: false,
    visible: [],
    visibleSet: new Set(),
    viewport: { panX: 0, panY: 0, zoom: 1 },
    selectedNodeId: null,
  };
}
