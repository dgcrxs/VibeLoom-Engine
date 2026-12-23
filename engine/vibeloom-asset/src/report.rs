//! F5 输入/输出 DTO 与报告类型（docs/75 §2.3/§5.2、docs/73 §8.3）。
//! 所有回执结构字段声明序 = CLI 成功 `data` 键序（冻结 `A-75-05`）。
use crate::digest::FormatDigest;
use crate::kind::AssetKind;
use crate::manifest::Manifest;
use serde::Serialize;
use std::path::PathBuf;
use vibeloom_world::VlimoError;

/// `asset list` 的 `assets[]` 元素（6 键，恒省略 format_digest）。
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct AssetLedgerRow {
    pub node_id: String,
    pub kind: String,
    pub sha256: String,
    pub byte_len: i64,
    pub asset_schema_version: u32,
    pub blob_present: bool,
}

/// `asset list` 成功 `data`（2 键）。
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct AssetLedger {
    pub asset_count: u32,
    pub assets: Vec<AssetLedgerRow>,
}

/// `asset_import` 入参：只带外部输入，不携带 node_id/av/sha256。
#[derive(Clone, Debug)]
pub struct AssetImportRequest {
    pub file: PathBuf,
    pub kind_hint: Option<AssetKind>,
}

/// `asset import` 成功 `data`（11 键，`cmd_id` 去重时省略）。
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct AssetImportReceipt {
    pub asset_id: String,
    pub kind: String,
    pub sha256: String,
    pub byte_len: i64,
    pub asset_schema_version: u32,
    pub format_digest: FormatDigest,
    pub deduped: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cmd_id: Option<String>,
    pub status: String,
    pub world_hash: String,
    pub assets_dir: String,
}

/// `asset_export_bytes` 返回：原始字节（不加 LF）+ 元数据（`bytes` 不进 data）。
#[derive(Clone, Debug)]
pub struct AssetExportBytes {
    pub asset_id: String,
    pub kind: String,
    pub sha256: String,
    pub byte_len: i64,
    pub bytes: Vec<u8>,
}

/// `asset_manifest` 返回：完整 manifest DTO + canonical 字节（无末尾 LF）。
#[derive(Clone, Debug)]
pub struct ManifestReport {
    pub manifest: Manifest,
    pub json: String,
}

/// `bundle_export` 返回：回执字段（序列化 = 成功 `data` 10 键）+ 文件字节（`json` 不进 data）。
#[derive(Clone, Debug, Serialize)]
pub struct BundleExportBytes {
    pub bundle_hash: String,
    pub manifest_hash: String,
    pub world_schema_version: u32,
    pub source_hash: String,
    pub event_count: u32,
    pub asset_count: u32,
    pub bundle_bytes: u64,
    pub out: String,
    pub format_version: u32,
    pub bundle_schema_version: u32,
    #[serde(skip)]
    pub json: String,
}

/// `bundle verify` 成功 `data.checks`（6 键，键序冻结 `A-75-02`）。
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
pub struct BundleVerifyChecks {
    pub bundle_hash: bool,
    pub manifest_hash: bool,
    pub event_chain: bool,
    pub blobs: bool,
    pub asset_refs: bool,
    pub snapshot_hash: bool,
}

impl BundleVerifyChecks {
    pub fn all_true(&self) -> bool {
        self.bundle_hash
            && self.manifest_hash
            && self.event_chain
            && self.blobs
            && self.asset_refs
            && self.snapshot_hash
    }
}

/// `bundle verify` 成功 `data`（7 键）。
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct BundleReport {
    pub verified: bool,
    pub bundle_hash: String,
    pub manifest_hash: String,
    pub asset_count: u32,
    pub event_count: u32,
    pub world_schema_version: u32,
    pub checks: BundleVerifyChecks,
}

/// `bundle replay` 成功 `data`（7 键，`expected` 仅给 --expect 时存在）。
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct ReplayReport {
    pub rebuilt_hash: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expected: Option<String>,
    pub matched: bool,
    pub event_count: u32,
    pub asset_count: u32,
    pub world_schema_version: u32,
    pub isolated: bool,
}

/// `verify_bundle_bytes` / `replay_bundle_bytes` 的失败载荷，承载 L2 定位或 replay expect 数据。
#[derive(Clone, Debug)]
pub struct BundleFailure {
    pub error: VlimoError,
    /// L2 6 项定位优先序中的首个失败 locator（或 `blob:<0x sha256>`）。
    pub failed: Option<&'static str>,
    /// `blob:<0x sha256>` 的动态 locator（由 blob 摘要失败填充）。
    pub blob_locator: Option<String>,
    /// replay `--expect` 不符时的 rebuilt_hash。
    pub rebuilt_hash: Option<String>,
    /// replay `--expect` 不符时的 expected。
    pub expected: Option<String>,
}

impl From<VlimoError> for BundleFailure {
    fn from(error: VlimoError) -> Self {
        Self::plain(error)
    }
}

impl BundleFailure {
    pub fn plain(error: VlimoError) -> Self {
        Self {
            error,
            failed: None,
            blob_locator: None,
            rebuilt_hash: None,
            expected: None,
        }
    }
    pub fn at(error: VlimoError, locator: &'static str) -> Self {
        Self {
            error,
            failed: Some(locator),
            blob_locator: None,
            rebuilt_hash: None,
            expected: None,
        }
    }
    pub fn blob(sha: &str) -> Self {
        Self {
            error: VlimoError::HashMismatch,
            failed: None,
            blob_locator: Some(format!("blob:{sha}")),
            rebuilt_hash: None,
            expected: None,
        }
    }
    pub fn expect(rebuilt: String, expected: String) -> Self {
        Self {
            error: VlimoError::HashMismatch,
            failed: None,
            blob_locator: None,
            rebuilt_hash: Some(rebuilt),
            expected: Some(expected),
        }
    }
    /// CLI `fail_data` 使用的 `failed` 字符串（静态或动态 blob locator）。
    pub fn failed_locator(&self) -> Option<String> {
        self.blob_locator
            .clone()
            .or_else(|| self.failed.map(|s| s.to_string()))
    }
}
