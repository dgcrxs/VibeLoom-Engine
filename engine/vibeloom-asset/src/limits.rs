//! F5 护栏阈值（docs/73 §9.2 / docs/74 §9.1，单源；双端/多入口同阈值）。
//! `ASSET_MAX_BYTES` 由 `vibeloom_world::types` 转出（唯一源）。

pub use vibeloom_world::types::ASSET_MAX_BYTES;

pub const MAX_ASSET_NODES: usize = 256;
pub const MAX_MANIFEST_BYTES: usize = 1_048_576;
pub const MAX_BUNDLE_BYTES: usize = 33_554_432;
pub const PNG_MAX_CHUNKS: usize = 4096;
pub const PNG_MIN_DIM: i64 = 1;
pub const PNG_MAX_DIM: i64 = 65535;

/// PNG 签名（8B）。
pub const PNG_SIGNATURE: &[u8; 8] = &[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];
/// VLSNAP1 魔数（7B，与 vibeloom-world::snapshot::SNAP_MAGIC 同口径）。
pub const SNAP_MAGIC: &[u8; 7] = b"VLSNAP1";
/// VLSNAP1 容器最小长度 = 7 + 4 + 32。
pub const SNAP_MIN_BYTES: usize = 7 + 4 + 32;
