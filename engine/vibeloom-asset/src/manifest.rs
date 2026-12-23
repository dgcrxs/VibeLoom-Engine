//! manifest DTO（7 键）与严格校验（docs/73 §7.3/§7.4/§7.5、docs/74 §6）。
//! 字段声明序 = canonical JSON 键序；禁用 `Value`/`BTreeMap` 决定键序。
use crate::digest::FormatDigest;
use crate::kind::AssetKind;
use crate::limits::{ASSET_MAX_BYTES, MAX_ASSET_NODES};
use crate::refs::hex64;
use serde::{Deserialize, Serialize};
use vibeloom_world::VlimoError;

/// 严格 `^0x[0-9a-f]{64}$`（不依赖 `LogicalHash::from_hex`，后者容忍大写）。
pub fn is_hash_hex(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 66 && b[0] == b'0' && b[1] == b'x'
        && b[2..].iter().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(c))
}

/// 严格 `0x` + 64 小写 hex → 32 字节。
pub fn parse_hash_hex(s: &str) -> Result<[u8; 32], VlimoError> {
    if !is_hash_hex(s) {
        return Err(VlimoError::SchemaInvalid);
    }
    let mut out = [0u8; 32];
    for i in 0..32 {
        let hi = hex_nibble(s.as_bytes()[2 + 2 * i])?;
        let lo = hex_nibble(s.as_bytes()[3 + 2 * i])?;
        out[i] = (hi << 4) | lo;
    }
    Ok(out)
}

fn hex_nibble(c: u8) -> Result<u8, VlimoError> {
    match c {
        b'0'..=b'9' => Ok(c - b'0'),
        b'a'..=b'f' => Ok(c - b'a' + 10),
        _ => Err(VlimoError::SchemaInvalid),
    }
}

/// `CanonStr` 既有白名单 `^[A-Za-z0-9_.:-]{1,256}$`。
pub fn is_canon_id(s: &str) -> bool {
    let b = s.as_bytes();
    !b.is_empty() && b.len() <= 256 && b.iter().all(|c| {
        c.is_ascii_alphanumeric() || matches!(c, b'_' | b'.' | b':' | b'-')
    })
}

/// manifest `assets[]` 元素（7 键，声明序 = JSON 键序）。
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManifestAsset {
    pub node_id: String,
    pub kind: String,
    pub sha256: String,
    pub byte_len: i64,
    pub asset_schema_version: u32,
    pub blob: String,
    pub format_digest: FormatDigest,
}

impl ManifestAsset {
    /// 严格结构与值域校验（L1-4/L1-8）。
    pub fn validate(&self) -> Result<[u8; 32], VlimoError> {
        if !is_canon_id(&self.node_id) {
            return Err(VlimoError::SchemaInvalid);
        }
        if AssetKind::from_code_name(&self.kind).is_err() {
            return Err(VlimoError::SchemaInvalid);
        }
        let d = parse_hash_hex(&self.sha256)?;
        if !(1..=ASSET_MAX_BYTES).contains(&self.byte_len) {
            return Err(VlimoError::SchemaInvalid);
        }
        if self.asset_schema_version != 1 {
            return Err(VlimoError::SchemaInvalid);
        }
        if self.blob != format!("assets/{}", hex64(&d)) {
            return Err(VlimoError::SchemaInvalid);
        }
        if self.format_digest.format() != self.kind {
            return Err(VlimoError::SchemaInvalid);
        }
        self.format_digest.validate_ranges()?;
        Ok(d)
    }

    pub fn sha256_bytes(&self) -> Result<[u8; 32], VlimoError> {
        parse_hash_hex(&self.sha256)
    }
}

/// manifest DTO（7 键，声明序 = JSON 键序）。
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub format_version: u32,
    pub manifest_schema_version: u32,
    pub world_schema_version: u32,
    pub source_hash: String,
    pub asset_count: u32,
    pub assets: Vec<ManifestAsset>,
    pub manifest_hash: String,
}

impl Manifest {
    /// 严格结构、版本、计数、排序、唯一性与 `format_digest` 校验（L1 部分，不含 manifest_hash 重算）。
    pub fn validate_structure(&self) -> Result<(), VlimoError> {
        if self.format_version != 1 {
            return Err(VlimoError::SchemaInvalid);
        }
        if self.manifest_schema_version != 1 {
            return Err(VlimoError::SchemaVersionUnsupported);
        }
        if !vibeloom_world::SCHEMA_VERSION_SUPPORTED.contains(&self.world_schema_version) {
            return Err(VlimoError::SchemaVersionUnsupported);
        }
        if !is_hash_hex(&self.source_hash) {
            return Err(VlimoError::SchemaInvalid);
        }
        if !is_hash_hex(&self.manifest_hash) {
            return Err(VlimoError::SchemaInvalid);
        }
        if self.asset_count as usize != self.assets.len() {
            return Err(VlimoError::SchemaInvalid);
        }
        if self.assets.len() > MAX_ASSET_NODES {
            return Err(VlimoError::BudgetExceeded);
        }
        let mut prev: Option<([u8; 32], &str)> = None;
        for a in &self.assets {
            let d = a.validate()?;
            let cur = (d, a.node_id.as_str());
            if let Some(p) = prev {
                if cur <= p {
                    return Err(VlimoError::SchemaInvalid);
                }
            }
            prev = Some(cur);
        }
        Ok(())
    }
}

/// canonical JSON（紧凑、声明序；无末尾 LF）。
pub fn manifest_json(m: &Manifest) -> Result<String, VlimoError> {
    serde_json::to_string(m).map_err(|_| VlimoError::SchemaInvalid)
}

/// 带末尾单个 LF 的 manifest 文件字节。
pub fn manifest_file_bytes(m: &Manifest) -> Result<Vec<u8>, VlimoError> {
    let mut b = manifest_json(m)?.into_bytes();
    b.push(b'\n');
    Ok(b)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hash_hex_strict() {
        assert!(is_hash_hex("0x0000000000000000000000000000000000000000000000000000000000000000"));
        assert!(!is_hash_hex("0X0000000000000000000000000000000000000000000000000000000000000000"));
        assert!(!is_hash_hex(&format!("0x{}", "A".repeat(64))));
        assert!(parse_hash_hex(&format!("0x{}", "ab".repeat(32))).is_ok());
        assert_eq!(parse_hash_hex(&format!("0xZ{}", "0".repeat(63))), Err(VlimoError::SchemaInvalid));
    }
    #[test]
    fn manifest_key_order() {
        let m = Manifest {
            format_version: 1,
            manifest_schema_version: 1,
            world_schema_version: 4,
            source_hash: "0x".to_string() + &"0".repeat(64),
            asset_count: 0,
            assets: vec![],
            manifest_hash: "0x".to_string() + &"0".repeat(64),
        };
        let s = manifest_json(&m).unwrap();
        assert!(s.starts_with(
            r#"{"format_version":1,"manifest_schema_version":1,"world_schema_version":4,"source_hash":"0x"#
        ));
        assert!(s.contains(r#","asset_count":0,"assets":[],"manifest_hash":"0x"#));
    }
}
