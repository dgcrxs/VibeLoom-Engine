//! P3 跨域不变量 SQ-05~08（纯函数、只读、`&World`；docs/51 §四 / docs/54 §三）。
//!
//! 判定与 `detail` 词表一次写死（顺序/优先级 = docs/54 §3.2 A-54-01）：
//! | 规则 | detail（优先级） |
//! |---|---|
//! | `camera_clear` | ① `degenerate_pose:<camera_id>` ② `eye_inside:<camera_id>:<box_id>` ③ `target_inside:<camera_id>:<box_id>` |
//! | `camera_track_clear` | ① `degenerate_pose:<t>` ② `eye_inside:<t>:<box_id>` |
//! | `keyframe_monotonic` | ① `invalid_binding:<kf_id>` ② `non_monotonic:<camera_id>:<kf_id>` |
//! | `view_target_framed` | ① `invalid_binding:<comp_id>` ② `overflow` ③ `degenerate_pose:<comp_id>:<i>` ④ `target_out_of_view:<comp_id>:<i>` |
//!
//! 本结构与 `vibeloom_game::CheckOutcome` 同形但**各自独立**（B = video 不依赖 game，docs/53 A-53-02）。
use crate::binding::camera_binding_of;
use crate::frustum::{axis_of, in_view};
use crate::time::{keyframes_of, param_i64, pose_at};
use std::collections::BTreeSet;
use vibeloom_geom::Aabb;
use vibeloom_world::{Node, NodeId, NodeType, VlimoError, World};

/// 与 `vibeloom_game::CheckOutcome` 同形（字段同名同类型）；由 contract 适配。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckOutcome {
    pub passed: bool,
    pub detail: Option<String>,
}

fn pass() -> CheckOutcome {
    CheckOutcome { passed: true, detail: None }
}

fn fail(detail: String) -> CheckOutcome {
    CheckOutcome { passed: false, detail: Some(detail) }
}

/// `Box` 的整数 AABB（`i128`，`min=(x,y,z)` / `max=(x+sx,y+sy,z+sz)`）；参数残缺（不可达）→ `None`。
fn box_aabb(node: &Node) -> Option<Aabb> {
    let p = &node.params;
    let x = param_i64(p, "x").ok()?;
    let y = param_i64(p, "y").ok()?;
    let z = param_i64(p, "z").ok()?;
    let sx = param_i64(p, "sx").ok()?;
    let sy = param_i64(p, "sy").ok()?;
    let sz = param_i64(p, "sz").ok()?;
    Some(Aabb::from_box(
        x as i128, y as i128, z as i128, sx as i128, sy as i128, sz as i128,
    ))
}

/// 点 `p` 是否严格落在任一 `Box` 内部（`Box` 按 `NodeId` 字节序，返回首个命中）。
fn first_box_containing(world: &World, p: [i128; 3]) -> Option<NodeId> {
    for (bid, b) in &world.nodes {
        if b.kind != NodeType::Box {
            continue;
        }
        if let Some(aabb) = box_aabb(b) {
            if aabb.contains_point_open(p[0], p[1], p[2]) {
                return Some(bid.clone());
            }
        }
    }
    None
}

/// SQ-05 `camera_clear`：每个 `Camera`（`NodeId` 字节序）base pose 非退化，且眼点与注视点
/// **不严格落在**任一 `Box` 内部（开区间，面/棱/角贴合允许）。0 个 Camera → PASS（空真）。
pub fn camera_clear(world: &World) -> CheckOutcome {
    for (cam_id, cam) in &world.nodes {
        if cam.kind != NodeType::Camera {
            continue;
        }
        let Ok((eye, target)) = crate::time::base_pose(world, cam_id) else {
            // 参数残缺（已应用节点不可达）→ 姿态无定义，按退化处理
            return fail(format!("degenerate_pose:{}", cam_id.as_str()));
        };
        if axis_of(eye, target).is_err() {
            return fail(format!("degenerate_pose:{}", cam_id.as_str()));
        }
        let e = [eye[0] as i128, eye[1] as i128, eye[2] as i128];
        if let Some(bid) = first_box_containing(world, e) {
            return fail(format!("eye_inside:{}:{}", cam_id.as_str(), bid.as_str()));
        }
        let t = [target[0] as i128, target[1] as i128, target[2] as i128];
        if let Some(bid) = first_box_containing(world, t) {
            return fail(format!("target_inside:{}:{}", cam_id.as_str(), bid.as_str()));
        }
    }
    pass()
}

/// SQ-06 `camera_track_clear`：对每台有 ≥1 条有效关键帧的相机，在**采样时刻集合**
/// （有效 `Keyframe.t` ∪ 该相机被有效绑定的全部 `Compositor` 的帧时刻 `t0+i·dt`，升序去重）
/// 上取 `pose(C,t)`，要求眼点不严格落在任一 `Box` 内部且姿态非退化。
/// 0 个 Keyframe → PASS（空真）。**局限**：只在采样时刻判定，不保证相邻采样之间的连续轨迹。
pub fn camera_track_clear(world: &World) -> CheckOutcome {
    for (cam_id, cam) in &world.nodes {
        if cam.kind != NodeType::Camera {
            continue;
        }
        let Ok(kfs) = keyframes_of(world, cam_id) else {
            continue;
        };
        if kfs.is_empty() {
            continue;
        }
        let mut times: BTreeSet<i64> = kfs.iter().map(|k| k.t).collect();
        // 该相机被有效绑定的所有 Compositor 的全部帧时刻（t_i 溢出不可达 → 跳过该合成器）
        for (cid, cnode) in &world.nodes {
            if cnode.kind != NodeType::Compositor {
                continue;
            }
            if camera_binding_of(world, cid).as_ref() != Some(cam_id) {
                continue;
            }
            let (Ok(t0), Ok(dt), Ok(frames)) = (
                param_i64(&cnode.params, "t0"),
                param_i64(&cnode.params, "dt"),
                param_i64(&cnode.params, "frames"),
            ) else {
                continue;
            };
            let mut local: Vec<i64> = Vec::new();
            let mut overflow = false;
            for i in 0..frames.max(0) {
                let t = (i as i128)
                    .checked_mul(dt as i128)
                    .and_then(|v| (t0 as i128).checked_add(v))
                    .and_then(|v| i64::try_from(v).ok());
                match t {
                    Some(t) => local.push(t),
                    None => {
                        overflow = true;
                        break;
                    }
                }
            }
            if overflow {
                continue;
            }
            times.extend(local);
        }
        for t in times {
            let Ok((eye, target)) = pose_at(world, cam_id, t) else {
                return fail(format!("degenerate_pose:{}", t));
            };
            if axis_of(eye, target).is_err() {
                return fail(format!("degenerate_pose:{}", t));
            }
            let e = [eye[0] as i128, eye[1] as i128, eye[2] as i128];
            if let Some(bid) = first_box_containing(world, e) {
                return fail(format!("eye_inside:{}:{}", t, bid.as_str()));
            }
        }
    }
    pass()
}

/// SQ-07 `keyframe_monotonic`：① 每个 `Keyframe` 的 `camera` 绑定必须有效（全局第一优先）；
/// ② 每台相机的有效关键帧按 **`NodeId` 字节序升序**，其 `t` **严格递增**。0 个 Keyframe → PASS。
pub fn keyframe_monotonic(world: &World) -> CheckOutcome {
    for (id, node) in &world.nodes {
        if node.kind != NodeType::Keyframe {
            continue;
        }
        if camera_binding_of(world, id).is_none() {
            return fail(format!("invalid_binding:{}", id.as_str()));
        }
    }
    for (cam_id, cam) in &world.nodes {
        if cam.kind != NodeType::Camera {
            continue;
        }
        let mut prev: Option<i64> = None;
        for (kid, knode) in &world.nodes {
            if knode.kind != NodeType::Keyframe {
                continue;
            }
            if camera_binding_of(world, kid).as_ref() != Some(cam_id) {
                continue;
            }
            let Ok(t) = param_i64(&knode.params, "t") else {
                return fail(format!("non_monotonic:{}:{}", cam_id.as_str(), kid.as_str()));
            };
            if let Some(p) = prev {
                if t <= p {
                    return fail(format!("non_monotonic:{}:{}", cam_id.as_str(), kid.as_str()));
                }
            }
            prev = Some(t);
        }
    }
    pass()
}

/// SQ-08 `view_target_framed`：每个 `Compositor`（`NodeId` 字节序）绑定有效，且每一帧
/// `i = 0..frames-1` 的 `pose(C,t_i)` 非退化、注视点 `T` 满足视野锥判定。0 个 Compositor → PASS。
pub fn view_target_framed(world: &World) -> CheckOutcome {
    for (cid, cnode) in &world.nodes {
        if cnode.kind != NodeType::Compositor {
            continue;
        }
        let Some(camera) = camera_binding_of(world, cid) else {
            return fail(format!("invalid_binding:{}", cid.as_str()));
        };
        let p = &cnode.params;
        let (Ok(t0), Ok(dt), Ok(frames_i)) = (
            param_i64(p, "t0"),
            param_i64(p, "dt"),
            param_i64(p, "frames"),
        ) else {
            // 参数残缺（已应用节点不可达）→ 配置不可用
            return fail(format!("invalid_binding:{}", cid.as_str()));
        };
        let Ok(frames) = u32::try_from(frames_i) else {
            return fail("overflow".to_string());
        };
        // 先算全部帧时刻：`overflow` 优先于 `degenerate_pose`/`target_out_of_view`
        let mut times: Vec<i64> = Vec::with_capacity(frames as usize);
        for i in 0..frames {
            let t = (i as i128)
                .checked_mul(dt as i128)
                .and_then(|v| (t0 as i128).checked_add(v))
                .and_then(|v| i64::try_from(v).ok());
            match t {
                Some(t) => times.push(t),
                None => return fail("overflow".to_string()),
            }
        }
        let Some(cam_node) = world.nodes.get(&camera) else {
            return fail(format!("invalid_binding:{}", cid.as_str()));
        };
        let (Ok(far), Ok(half_span)) = (
            param_i64(&cam_node.params, "far"),
            param_i64(&cam_node.params, "half_span"),
        ) else {
            return fail(format!("invalid_binding:{}", cid.as_str()));
        };
        for (i, t) in times.iter().enumerate() {
            let Ok((eye, target)) = pose_at(world, &camera, *t) else {
                return fail(format!("degenerate_pose:{}:{}", cid.as_str(), i));
            };
            if axis_of(eye, target).is_err() {
                return fail(format!("degenerate_pose:{}:{}", cid.as_str(), i));
            }
            let ok = match in_view(eye, target, far, half_span, target) {
                Ok(v) => v,
                Err(_) => return fail("overflow".to_string()),
            };
            if !ok {
                return fail(format!("target_out_of_view:{}:{}", cid.as_str(), i));
            }
        }
    }
    pass()
}

/// 供 contract 适配层使用：`Result` 形态保留（当前实现恒 `Ok`，签名与 docs/53 §4.2 一致）。
pub type VideoCheckResult = Result<CheckOutcome, VlimoError>;
