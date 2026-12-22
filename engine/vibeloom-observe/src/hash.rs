//! `scene_hash` 独立哈希域 `VIBELOOM_SCENE_V1` 与 canonical 编码口径（docs/64 §6.1 / docs/65 §5.2）。
//!
//! `scene_hash = SHA256( SCENE_DOMAIN_SEP(17B) ‖ schema_version:LeU32(4B) ‖ postcard(SceneProjection) )`
//!
//! `SceneProjection` 字段 1..10 声明序 = 编码序；标量定长 LE、CanonStr 为 `LeU32` 长度+UTF8
//! 裸字节、容器长度用 postcard varint、`Option` 为 1B tag。明确排除 `scene_hash` 自身、
//! `render_settings` 与一切布局字段；与世界/帧/序列哈希域互斥、不可互换。
use crate::scene::SceneDescription;
use crate::units::{UNITS_LENGTH_CODE, UNITS_TIME_CODE};
use serde::Serialize;
use sha2::{Digest, Sha256};
use vibeloom_world::{
    CanonStr, LeI64, LeU32, LeU64, LogicalHash, VlimoError,
};

/// 场景描述哈希域分隔串：**17 字节字面量**，裸拼、无长度前缀。
/// hex = `564942454c4f4f4d5f5343454e455f5631`（域串常量字节，非哈希黄金值）。
pub const SCENE_DOMAIN_SEP: &[u8] = b"VIBELOOM_SCENE_V1";

/// 进 `scene_hash` 的唯一确定性字段向量（10 字段，字段声明序 = 编码序）。
#[derive(Serialize)]
pub struct SceneProjection {
    pub format_version: LeU32,
    pub world_schema_version: LeU32,
    pub source_hash: LogicalHash,
    pub units_length: LeU32,
    pub units_time: LeU32,
    pub units_fixed_scale: LeU64,
    pub render_items: Vec<RenderItemProj>,
    pub camera: Option<CameraProj>,
    pub keyframes: Vec<KeyframeProj>,
    pub frame_summary: Option<FrameSummaryProj>,
}

#[derive(Serialize)]
pub struct RenderItemProj {
    pub node_id: CanonStr,
    pub kind: LeU32,
    pub aabb: [LeI64; 6],
}

#[derive(Serialize)]
pub struct CameraProj {
    pub node_id: CanonStr,
    pub eye: [LeI64; 3],
    pub target: [LeI64; 3],
    pub far: LeI64,
    pub half_span: LeI64,
    pub axis: LeU32,
}

#[derive(Serialize)]
pub struct KeyframeProj {
    pub node_id: CanonStr,
    pub t: LeI64,
    pub eye: [LeI64; 3],
    pub target: [LeI64; 3],
}

#[derive(Serialize)]
pub struct FrameSummaryProj {
    pub compositor: CanonStr,
    pub width: LeI64,
    pub height: LeI64,
    pub frames: LeU32,
    pub t0: LeI64,
    pub dt: LeI64,
    pub t: LeI64,
    pub visible: Vec<CanonStr>,
    pub frame_hash: LogicalHash,
    pub seq_hash: LogicalHash,
}

impl SceneDescription {
    /// 构造 canonical 投影（只读，不修改自身）。
    pub fn projection(&self) -> Result<SceneProjection, VlimoError> {
        let source_hash = LogicalHash::from_hex(&self.source_hash)?;
        let units_length = match self.units.length.as_str() {
            "mm" => UNITS_LENGTH_CODE,
            _ => return Err(VlimoError::SchemaInvalid),
        };
        let units_time = match self.units.time.as_str() {
            "ms" => UNITS_TIME_CODE,
            _ => return Err(VlimoError::SchemaInvalid),
        };
        let render_items = self
            .render_items
            .iter()
            .map(|r| {
                let kind = match r.kind.as_str() {
                    "box" => 0u32,
                    _ => return Err(VlimoError::SchemaInvalid),
                };
                Ok(RenderItemProj {
                    node_id: CanonStr::new(&r.node_id),
                    kind: LeU32::new(kind),
                    aabb: [
                        LeI64::new(r.aabb[0]),
                        LeI64::new(r.aabb[1]),
                        LeI64::new(r.aabb[2]),
                        LeI64::new(r.aabb[3]),
                        LeI64::new(r.aabb[4]),
                        LeI64::new(r.aabb[5]),
                    ],
                })
            })
            .collect::<Result<Vec<_>, VlimoError>>()?;
        let camera = match self.camera.as_ref() {
            Some(c) => Some(CameraProj {
                node_id: CanonStr::new(&c.node_id),
                eye: [LeI64::new(c.eye[0]), LeI64::new(c.eye[1]), LeI64::new(c.eye[2])],
                target: [
                    LeI64::new(c.target[0]),
                    LeI64::new(c.target[1]),
                    LeI64::new(c.target[2]),
                ],
                far: LeI64::new(c.far),
                half_span: LeI64::new(c.half_span),
                axis: LeU32::new(c.axis),
            }),
            None => None,
        };
        let keyframes = self
            .keyframes
            .iter()
            .map(|k| KeyframeProj {
                node_id: CanonStr::new(&k.node_id),
                t: LeI64::new(k.t),
                eye: [LeI64::new(k.eye[0]), LeI64::new(k.eye[1]), LeI64::new(k.eye[2])],
                target: [
                    LeI64::new(k.target[0]),
                    LeI64::new(k.target[1]),
                    LeI64::new(k.target[2]),
                ],
            })
            .collect();
        let frame_summary = match self.frame_summary.as_ref() {
            Some(f) => Some(FrameSummaryProj {
                compositor: CanonStr::new(&f.compositor),
                width: LeI64::new(f.width),
                height: LeI64::new(f.height),
                frames: LeU32::new(f.frames),
                t0: LeI64::new(f.t0),
                dt: LeI64::new(f.dt),
                t: LeI64::new(f.t),
                visible: f.visible.iter().map(|v| CanonStr::new(v)).collect(),
                frame_hash: LogicalHash::from_hex(&f.frame_hash)?,
                seq_hash: LogicalHash::from_hex(&f.seq_hash)?,
            }),
            None => None,
        };
        Ok(SceneProjection {
            format_version: LeU32::new(self.format_version),
            world_schema_version: LeU32::new(self.world_schema_version),
            source_hash,
            units_length: LeU32::new(units_length),
            units_time: LeU32::new(units_time),
            units_fixed_scale: LeU64::new(self.units.fixed_scale),
            render_items,
            camera,
            keyframes,
            frame_summary,
        })
    }
}

/// `scene_hash` 唯一实现（独立域，与 `world.hash()` / `frame_hash` / `seq_hash` 互斥）。
pub fn scene_hash_of(scene: &SceneDescription) -> Result<LogicalHash, VlimoError> {
    let body = postcard::to_allocvec(&scene.projection()?).map_err(|_| VlimoError::SchemaInvalid)?;
    let mut h = Sha256::new();
    h.update(SCENE_DOMAIN_SEP);
    h.update(LeU32::new(scene.schema_version).as_bytes());
    h.update(&body);
    Ok(LogicalHash::from_bytes(h.finalize().into()))
}
