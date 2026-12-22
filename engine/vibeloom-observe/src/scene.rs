//! `SceneDescription` 纯数据与 `project_scene(&World, ...)` 只读投影（docs/65 §三）。
//!
//! 三铁律：零写状态、纯函数、确定性。只看已应用 `world.nodes/edges`，
//! 忽略 `pending_commands`；不 persist / record_event / recompute_hash / 读壁钟 / 随机。
//! 全链复用 P3 `vibeloom_video::{frame, time, binding, frustum}` 单一实现源。
use crate::{guards, hash, units::Units, FORMAT_VERSION, SCENE_SCHEMA_VERSION};
use serde::{Deserialize, Serialize};
use vibeloom_video::binding::camera_binding_of;
use vibeloom_video::frame::{export_sequence, frame_at};
use vibeloom_video::frustum::axis_of;
use vibeloom_video::time::{base_pose, keyframes_of, param_i64};
use vibeloom_world::{NodeId, NodeType, VlimoError, World, SCHEMA_VERSION_SUPPORTED};

/// 场景描述（顶层 11 键，字段声明序 = JSON 固定键序，docs/65 §3.1）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SceneDescription {
    pub format_version: u32,
    pub schema_version: u32,
    pub world_schema_version: u32,
    pub source_hash: String,
    pub scene_hash: String,
    pub units: Units,
    pub render_items: Vec<RenderItem>,
    pub camera: Option<CameraDesc>,
    pub keyframes: Vec<KeyframeDesc>,
    pub frame_summary: Option<FrameSummary>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub render_settings: Option<RenderSettings>,
}

/// 已应用 `Box` 的 AABB 整数描述符（3 子字段，docs/65 §3.3）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RenderItem {
    pub node_id: String,
    pub kind: String,
    pub aabb: [i64; 6],
}

/// 相机整数描述符（6 子字段；无效/缺失 → null，docs/65 §3.4）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CameraDesc {
    pub node_id: String,
    pub eye: [i64; 3],
    pub target: [i64; 3],
    pub far: i64,
    pub half_span: i64,
    pub axis: u32,
}

/// 关键帧整数描述符（4 子字段，docs/65 §3.5）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyframeDesc {
    pub node_id: String,
    pub t: i64,
    pub eye: [i64; 3],
    pub target: [i64; 3],
}

/// P3 帧/序列摘要（10 子字段；无 compositor → null，docs/65 §3.6）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FrameSummary {
    pub compositor: String,
    pub width: i64,
    pub height: i64,
    pub frames: u32,
    pub t0: i64,
    pub dt: i64,
    pub t: i64,
    pub visible: Vec<String>,
    pub frame_hash: String,
    pub seq_hash: String,
}

/// 外壳私有表现层设置（可选，2 子字段；不进任何哈希，docs/65 §3.7）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RenderSettings {
    pub backend_hint: String,
    pub background: [i64; 3],
}

impl Default for RenderSettings {
    fn default() -> Self {
        Self {
            backend_hint: "auto".to_string(),
            background: [0, 0, 0],
        }
    }
}

/// 唯一只读投影入口（全 `&World`，零写状态）。
/// 检查次序：schema 版本 → `t≥0` / `--at`↔compositor 组合 → bound 相机护栏 →
/// frame_summary（复用 `frame_at`/`export_sequence`）→ render_items → camera/keyframes →
/// 规模护栏 → `scene_hash`（独立域 `VIBELOOM_SCENE_V1`）。
pub fn project_scene(
    world: &World,
    compositor: Option<&NodeId>,
    t_ms: Option<i64>,
) -> Result<SceneDescription, VlimoError> {
    let world_sv = world.schema_version.value();
    if !SCHEMA_VERSION_SUPPORTED.contains(&world_sv) {
        return Err(VlimoError::SchemaVersionUnsupported);
    }
    if t_ms.map(|t| t < 0).unwrap_or(false) || (t_ms.is_some() && compositor.is_none()) {
        return Err(VlimoError::ParamType);
    }
    guards::check_bound_camera_count(world)?;

    // frame_summary 与首选相机（compositor 绑定相机优先，复用 P3 单一实现源）
    let (frame_summary, bound_camera) = match compositor {
        Some(cid) => {
            let seq = export_sequence(world, cid)?;
            let t = t_ms.unwrap_or(seq.t0);
            let frame = frame_at(world, cid, t)?;
            let summary = FrameSummary {
                compositor: cid.as_str().to_string(),
                width: seq.width,
                height: seq.height,
                frames: seq.frames,
                t0: seq.t0,
                dt: seq.dt,
                t: frame.t,
                visible: frame.visible.iter().map(|n| n.as_str().to_string()).collect(),
                frame_hash: frame.frame_hash.to_hex(),
                seq_hash: seq.seq_hash.to_hex(),
            };
            (Some(summary), Some(frame.camera))
        }
        None => (None, None),
    };

    // 已应用 Box 节点 → render_items（NodeId UTF-8 字节序升序；BTreeMap 已序，显式再保序）
    let mut render_items: Vec<RenderItem> = Vec::new();
    for (id, node) in &world.nodes {
        if node.kind != NodeType::Box {
            continue;
        }
        let p = &node.params;
        render_items.push(RenderItem {
            node_id: id.as_str().to_string(),
            kind: "box".to_string(),
            aabb: [
                param_i64(p, "x")?,
                param_i64(p, "y")?,
                param_i64(p, "z")?,
                param_i64(p, "sx")?,
                param_i64(p, "sy")?,
                param_i64(p, "sz")?,
            ],
        });
    }
    render_items.sort_by(|a, b| a.node_id.as_bytes().cmp(b.node_id.as_bytes()));

    // camera 与 keyframes（沿用 P3 keyframes_of 的 (t, NodeId 字节序) 排序）
    let camera = match bound_camera {
        Some(cid) => camera_desc_of(world, &cid)?,
        None => select_camera(world)?,
    };
    let keyframes = match camera.as_ref() {
        Some(c) => keyframes_of(world, &NodeId::new(&c.node_id))?
            .into_iter()
            .map(|k| KeyframeDesc {
                node_id: k.node_id.as_str().to_string(),
                t: k.t,
                eye: k.eye,
                target: k.target,
            })
            .collect(),
        None => Vec::new(),
    };

    let mut scene = SceneDescription {
        format_version: FORMAT_VERSION,
        schema_version: SCENE_SCHEMA_VERSION,
        world_schema_version: world_sv,
        source_hash: world.hash().to_hex(),
        scene_hash: String::new(),
        units: Units::default(),
        render_items,
        camera,
        keyframes,
        frame_summary,
        render_settings: Some(RenderSettings::default()),
    };
    guards::check_guards(&scene)?;
    scene.scene_hash = hash::scene_hash_of(&scene)?.to_hex();
    Ok(scene)
}

/// 读取相机描述符；节点缺失/类型错/参数退化（P==T）时返回 `None`（空真）。
fn camera_desc_of(world: &World, camera: &NodeId) -> Result<Option<CameraDesc>, VlimoError> {
    let Some(node) = world.nodes.get(camera) else {
        return Ok(None);
    };
    if node.kind != NodeType::Camera {
        return Ok(None);
    }
    let (eye, target) = base_pose(world, camera)?;
    let axis = match axis_of(eye, target) {
        Ok(a) => a,
        Err(VlimoError::EvalError) => return Ok(None),
        Err(e) => return Err(e),
    };
    let p = &node.params;
    Ok(Some(CameraDesc {
        node_id: camera.as_str().to_string(),
        eye,
        target,
        far: param_i64(p, "far")?,
        half_span: param_i64(p, "half_span")?,
        axis,
    }))
}

/// 无 compositor 时确定性选择相机：NodeId 字节序升序第一个「参数非退化且有有效绑定
/// （至少 1 个绑定 Keyframe 或 Compositor）」的 Camera；否则 `None`（空真）。
fn select_camera(world: &World) -> Result<Option<CameraDesc>, VlimoError> {
    for id in world.nodes.keys() {
        if world.nodes.get(id).map(|n| n.kind) != Some(NodeType::Camera) {
            continue;
        }
        let has_binding = world.nodes.values().any(|n| {
            (n.kind == NodeType::Keyframe || n.kind == NodeType::Compositor)
                && camera_binding_of(world, &n.node_id).as_ref() == Some(id)
        });
        if !has_binding {
            continue;
        }
        if let Some(desc) = camera_desc_of(world, id)? {
            return Ok(Some(desc));
        }
    }
    Ok(None)
}
