//! 抽象帧与帧/序列哈希（独立哈希域，世界哈希公式零改动；docs/51 §2.5/§3.2、docs/53 §4.1）。
//!
//! `frame_hash = SHA256( FRAME_DOMAIN_SEP ‖ schema_version:LeU32 ‖ postcard(FrameProjection) )`
//! `seq_hash   = SHA256( SEQ_DOMAIN_SEP ‖ schema_version:LeU32 ‖ frames:LeU32 ‖ 32B×frame_hash )`
//!
//! - 域分隔串为**字面量裸拼、无长度前缀**（docs/52 A-52-01：17B / 15B）。
//! - `FrameProjection` **不含** `frame_hash` / `frame_index` / 路径 / 时间戳 → 同一世界同一时刻
//!   的帧哈希在单帧采样 / 序列导出 / 两次独立进程完全相同（A-P3-07）。
//! - 只读：只读 `&World`，不改任何状态、不写事件、不改 `eval_mode`。
use crate::binding::camera_binding_of;
use crate::export::{assemble_seq_hash, frame_hashes_of};
use crate::frustum::{axis_of, box_center, in_view_point};
use crate::time::{param_i64, pose_at};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use vibeloom_world::{
    CanonStr, LeI64, LeU32, LogicalHash, NodeId, NodeType, VlimoError, World,
};

/// 帧哈希域分隔串：**17 字节字面量**，裸拼、不加长度前缀（docs/52 A-52-01）。
pub const FRAME_DOMAIN_SEP: &[u8] = b"VIBELOOM_FRAME_V1";
/// 序列哈希域分隔串：**15 字节字面量**，裸拼、不加长度前缀（docs/52 A-52-01）。
pub const SEQ_DOMAIN_SEP: &[u8] = b"VIBELOOM_SEQ_V1";

/// 进帧哈希的**唯一**投影（字段声明序 = 编码序；10 字段，**不含** `frame_hash`）。
#[derive(Serialize)]
pub struct FrameProjection {
    pub compositor: CanonStr,
    pub t: LeI64,
    pub width: LeI64,
    pub height: LeI64,
    pub camera: CanonStr,
    pub eye: [LeI64; 3],
    pub target: [LeI64; 3],
    pub axis: LeU32,
    pub visible: Vec<CanonStr>,
    pub source_hash: LogicalHash,
}

/// 单帧（11 字段；`frame_hash` 为派生值，不进投影）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Frame {
    pub compositor: NodeId,
    pub camera: NodeId,
    pub t: i64,
    pub width: i64,
    pub height: i64,
    pub eye: [i64; 3],
    pub target: [i64; 3],
    pub axis: u32,
    pub visible: Vec<NodeId>,
    pub source_hash: LogicalHash,
    pub frame_hash: LogicalHash,
}

impl Frame {
    /// 投影 = 上述 10 字段（**显式排除** `frame_hash`，防重入哈希 R-55-02）。
    pub fn projection(&self) -> FrameProjection {
        FrameProjection {
            compositor: CanonStr::new(&self.compositor.as_str()),
            t: LeI64::new(self.t),
            width: LeI64::new(self.width),
            height: LeI64::new(self.height),
            camera: CanonStr::new(&self.camera.as_str()),
            eye: [
                LeI64::new(self.eye[0]),
                LeI64::new(self.eye[1]),
                LeI64::new(self.eye[2]),
            ],
            target: [
                LeI64::new(self.target[0]),
                LeI64::new(self.target[1]),
                LeI64::new(self.target[2]),
            ],
            axis: LeU32::new(self.axis),
            visible: self.visible.iter().map(|v| CanonStr::new(v.as_str())).collect(),
            source_hash: self.source_hash,
        }
    }
}

/// 序列（`items[i]` 即第 `i` 帧；`index` 由下标隐式表达）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FrameSequence {
    pub compositor: NodeId,
    pub camera: NodeId,
    pub width: i64,
    pub height: i64,
    pub frames: u32,
    pub t0: i64,
    pub dt: i64,
    pub source_hash: LogicalHash,
    pub items: Vec<Frame>,
    pub seq_hash: LogicalHash,
}

impl FrameSequence {
    /// 逐帧哈希（长度 == `frames`）。
    pub fn frame_hashes(&self) -> Vec<LogicalHash> {
        frame_hashes_of(&self.items)
    }
}

/// 帧哈希（唯一实现，独立域）。
pub fn frame_hash_of(schema_version: u32, p: &FrameProjection) -> Result<LogicalHash, VlimoError> {
    let mut h = Sha256::new();
    h.update(FRAME_DOMAIN_SEP);
    h.update(LeU32::new(schema_version).as_bytes());
    let bytes = postcard::to_allocvec(p).map_err(|_| VlimoError::SchemaInvalid)?;
    h.update(&bytes);
    Ok(LogicalHash::from_bytes(h.finalize().into()))
}

/// 序列哈希（唯一实现，独立域）：`SEQ_DOMAIN_SEP ‖ sv:LeU32 ‖ frames:LeU32 ‖ 32B×n`。
pub fn seq_hash_of(schema_version: u32, frame_hashes: &[LogicalHash]) -> Result<LogicalHash, VlimoError> {
    let n = u32::try_from(frame_hashes.len()).map_err(|_| VlimoError::EvalError)?;
    let mut h = Sha256::new();
    h.update(SEQ_DOMAIN_SEP);
    h.update(LeU32::new(schema_version).as_bytes());
    h.update(LeU32::new(n).as_bytes());
    for fh in frame_hashes {
        h.update(fh.as_bytes());
    }
    Ok(LogicalHash::from_bytes(h.finalize().into()))
}

/// `Compositor` 的已校验上下文（只读派生量）。
struct CompositorCtx {
    camera: NodeId,
    width: i64,
    height: i64,
    frames: u32,
    t0: i64,
    dt: i64,
}

/// 校验并读取 `Compositor` 上下文：节点存在 → 类型 → 绑定有效 → 参数齐全。
fn compositor_ctx(world: &World, compositor: &NodeId) -> Result<CompositorCtx, VlimoError> {
    let node = world.nodes.get(compositor).ok_or(VlimoError::NodeNotFound)?;
    if node.kind != NodeType::Compositor {
        return Err(VlimoError::ParamType);
    }
    let camera = camera_binding_of(world, compositor).ok_or(VlimoError::ParamType)?;
    let p = &node.params;
    let frames_i = param_i64(p, "frames")?;
    let frames = u32::try_from(frames_i).map_err(|_| VlimoError::EvalError)?;
    Ok(CompositorCtx {
        camera,
        width: param_i64(p, "w")?,
        height: param_i64(p, "h")?,
        frames,
        t0: param_i64(p, "t0")?,
        dt: param_i64(p, "dt")?,
    })
}

/// 相机锥参数 `(far, half_span)`（`Camera` 参数，缺键 → `ERR_PARAM_TYPE`）。
fn camera_cone(world: &World, camera: &NodeId) -> Result<(i64, i64), VlimoError> {
    let node = world.nodes.get(camera).ok_or(VlimoError::NodeNotFound)?;
    Ok((param_i64(&node.params, "far")?, param_i64(&node.params, "half_span")?))
}

/// 采样单帧（只读）：`&World` + compositor + 绝对时刻 `t_ms` → 确定性抽象帧 + 帧哈希。
/// 检查次序写死（docs/54 §4.3）：节点存在 → 类型 → `t ≥ 0` → 绑定有效 → 姿态/溢出。
pub fn frame_at(world: &World, compositor: &NodeId, t_ms: i64) -> Result<Frame, VlimoError> {
    let node = world.nodes.get(compositor).ok_or(VlimoError::NodeNotFound)?;
    if node.kind != NodeType::Compositor {
        return Err(VlimoError::ParamType);
    }
    if t_ms < 0 {
        return Err(VlimoError::ParamType);
    }
    let ctx = compositor_ctx(world, compositor)?;
    let (far, half_span) = camera_cone(world, &ctx.camera)?;
    let (eye, target) = pose_at(world, &ctx.camera, t_ms)?;
    let axis = axis_of(eye, target)?;
    let mut visible: Vec<NodeId> = Vec::new();
    for (bid, bnode) in &world.nodes {
        if bnode.kind != NodeType::Box {
            continue;
        }
        let p = &bnode.params;
        let c = box_center(
            param_i64(p, "x")?,
            param_i64(p, "y")?,
            param_i64(p, "z")?,
            param_i64(p, "sx")?,
            param_i64(p, "sy")?,
            param_i64(p, "sz")?,
        );
        if in_view_point(eye, target, far, half_span, c)? {
            visible.push(bid.clone());
        }
    }
    let mut frame = Frame {
        compositor: compositor.clone(),
        camera: ctx.camera,
        t: t_ms,
        width: ctx.width,
        height: ctx.height,
        eye,
        target,
        axis,
        visible,
        source_hash: world.hash(),
        frame_hash: LogicalHash::default(),
    };
    frame.frame_hash = frame_hash_of(world.schema_version.value(), &frame.projection())?;
    Ok(frame)
}

/// 导出序列（只读）：帧 `i = 0..frames-1`，`t_i = t0 + i·dt`（`i128` checked，溢出 → `EVAL_ERROR`）。
pub fn export_sequence(world: &World, compositor: &NodeId) -> Result<FrameSequence, VlimoError> {
    let ctx = compositor_ctx(world, compositor)?;
    let mut items: Vec<Frame> = Vec::with_capacity(ctx.frames as usize);
    for i in 0..ctx.frames {
        let t = (ctx.t0 as i128)
            .checked_add((i as i128).checked_mul(ctx.dt as i128).ok_or(VlimoError::EvalError)?)
            .ok_or(VlimoError::EvalError)?;
        let t = i64::try_from(t).map_err(|_| VlimoError::EvalError)?;
        items.push(frame_at(world, compositor, t)?);
    }
    let seq_hash = assemble_seq_hash(world.schema_version.value(), &items)?;
    Ok(FrameSequence {
        compositor: compositor.clone(),
        camera: ctx.camera,
        width: ctx.width,
        height: ctx.height,
        frames: ctx.frames,
        t0: ctx.t0,
        dt: ctx.dt,
        source_hash: world.hash(),
        items,
        seq_hash,
    })
}
