//! 可复现创作包 DTO（10 键）与只读校验/回放（docs/73 §7.6~§7.8、docs/75 §4.3/§4.4）。
//! `verify_bundle_bytes` / `replay_bundle_bytes` 为纯字节函数：零 World 依赖、零写盘、零临时文件。
use crate::base64::decode_strict;
use crate::digest::FormatDigest;
use crate::hash::{bundle_hash, manifest_hash, BundlePreimage, ManifestPreimage};
use crate::kind::AssetKind;
use crate::limits::{ASSET_MAX_BYTES, MAX_ASSET_NODES, MAX_BUNDLE_BYTES};
use crate::manifest::{is_hash_hex, parse_hash_hex, Manifest, ManifestAsset};
use crate::refs::decode_asset_ref;
use crate::report::{BundleFailure, BundleReport, BundleVerifyChecks, ReplayReport};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use vibeloom_world::{
    decode_snapshot, genesis_hash, Event, EventJson, EventLog, LogicalHash, NodeType, VlimoError,
    World,
};

/// snapshot 信封（3 键，声明序 = JSON 键序）。
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BundleSnapshot {
    pub format_version: u32,
    pub encoding: String,
    pub data: String,
}

/// bundle `assets[]` 元素（4 键，声明序 = JSON 键序）。
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BundleAsset {
    pub sha256: String,
    pub byte_len: i64,
    pub encoding: String,
    pub data: String,
}

/// bundle `render_settings`（2 键，可选、不进哈希）。
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BundleRenderSettings {
    pub backend_hint: String,
    pub background: [i64; 3],
}

impl BundleRenderSettings {
    pub fn default_deterministic() -> Self {
        Self { backend_hint: "auto".to_string(), background: [0, 0, 0] }
    }
    pub fn validate(&self) -> Result<(), VlimoError> {
        if !matches!(self.backend_hint.as_str(), "auto" | "webgpu" | "webgl2" | "fallback") {
            return Err(VlimoError::SchemaInvalid);
        }
        if self.background.iter().any(|c| !(0..=255).contains(c)) {
            return Err(VlimoError::SchemaInvalid);
        }
        Ok(())
    }
}

/// bundle DTO（10 顶层键；前 8 键进 `bundle_hash`，`render_settings` 可缺省，`bundle_hash` 为自身）。
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bundle {
    pub format_version: u32,
    pub bundle_schema_version: u32,
    pub world_schema_version: u32,
    pub snapshot: BundleSnapshot,
    pub events: Vec<EventJson>,
    pub event_chain_head: String,
    pub asset_manifest: Manifest,
    pub assets: Vec<BundleAsset>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub render_settings: Option<BundleRenderSettings>,
    pub bundle_hash: String,
}

/// canonical JSON（紧凑、声明序；无末尾 LF）。
pub fn bundle_json(b: &Bundle) -> Result<String, VlimoError> {
    serde_json::to_string(b).map_err(|_| VlimoError::SchemaInvalid)
}

/// 带末尾单个 LF 的 bundle 文件字节。
pub fn bundle_file_bytes(b: &Bundle) -> Result<Vec<u8>, VlimoError> {
    let mut out = bundle_json(b)?.into_bytes();
    out.push(b'\n');
    Ok(out)
}

fn validate_event_json(e: &EventJson) -> Result<(), VlimoError> {
    if !matches!(
        e.event_type.as_str(),
        "TXN_APPLIED" | "TICK_HASH" | "RESTORE" | "VALIDATE" | "REJECTED" | "BUDGET"
    ) {
        return Err(VlimoError::SchemaInvalid);
    }
    if !matches!(e.validate_result.as_str(), "PASS" | "FAIL") {
        return Err(VlimoError::SchemaInvalid);
    }
    for h in [&e.input_digest, &e.hash_before, &e.hash_after, &e.chain_hash] {
        if !is_hash_hex(h) {
            return Err(VlimoError::SchemaInvalid);
        }
    }
    if let Some(sid) = &e.restore_source_sid {
        if !crate::manifest::is_canon_id(sid) {
            return Err(VlimoError::SchemaInvalid);
        }
    }
    for s in e.cmd_ids.iter().chain(e.affected_nodes.iter()) {
        if !crate::manifest::is_canon_id(s) {
            return Err(VlimoError::SchemaInvalid);
        }
    }
    Ok(())
}

/// L0 + L1（结构/体量/规范化/版本/排序/快照容器）→ L2（6 项摘要与跨键绑定）。
pub fn verify_bundle_bytes(bundle: &[u8]) -> Result<BundleReport, BundleFailure> {
    let fail = BundleFailure::plain;
    // L1-1 体量与可读（文件层由 CLI 亦可判，此处为纯字节入口守卫）
    if bundle.is_empty() {
        return Err(fail(VlimoError::SchemaInvalid));
    }
    if bundle.len() > MAX_BUNDLE_BYTES {
        return Err(fail(VlimoError::BudgetExceeded));
    }
    // L1-2/3/4 UTF-8 + JSON + 键集合闭合 + 类型/整数值域
    let b: Bundle = serde_json::from_slice(bundle).map_err(|_| fail(VlimoError::SchemaInvalid))?;
    // L1-4 hex 正则前置（不得只依赖 LogicalHash::from_hex，docs/75 §6.4）
    if !is_hash_hex(&b.bundle_hash) || !is_hash_hex(&b.asset_manifest.manifest_hash) {
        return Err(fail(VlimoError::SchemaInvalid));
    }
    // L1-5 base64 严格
    decode_strict(&b.snapshot.data).map_err(|_| fail(VlimoError::SchemaInvalid))?;
    for a in &b.assets {
        decode_strict(&a.data).map_err(|_| fail(VlimoError::SchemaInvalid))?;
    }
    // L1-6 规范化断言（拦缩进/重排/重复键/浮点 token/CRLF/多 LF）
    let canonical = bundle_file_bytes(&b).map_err(|_| fail(VlimoError::SchemaInvalid))?;
    if canonical.as_slice() != bundle {
        return Err(fail(VlimoError::SchemaInvalid));
    }
    // L1-7 版本准入
    if b.format_version != 1 || b.asset_manifest.format_version != 1 {
        return Err(fail(VlimoError::SchemaInvalid));
    }
    if b.bundle_schema_version != 1
        || b.asset_manifest.manifest_schema_version != 1
        || !vibeloom_world::SCHEMA_VERSION_SUPPORTED.contains(&b.world_schema_version)
    {
        return Err(fail(VlimoError::SchemaVersionUnsupported));
    }
    // L1-8 计数、形态、排序与唯一性
    b.asset_manifest.validate_structure().map_err(fail)?;
    if !is_hash_hex(&b.event_chain_head) {
        return Err(fail(VlimoError::SchemaInvalid));
    }
    if b.snapshot.format_version != 1 || b.snapshot.encoding != "base64" {
        return Err(fail(VlimoError::SchemaInvalid));
    }
    if b.assets.len() > MAX_ASSET_NODES {
        return Err(fail(VlimoError::BudgetExceeded));
    }
    let mut prev_sha: Option<[u8; 32]> = None;
    for a in &b.assets {
        if a.encoding != "base64" || !(1..=ASSET_MAX_BYTES).contains(&a.byte_len) {
            return Err(fail(VlimoError::SchemaInvalid));
        }
        let d = parse_hash_hex(&a.sha256)?;
        if let Some(p) = prev_sha {
            if d <= p {
                return Err(fail(VlimoError::SchemaInvalid));
            }
        }
        prev_sha = Some(d);
    }
    for (i, e) in b.events.iter().enumerate() {
        if e.seq != (i + 1) as u64 {
            return Err(fail(VlimoError::SchemaInvalid));
        }
        validate_event_json(e)?;
    }
    if let Some(rs) = &b.render_settings {
        rs.validate()?;
    }
    // L1-9 集合互含
    let m_shas: BTreeSet<[u8; 32]> = b
        .asset_manifest
        .assets
        .iter()
        .map(|a| a.sha256_bytes())
        .collect::<Result<_, _>>()?;
    let b_shas: BTreeSet<[u8; 32]> = b
        .assets
        .iter()
        .map(|a| parse_hash_hex(&a.sha256))
        .collect::<Result<_, _>>()?;
    if m_shas != b_shas || b.assets.len() != b_shas.len() {
        return Err(fail(VlimoError::SchemaInvalid));
    }
    // L1-10 快照容器（VLSNAP1 + format_version + 尾部 SHA256 + postcard）
    let snap_bytes = decode_strict(&b.snapshot.data).map_err(|_| fail(VlimoError::SchemaInvalid))?;
    let payload = decode_snapshot(&snap_bytes).map_err(|_| fail(VlimoError::RestoreFail))?;
    if payload.schema_version.value() != b.world_schema_version {
        return Err(fail(VlimoError::SchemaInvalid));
    }

    // ---- L2：失败定位优先「最具体项」 ----
    // 1. blobs
    let by_sha: BTreeMap<[u8; 32], &ManifestAsset> = b
        .asset_manifest
        .assets
        .iter()
        .map(|a| Ok((a.sha256_bytes()?, a)))
        .collect::<Result<_, VlimoError>>()?;
    for a in &b.assets {
        let d = parse_hash_hex(&a.sha256)?;
        let decoded = decode_strict(&a.data).map_err(|_| fail(VlimoError::SchemaInvalid))?;
        let actual: [u8; 32] = Sha256::digest(&decoded).into();
        if decoded.len() as i64 != a.byte_len || actual != d {
            return Err(BundleFailure::blob(&a.sha256));
        }
        let Some(ma) = by_sha.get(&d) else {
            return Err(fail(VlimoError::SchemaInvalid));
        };
        let kind = AssetKind::from_code_name(&ma.kind)?;
        match FormatDigest::from_bytes(kind, &decoded) {
            Ok(derived) if derived == ma.format_digest => {}
            _ => return Err(BundleFailure::blob(&a.sha256)),
        }
    }
    // 2. manifest_hash
    let mpre = ManifestPreimage {
        format_version: b.asset_manifest.format_version,
        manifest_schema_version: b.asset_manifest.manifest_schema_version,
        world_schema_version: b.asset_manifest.world_schema_version,
        source_hash: &b.asset_manifest.source_hash,
        asset_count: b.asset_manifest.asset_count,
        assets: &b.asset_manifest.assets,
    };
    if manifest_hash(&mpre)?.to_hex() != b.asset_manifest.manifest_hash {
        return Err(BundleFailure::at(VlimoError::HashMismatch, "manifest_hash"));
    }
    // 3. snapshot_hash
    let world = World::from_payload(&payload).map_err(|e| {
        if e == VlimoError::HashMismatch {
            BundleFailure::at(VlimoError::HashMismatch, "snapshot_hash")
        } else {
            fail(e)
        }
    })?;
    if world.hash() != payload.logical_hash {
        return Err(BundleFailure::at(VlimoError::HashMismatch, "snapshot_hash"));
    }
    // 4. asset_refs
    let mut snap_refs: BTreeMap<String, (String, [u8; 32], i64, u32)> = BTreeMap::new();
    for (id, node) in &world.nodes {
        if node.kind == NodeType::Asset {
            let r = decode_asset_ref(id.clone(), &node.params)?;
            snap_refs.insert(
                id.as_str().to_string(),
                (r.kind.code_name().to_string(), r.sha256, r.byte_len, r.asset_schema_version),
            );
        }
    }
    let manifest_refs: BTreeMap<String, (String, [u8; 32], i64, u32)> = b
        .asset_manifest
        .assets
        .iter()
        .map(|a| {
            Ok((
                a.node_id.clone(),
                (a.kind.clone(), a.sha256_bytes()?, a.byte_len, a.asset_schema_version),
            ))
        })
        .collect::<Result<_, VlimoError>>()?;
    if snap_refs != manifest_refs {
        return Err(BundleFailure::at(VlimoError::HashMismatch, "asset_refs"));
    }
    // 5. event_chain
    let events: Vec<Event> = b
        .events
        .iter()
        .map(Event::try_from)
        .collect::<Result<_, _>>()
        .map_err(|_| fail(VlimoError::SchemaInvalid))?;
    if EventLog::verify_chain(&events).is_some() {
        return Err(BundleFailure::at(VlimoError::HashMismatch, "event_chain"));
    }
    let head = events
        .last()
        .map(|e| e.chain_hash.to_hex())
        .unwrap_or_else(|| genesis_hash().to_hex());
    if head != b.event_chain_head {
        return Err(BundleFailure::at(VlimoError::HashMismatch, "event_chain"));
    }
    // 6. bundle_hash
    let bpre = BundlePreimage {
        format_version: b.format_version,
        bundle_schema_version: b.bundle_schema_version,
        world_schema_version: b.world_schema_version,
        snapshot: &b.snapshot,
        events: &b.events,
        event_chain_head: &b.event_chain_head,
        asset_manifest: &b.asset_manifest,
        assets: &b.assets,
    };
    if bundle_hash(&bpre)?.to_hex() != b.bundle_hash {
        return Err(BundleFailure::at(VlimoError::HashMismatch, "bundle_hash"));
    }

    Ok(BundleReport {
        verified: true,
        bundle_hash: b.bundle_hash,
        manifest_hash: b.asset_manifest.manifest_hash,
        asset_count: b.asset_manifest.asset_count,
        event_count: b.events.len() as u32,
        world_schema_version: b.world_schema_version,
        checks: BundleVerifyChecks {
            bundle_hash: true,
            manifest_hash: true,
            event_chain: true,
            blobs: true,
            asset_refs: true,
            snapshot_hash: true,
        },
    })
}

/// 同一 `verify_bundle_bytes` 通过后，内存隔离重建 `World::from_payload` 并比对 `--expect`。
pub fn replay_bundle_bytes(
    bundle: &[u8],
    expect: Option<&LogicalHash>,
) -> Result<ReplayReport, BundleFailure> {
    let report = verify_bundle_bytes(bundle)?;
    let b: Bundle = serde_json::from_slice(bundle)
        .map_err(|_| BundleFailure::plain(VlimoError::SchemaInvalid))?;
    let snap_bytes = decode_strict(&b.snapshot.data)
        .map_err(|_| BundleFailure::plain(VlimoError::SchemaInvalid))?;
    let payload = decode_snapshot(&snap_bytes)
        .map_err(|_| BundleFailure::plain(VlimoError::RestoreFail))?;
    let world = World::from_payload(&payload)
        .map_err(|_| BundleFailure::at(VlimoError::HashMismatch, "snapshot_hash"))?;
    let rebuilt = world.hash().to_hex();
    if let Some(e) = expect {
        let expected = e.to_hex();
        if expected != rebuilt {
            return Err(BundleFailure::expect(rebuilt, expected));
        }
    }
    Ok(ReplayReport {
        rebuilt_hash: rebuilt,
        expected: expect.map(|e| e.to_hex()),
        matched: true,
        event_count: report.event_count,
        asset_count: report.asset_count,
        world_schema_version: report.world_schema_version,
        isolated: true,
    })
}
