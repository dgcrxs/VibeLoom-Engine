//! AssetRef 描述符与 `h0..h3 ↔ sha256` 双向编码（docs/73 §5 / docs/74 §4）。
//! `h_k = i64::from_be_bytes(sha256[8k..8k+8])`（大端 + 二进制补码重解释，位保留）。
use crate::kind::AssetKind;
use crate::limits::ASSET_MAX_BYTES;
use std::collections::BTreeMap;
use vibeloom_world::{CanonStr, LeI64, NodeId, NodeType, ParamName, VlimoError};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AssetRef {
    pub node_id: NodeId,
    pub kind: AssetKind,
    pub sha256: [u8; 32],
    pub byte_len: i64,
    pub asset_schema_version: u32,
}

pub fn h_from_sha256(d: &[u8; 32]) -> [i64; 4] {
    let mut h = [0i64; 4];
    for i in 0..4 {
        let seg: [u8; 8] = d[8 * i..8 * i + 8].try_into().expect("8 bytes");
        h[i] = i64::from_be_bytes(seg);
    }
    h
}

pub fn sha256_from_h(h: &[i64; 4]) -> [u8; 32] {
    let mut d = [0u8; 32];
    for i in 0..4 {
        d[8 * i..8 * i + 8].copy_from_slice(&h[i].to_be_bytes());
    }
    d
}

pub fn hex64(d: &[u8; 32]) -> String {
    let mut s = String::with_capacity(64);
    for b in d {
        s.push_str(&format!("{b:02x}"));
    }
    s
}

pub fn hash_hex(d: &[u8; 32]) -> String {
    format!("0x{}", hex64(d))
}

/// 由 (kind, sha256, byte_len) 构造 Asset 节点 7 键参数（唯一生成点）。
pub fn asset_params(
    kind: AssetKind,
    sha256: [u8; 32],
    byte_len: i64,
) -> Result<BTreeMap<ParamName, LeI64>, VlimoError> {
    if !(1..=ASSET_MAX_BYTES).contains(&byte_len) {
        return Err(VlimoError::ParamType);
    }
    let h = h_from_sha256(&sha256);
    let mut params = BTreeMap::new();
    params.insert(CanonStr::new("av"), LeI64::new(1));
    params.insert(CanonStr::new("h0"), LeI64::new(h[0]));
    params.insert(CanonStr::new("h1"), LeI64::new(h[1]));
    params.insert(CanonStr::new("h2"), LeI64::new(h[2]));
    params.insert(CanonStr::new("h3"), LeI64::new(h[3]));
    params.insert(CanonStr::new("kind"), LeI64::new(kind as i64));
    params.insert(CanonStr::new("len"), LeI64::new(byte_len));
    Ok(params)
}

/// 由已应用 Asset 节点参数重建 AssetRef（键集合/单键约束校验复用 world 单一实现）。
pub fn decode_asset_ref(
    node_id: NodeId,
    params: &BTreeMap<ParamName, LeI64>,
) -> Result<AssetRef, VlimoError> {
    NodeType::validate_params(NodeType::Asset, params)?;
    let get = |k: &str| -> Result<i64, VlimoError> {
        params
            .get(&CanonStr::new(k))
            .map(|v| v.value())
            .ok_or(VlimoError::ParamType)
    };
    let av = get("av")?;
    let kind = AssetKind::from_code(get("kind")?)?;
    let byte_len = get("len")?;
    let h = [get("h0")?, get("h1")?, get("h2")?, get("h3")?];
    if av != 1 || !(1..=ASSET_MAX_BYTES).contains(&byte_len) {
        return Err(VlimoError::ParamType);
    }
    Ok(AssetRef {
        node_id,
        kind,
        sha256: sha256_from_h(&h),
        byte_len,
        asset_schema_version: av as u32,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};
    #[test]
    fn h_formula_roundtrip_and_vectors() {
        let vectors: [(&[u8], [i64; 4]); 2] = [
            (b"", [-2039914840885289964, -7278955230309402332, 2859295262623109964, -6587190536697628587]),
            (b"abc", [-5010229573455851542, 4702110809750118947, -5763655742878418276, -5471592751118150227]),
        ];
        for (raw, expected) in vectors {
            let d: [u8; 32] = Sha256::digest(raw).into();
            assert_eq!(h_from_sha256(&d), expected);
            assert_eq!(sha256_from_h(&expected), d);
        }
        let d: [u8; 32] = Sha256::digest(b"f5").into();
        let params = asset_params(AssetKind::Png, d, 67).unwrap();
        assert_eq!(params.len(), 7);
        let r = decode_asset_ref(NodeId::new("n1"), &params).unwrap();
        assert_eq!(r.sha256, d);
        assert_eq!(r.kind, AssetKind::Png);
        assert_eq!(r.byte_len, 67);
        assert_eq!(r.asset_schema_version, 1);
    }
    #[test]
    fn param_key_order_is_utf8() {
        let d = [0u8; 32];
        let p = asset_params(AssetKind::Gltf, d, 1).unwrap();
        let keys: Vec<&str> = p.keys().map(|k| k.as_str()).collect();
        assert_eq!(keys, vec!["av", "h0", "h1", "h2", "h3", "kind", "len"]);
    }
}
