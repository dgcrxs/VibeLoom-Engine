//! 时间基与姿态求值（唯一实现，含整除口径；docs/51 §2.3 / docs/52 §六）。
//!
//! - 排序键写死 **`(t, NodeId 字节序)`**（R-P3-10）；`t` 相同时按 `NodeId` 字节序。
//! - 整除口径：`i128::div_euclid`（商向 −∞ 取整），余数丢弃；**逐坐标独立**取整。
//! - 全程 `checked_*`；中间溢出或最终 `i64::try_from` 失败 → `EVAL_ERROR`（状态零变更）。
use crate::binding::camera_binding_of;
use std::collections::BTreeMap;
use vibeloom_world::{CanonStr, LeI64, NodeId, NodeType, ParamName, VlimoError, World};

/// 关键帧姿态记录（已按 `(t, NodeId)` 升序）：`(t, NodeId, eye=P, target=T)`。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyframePose {
    pub t: i64,
    pub node_id: NodeId,
    pub eye: [i64; 3],
    pub target: [i64; 3],
}

/// 参数读取（缺键 → `ERR_PARAM_TYPE`；已应用节点的参数键集合由 `validate_params` 闭合）。
pub fn param_i64(params: &BTreeMap<ParamName, LeI64>, key: &str) -> Result<i64, VlimoError> {
    params
        .get(&CanonStr::new(key))
        .map(|v| v.value())
        .ok_or(VlimoError::ParamType)
}

/// 相机自身 base pose：`P=(x,y,z)`、`T=(tx,ty,tz)`（`Camera.params`）。
pub fn base_pose(world: &World, camera: &NodeId) -> Result<([i64; 3], [i64; 3]), VlimoError> {
    let node = world.nodes.get(camera).ok_or(VlimoError::NodeNotFound)?;
    if node.kind != NodeType::Camera {
        return Err(VlimoError::ParamType);
    }
    let p = &node.params;
    Ok((
        [param_i64(p, "x")?, param_i64(p, "y")?, param_i64(p, "z")?],
        [param_i64(p, "tx")?, param_i64(p, "ty")?, param_i64(p, "tz")?],
    ))
}

/// 关键帧姿态列表（该相机**全部有效绑定**的 `Keyframe`），按 `(t, NodeId)` 升序。
pub fn keyframes_of(world: &World, camera: &NodeId) -> Result<Vec<KeyframePose>, VlimoError> {
    let mut out: Vec<KeyframePose> = Vec::new();
    for (id, node) in &world.nodes {
        if node.kind != NodeType::Keyframe {
            continue;
        }
        if camera_binding_of(world, id).as_ref() != Some(camera) {
            continue;
        }
        let p = &node.params;
        out.push(KeyframePose {
            t: param_i64(p, "t")?,
            node_id: id.clone(),
            eye: [param_i64(p, "x")?, param_i64(p, "y")?, param_i64(p, "z")?],
            target: [param_i64(p, "tx")?, param_i64(p, "ty")?, param_i64(p, "tz")?],
        });
    }
    // 排序键写死 `(t, NodeId 字节序)`（`NodeId` 的 Ord = CanonStr UTF-8 字节序）
    out.sort_by(|a, b| a.t.cmp(&b.t).then_with(|| a.node_id.cmp(&b.node_id)));
    Ok(out)
}

/// 单坐标线性插值（`div_euclid`，向 −∞ 取整）：
/// `v = v_lo + div_euclid((v_hi − v_lo) · (t − t_lo), (t_hi − t_lo))`。
pub fn interp_coord(v_lo: i64, v_hi: i64, t_lo: i64, t_hi: i64, t: i64) -> Result<i64, VlimoError> {
    let den = (t_hi as i128)
        .checked_sub(t_lo as i128)
        .ok_or(VlimoError::EvalError)?;
    if den <= 0 {
        // 由 k_lo/k_hi 定义保证 `t_hi > t_lo`；此处仅防御手构世界
        return Err(VlimoError::EvalError);
    }
    let dv = (v_hi as i128)
        .checked_sub(v_lo as i128)
        .ok_or(VlimoError::EvalError)?;
    let dt = (t as i128)
        .checked_sub(t_lo as i128)
        .ok_or(VlimoError::EvalError)?;
    let num = dv.checked_mul(dt).ok_or(VlimoError::EvalError)?;
    let q = num.div_euclid(den);
    let out = (v_lo as i128).checked_add(q).ok_or(VlimoError::EvalError)?;
    i64::try_from(out).map_err(|_| VlimoError::EvalError)
}

/// `pose(C, t) -> (P, T)`（唯一实现，orthogonal 分支）：
/// `m=0` → base pose；`t ≤ t_0` → `K[0]`；`t ≥ t_{m-1}` → `K[m-1]`；其余线性插值。
pub fn pose_at(world: &World, camera: &NodeId, t_ms: i64) -> Result<([i64; 3], [i64; 3]), VlimoError> {
    let ks = keyframes_of(world, camera)?;
    let m = ks.len();
    if m == 0 {
        return base_pose(world, camera);
    }
    if t_ms <= ks[0].t {
        return Ok((ks[0].eye, ks[0].target));
    }
    if t_ms >= ks[m - 1].t {
        return Ok((ks[m - 1].eye, ks[m - 1].target));
    }
    // 其余：t_0 < t < t_{m-1} → k_lo = 满足 t_k ≤ t 的最后一个；k_hi = 满足 t_k > t 的第一个
    let mut lo = 0usize;
    for (i, k) in ks.iter().enumerate() {
        if k.t <= t_ms {
            lo = i;
        } else {
            break;
        }
    }
    let hi = lo + 1;
    let (a, b) = (&ks[lo], &ks[hi]);
    let mut eye = [0i64; 3];
    let mut target = [0i64; 3];
    for i in 0..3 {
        eye[i] = interp_coord(a.eye[i], b.eye[i], a.t, b.t, t_ms)?;
        target[i] = interp_coord(a.target[i], b.target[i], a.t, b.t, t_ms)?;
    }
    Ok((eye, target))
}
