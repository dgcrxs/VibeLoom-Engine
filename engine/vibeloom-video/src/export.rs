//! 序列组装（纯函数，无 IO、无 serde_json；导出文件的 JSON 序列化归 `vibeloom-contract`）。
use crate::frame::{seq_hash_of, Frame};
use vibeloom_world::{LogicalHash, VlimoError};

/// 逐帧哈希数组（按 `items` 顺序，绝不重排）。
pub fn frame_hashes_of(items: &[Frame]) -> Vec<LogicalHash> {
    items.iter().map(|f| f.frame_hash).collect()
}

/// 由逐帧序列组装 `seq_hash`（`frames` = `items.len()`）。
pub fn assemble_seq_hash(schema_version: u32, items: &[Frame]) -> Result<LogicalHash, VlimoError> {
    seq_hash_of(schema_version, &frame_hashes_of(items))
}
