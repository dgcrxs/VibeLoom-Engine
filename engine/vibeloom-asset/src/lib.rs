//! F5 资产账本与可复现创作包领域 crate（docs/73 §4.1）。
//!
//! 职责边界：给定字节与一条已应用资产描述符，回答「这段字节合法吗、摘要是什么、
//! 账本长什么样、包里有什么、能不能自洽」；永不修改 World。
//!
//! 铁律（目录级门禁 `scripts/check_no_mut_world.sh` / `check_p2_determinism.sh`）：
//! - 所有只读函数全 `&self` / `&World`；零 `&mut World`、零 `mem::replace`；
//! - 不触碰 world.bin / events.log / snapshots，只经 `AssetStore` 访问 `<vibeloom_dir>/assets`；
//! - 零浮点 / 零壁钟 / 零随机 / 零无序容器 / 零共享可变状态 / 零第三方编解码库；
//! - 资产字节只进资产库与 bundle 的 base64 信封，绝不进逻辑哈希 / 快照 / 事件日志。

pub mod base64;
pub mod bundle;
pub mod digest;
pub mod gltf;
pub mod hash;
pub mod kind;
pub mod limits;
pub mod manifest;
pub mod obj;
pub mod png;
pub mod refs;
pub mod report;
pub mod store;

pub use base64::{decode_strict, encode};
pub use bundle::{
    bundle_file_bytes, bundle_json, replay_bundle_bytes, verify_bundle_bytes, Bundle, BundleAsset,
    BundleRenderSettings, BundleSnapshot,
};
pub use digest::FormatDigest;
pub use hash::{
    bundle_hash, manifest_hash, BundlePreimage, ManifestPreimage, ASSET_MANIFEST_DOMAIN_SEP,
    ASSET_MANIFEST_DOMAIN_SEP_LEN, BUNDLE_DOMAIN_SEP, BUNDLE_DOMAIN_SEP_LEN,
};
pub use kind::{resolve_kind, AssetKind, MAX_KIND_CODE};
pub use limits::*;
pub use manifest::{is_canon_id, is_hash_hex, manifest_file_bytes, manifest_json, parse_hash_hex, Manifest, ManifestAsset};
pub use refs::{asset_params, decode_asset_ref, h_from_sha256, hash_hex, hex64, sha256_from_h, AssetRef};
pub use report::{AssetExportBytes, AssetImportReceipt, AssetImportRequest, AssetLedger, AssetLedgerRow, BundleExportBytes, BundleFailure, BundleReport, BundleVerifyChecks, ManifestReport, ReplayReport};
pub use store::AssetStore;

pub const ASSET_FORMAT_VERSION: u32 = 1;
pub const MANIFEST_SCHEMA_VERSION: u32 = 1;
pub const BUNDLE_SCHEMA_VERSION: u32 = 1;
pub const ASSET_SCHEMA_VERSION: u32 = 1;
