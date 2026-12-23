//! F5 两个独立哈希域与预映像（docs/73 §7.5/§7.7、docs/74 §6.4/§7.6）：
//! `manifest_hash` = SHA256(b"VIBELOOM_ASSET_MANIFEST_V1"(26B) ‖ manifest_schema_version:LeU32 ‖ canonical_json(6 字段))
//! `bundle_hash`   = SHA256(b"VIBELOOM_BUNDLE_V1"(18B) ‖ bundle_schema_version:LeU32 ‖ canonical_json(8 字段))
//! 均排除自身与 render_settings；与 VIBELOOM_LOGIC_V1 等既有域永不可互换。
use crate::bundle::{BundleAsset, BundleSnapshot};
use crate::manifest::ManifestAsset;
use serde::Serialize;
use sha2::{Digest, Sha256};
use vibeloom_world::{EventJson, LogicalHash, VlimoError};

pub const ASSET_MANIFEST_DOMAIN_SEP: &[u8] = b"VIBELOOM_ASSET_MANIFEST_V1"; // 26B
pub const ASSET_MANIFEST_DOMAIN_SEP_LEN: usize = 26;
pub const BUNDLE_DOMAIN_SEP: &[u8] = b"VIBELOOM_BUNDLE_V1"; // 18B
pub const BUNDLE_DOMAIN_SEP_LEN: usize = 18;

/// manifest_hash 的确定性字段向量（6 字段，声明序 = canonical 键序；排除自身/render_settings）。
#[derive(Serialize)]
pub struct ManifestPreimage<'a> {
    pub format_version: u32,
    pub manifest_schema_version: u32,
    pub world_schema_version: u32,
    pub source_hash: &'a str,
    pub asset_count: u32,
    pub assets: &'a [ManifestAsset],
}

/// bundle_hash 的确定性字段向量（8 字段，声明序 = canonical 键序；排除自身/render_settings）。
#[derive(Serialize)]
pub struct BundlePreimage<'a> {
    pub format_version: u32,
    pub bundle_schema_version: u32,
    pub world_schema_version: u32,
    pub snapshot: &'a BundleSnapshot,
    pub events: &'a [EventJson],
    pub event_chain_head: &'a str,
    pub asset_manifest: &'a crate::manifest::Manifest,
    pub assets: &'a [BundleAsset],
}

pub fn manifest_hash(pre: &ManifestPreimage<'_>) -> Result<LogicalHash, VlimoError> {
    let json = serde_json::to_string(pre).map_err(|_| VlimoError::SchemaInvalid)?;
    let mut h = Sha256::new();
    h.update(ASSET_MANIFEST_DOMAIN_SEP);
    h.update(pre.manifest_schema_version.to_le_bytes());
    h.update(json.as_bytes());
    Ok(LogicalHash::from_bytes(h.finalize().into()))
}

pub fn bundle_hash(pre: &BundlePreimage<'_>) -> Result<LogicalHash, VlimoError> {
    let json = serde_json::to_string(pre).map_err(|_| VlimoError::SchemaInvalid)?;
    let mut h = Sha256::new();
    h.update(BUNDLE_DOMAIN_SEP);
    h.update(pre.bundle_schema_version.to_le_bytes());
    h.update(json.as_bytes());
    Ok(LogicalHash::from_bytes(h.finalize().into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn domain_seps() {
        assert_eq!(ASSET_MANIFEST_DOMAIN_SEP.len(), 26);
        assert_eq!(ASSET_MANIFEST_DOMAIN_SEP_LEN, 26);
        assert_eq!(BUNDLE_DOMAIN_SEP.len(), 18);
        assert_eq!(BUNDLE_DOMAIN_SEP_LEN, 18);
        assert_eq!(
            hex(ASSET_MANIFEST_DOMAIN_SEP),
            "564942454c4f4f4d5f41535345545f4d414e49464553545f5631"
        );
        assert_eq!(hex(BUNDLE_DOMAIN_SEP), "564942454c4f4f4d5f42554e444c455f5631");
        assert_ne!(ASSET_MANIFEST_DOMAIN_SEP, vibeloom_world::DOMAIN_SEP);
        assert_ne!(BUNDLE_DOMAIN_SEP, vibeloom_world::DOMAIN_SEP);
    }
    fn hex(b: &[u8]) -> String {
        let mut s = String::new();
        for x in b {
            s.push_str(&format!("{x:02x}"));
        }
        s
    }
}
