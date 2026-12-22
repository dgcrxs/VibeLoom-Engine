/**
 * SceneDescription 只读内存模型（外壳私有内存态，不落盘、不回写、不进逻辑哈希）。
 * 白名单字段经 schema.js 校验后拷贝到此，再深度冻结，防止时间轴播放修改场景描述对象。
 */

/** 深度冻结只读场景描述 */
export function freezeScene(scene) {
  if (scene === null || typeof scene !== 'object') return scene;
  if (Array.isArray(scene)) {
    for (let i = 0; i < scene.length; i++) freezeScene(scene[i]);
  } else {
    for (const key of Object.keys(scene)) freezeScene(scene[key]);
  }
  return Object.freeze(scene);
}

/** 获取 P-04 元信息只读展示值 */
export function getSceneMeta(scene) {
  if (!scene) return null;
  return Object.freeze({
    sourceHash: scene.source_hash,
    sceneHash: scene.scene_hash,
    worldSchemaVersion: scene.world_schema_version,
    schemaVersion: scene.schema_version,
    renderItemCount: scene.render_items.length,
    cameraCount: scene.camera === null ? 0 : 1,
    keyframeCount: scene.keyframes.length,
    frameSummaryT: scene.frame_summary === null ? null : scene.frame_summary.t,
  });
}

/** 场景是否具备时间轴（frame_summary 非空或存在关键帧） */
export function hasTimeline(scene) {
  if (!scene) return false;
  return scene.frame_summary !== null || scene.keyframes.length > 0;
}

/** 时间轴范围与步长（整数 ms，外壳只读推导，不修改场景） */
export function timelineRange(scene) {
  if (!scene || !hasTimeline(scene)) {
    return { t0: 0, tMax: 0, dt: 1, available: false };
  }
  const fs = scene.frame_summary;
  let t0 = fs === null ? 0 : fs.t0;
  let tMax = fs === null ? 0 : fs.t0 + (fs.frames - 1) * fs.dt;
  const kfs = scene.keyframes;
  if (kfs.length > 0) {
    const firstT = kfs[0].t;
    const lastT = kfs[kfs.length - 1].t;
    t0 = Math.min(t0, firstT);
    tMax = Math.max(tMax, lastT);
  }
  const dt = fs === null ? 1 : fs.dt;
  return {
    t0,
    tMax: Math.max(t0, tMax),
    dt: dt > 0 ? dt : 1,
    available: true,
  };
}
