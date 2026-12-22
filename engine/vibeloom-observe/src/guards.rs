//! 规模护栏常量与检查（docs/64 §6.3 / docs/65 §七，7 项）。
//!
//! 风格对齐 P3：`frames ≤ 120`、`w,h ≤ 4096`、预算 `256/10000`。
//! 任一超限 → `BUDGET_EXCEEDED`（disc 6，exit 3）或 `ERR_PARAM_TYPE`，状态零变更。
use crate::scene::SceneDescription;
use std::collections::BTreeSet;
use vibeloom_video::binding::camera_binding_of;
use vibeloom_world::{NodeId, NodeType, VlimoError, World};

pub const MAX_RENDER_ITEMS: usize = 4096;
pub const MAX_KEYFRAMES: usize = 256;
pub const MAX_CAMERAS: usize = 256;
pub const MAX_SCENE_JSON_BYTES: usize = 1_048_576;
pub const MAX_SVG_LINES: usize = MAX_RENDER_ITEMS * 12;
pub const MIN_DIM: i64 = 1;
pub const MAX_DIM: i64 = 4096;
pub const MIN_FRAMES: u32 = 1;
pub const MAX_FRAMES: u32 = 120;

/// 投影后、序列化前护栏检查（1/2/5/6/7 项）。
pub fn check_guards(scene: &SceneDescription) -> Result<(), VlimoError> {
    if scene.render_items.len() > MAX_RENDER_ITEMS || scene.keyframes.len() > MAX_KEYFRAMES {
        return Err(VlimoError::BudgetExceeded);
    }
    if let Some(f) = scene.frame_summary.as_ref() {
        if !(MIN_DIM..=MAX_DIM).contains(&f.width)
            || !(MIN_DIM..=MAX_DIM).contains(&f.height)
            || !(MIN_FRAMES..=MAX_FRAMES).contains(&f.frames)
            || f.t < 0
        {
            return Err(VlimoError::ParamType);
        }
    }
    Ok(())
}

/// 序列化后 JSON 字节护栏（第 4 项，≤ 1 MiB）。
pub fn check_json_size(bytes: &[u8]) -> Result<(), VlimoError> {
    if bytes.len() > MAX_SCENE_JSON_BYTES {
        return Err(VlimoError::BudgetExceeded);
    }
    Ok(())
}

/// bound 相机枚举护栏（第 3 项，≤ 256）：统计被 Keyframe/Compositor 有效绑定的相机数。
pub fn check_bound_camera_count(world: &World) -> Result<(), VlimoError> {
    let mut cameras: BTreeSet<NodeId> = BTreeSet::new();
    for (id, node) in &world.nodes {
        if node.kind == NodeType::Keyframe || node.kind == NodeType::Compositor {
            if let Some(cam) = camera_binding_of(world, id) {
                cameras.insert(cam);
            }
        }
    }
    if cameras.len() > MAX_CAMERAS {
        return Err(VlimoError::BudgetExceeded);
    }
    Ok(())
}
