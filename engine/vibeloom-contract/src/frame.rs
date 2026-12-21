//! 只读帧求值契约面（`FrameApi`）+ 导出文件结构体（docs/54 §二.1 / docs/53 §4.4-4.5）。
//!
//! 只读保证（IV-P3-03 / IV-P3-07 / IV-P3-08）：全 `&self`；不 `persist`、不 `record_event`、
//! 不 `budget.check`、不写 `pending_commands`、不 `recompute_hash`、不触碰 `eval_mode`。
use crate::Contract;
use serde::Serialize;
use vibeloom_world::{LogicalHash, NodeId, VlimoError};
pub use vibeloom_video::frame::{Frame, FrameSequence};

/// 帧/序列只读能力面（2 方法，全 `&self`）。
pub trait FrameApi {
    /// 采样单帧：compositor + 绝对时刻 `t_ms`（ms，`t ≥ 0`）→ 确定性抽象帧（含 `frame_hash`）。
    fn frame_at(&self, compositor: &NodeId, t_ms: i64) -> Result<Frame, VlimoError>;
    /// 导出序列：`i = 0..frames-1`，`t_i = t0 + i·dt` → 帧序列（含逐帧哈希与 `seq_hash`）。
    fn export_sequence(&self, compositor: &NodeId) -> Result<FrameSequence, VlimoError>;
}

impl FrameApi for Contract {
    fn frame_at(&self, compositor: &NodeId, t_ms: i64) -> Result<Frame, VlimoError> {
        // 单一实现：与 `frame` / `export` / `verify` 共用 vibeloom_video::frame::frame_at
        vibeloom_video::frame::frame_at(&self.world, compositor, t_ms)
    }

    fn export_sequence(&self, compositor: &NodeId) -> Result<FrameSequence, VlimoError> {
        vibeloom_video::frame::export_sequence(&self.world, compositor)
    }
}

/// 哈希 hex 形态：`"0x" + 64 位小写 hex`。
pub fn hex_of(h: &LogicalHash) -> String {
    h.to_hex()
}

/// 导出文件结构体：**字段声明序 = 固定键序**（docs/51 §3.4 / docs/53 §八）。
/// 禁用 `serde_json::Value`（BTreeMap 会按字典序重排键，违反固定键序 A-52-05）。
#[derive(Serialize)]
pub struct ExportFile {
    pub format_version: u32,
    pub kind: &'static str,
    pub schema_version: u32,
    pub compositor: String,
    pub camera: String,
    pub width: i64,
    pub height: i64,
    pub frames: u32,
    pub t0: i64,
    pub dt: i64,
    pub source_hash: String,
    pub frame_hashes: Vec<String>,
    pub seq_hash: String,
    pub items: Vec<ExportItem>,
}

/// 导出文件 item：字段声明序 = 固定键序（`index, t, eye, target, axis, visible, frame_hash`）。
#[derive(Serialize)]
pub struct ExportItem {
    pub index: u32,
    pub t: i64,
    pub eye: [i64; 3],
    pub target: [i64; 3],
    pub axis: u32,
    pub visible: Vec<String>,
    pub frame_hash: String,
}

/// 固定导出魔数：`format_version = 1`、`kind = "vloom.frame_sequence"`。
pub const EXPORT_FORMAT_VERSION: u32 = 1;
pub const EXPORT_KIND: &str = "vloom.frame_sequence";

/// 唯一序列化入口：**紧凑单行 JSON + 末尾恰一个 LF**（不受 `--pretty` 影响；A-52-05）。
pub fn export_json(seq: &FrameSequence, schema_version: u32) -> Result<String, VlimoError> {
    let file = ExportFile {
        format_version: EXPORT_FORMAT_VERSION,
        kind: EXPORT_KIND,
        schema_version,
        compositor: seq.compositor.as_str().to_string(),
        camera: seq.camera.as_str().to_string(),
        width: seq.width,
        height: seq.height,
        frames: seq.frames,
        t0: seq.t0,
        dt: seq.dt,
        source_hash: seq.source_hash.to_hex(),
        frame_hashes: seq.frame_hashes().iter().map(|h| h.to_hex()).collect(),
        seq_hash: seq.seq_hash.to_hex(),
        items: seq
            .items
            .iter()
            .enumerate()
            .map(|(i, f)| ExportItem {
                index: i as u32,
                t: f.t,
                eye: f.eye,
                target: f.target,
                axis: f.axis,
                visible: f.visible.iter().map(|n| n.as_str().to_string()).collect(),
                frame_hash: f.frame_hash.to_hex(),
            })
            .collect(),
    };
    let mut text = serde_json::to_string(&file).map_err(|_| VlimoError::PersistFail)?;
    text.push('\n');
    Ok(text)
}
