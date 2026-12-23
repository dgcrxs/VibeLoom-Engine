//! F5 `vloom asset` 4 子命令（docs/75 §3）。
//! 写盘归属 CLI：`--out` 复用 `guard_out_path` + `write_export_bytes`；资产库 blob 写仅在 `asset_import`。
//! 成功 `data` 键序冻结（A-75-05）：一律传声明序 DTO 给 `succeed`，不经过 `serde_json::Value`。
use crate::commands::frame::{guard_out_path, write_export_bytes};
use crate::commands::open;
use crate::output::{fail_data, fail_error, succeed};
use serde::Serialize;
use serde_json::json;
use std::path::Path;
use vibeloom_asset::{
    decode_asset_ref, manifest_file_bytes, AssetImportRequest, AssetKind, AssetStore, Manifest,
};
use vibeloom_contract::{asset::manifest_for, AssetApi};
use vibeloom_world::{NodeId, NodeType, VlimoError};

#[derive(Serialize)]
struct AssetExportData {
    asset_id: String,
    kind: String,
    sha256: String,
    byte_len: i64,
    out: String,
    verified: bool,
}

#[derive(Serialize)]
struct AssetManifestData {
    manifest_hash: String,
    asset_count: u32,
    source_hash: String,
    world_schema_version: u32,
    manifest_schema_version: u32,
    format_version: u32,
    out: String,
    manifest: Manifest,
}

pub fn import_cmd(
    root: &Path,
    seed: Option<i64>,
    budget: Option<u32>,
    file: &Path,
    kind: Option<&str>,
    pretty: bool,
) -> ! {
    // ② --file 非空 + --kind 字面量合法（严格小写）
    if file.as_os_str().is_empty() {
        fail_error(VlimoError::ParamType, pretty);
    }
    let kind_hint = match kind {
        Some(s) => match AssetKind::from_code_name(s) {
            Ok(k) => Some(k),
            Err(_) => fail_error(VlimoError::ParamType, pretty),
        },
        None => None,
    };
    match open(root, seed, budget).and_then(|mut c| {
        c.asset_import(&AssetImportRequest {
            file: file.to_path_buf(),
            kind_hint,
        })
    }) {
        Ok(receipt) => succeed("ASSET_OK", receipt, pretty),
        Err(e) => fail_error(e, pretty),
    }
}

pub fn list_cmd(root: &Path, seed: Option<i64>, budget: Option<u32>, pretty: bool) -> ! {
    match open(root, seed, budget).and_then(|c| c.asset_ledger()) {
        Ok(ledger) => succeed("ASSET_OK", ledger, pretty),
        Err(e) => fail_error(e, pretty),
    }
}

pub fn export_cmd(
    root: &Path,
    seed: Option<i64>,
    budget: Option<u32>,
    id: &str,
    out: &Path,
    pretty: bool,
) -> ! {
    // ② 路径守卫先于任何求值/落盘
    if let Err(e) = guard_out_path(root, out) {
        fail_error(e, pretty);
    }
    let r: Result<AssetExportData, VlimoError> = (|| {
        let c = open(root, seed, budget)?;
        let node_id = NodeId::new(id);
        let exported = match c.asset_export_bytes(&node_id) {
            Ok(v) => v,
            Err(VlimoError::HashMismatch) => {
                let failed = c
                    .world
                    .nodes
                    .get(&node_id)
                    .filter(|n| n.kind == NodeType::Asset)
                    .and_then(|n| decode_asset_ref(node_id.clone(), &n.params).ok())
                    .map(|r| format!("blob:{}", vibeloom_asset::hash_hex(&r.sha256)))
                    .unwrap_or_else(|| "blob".to_string());
                fail_data(
                    "HASH_MISMATCH",
                    "asset blob digest mismatch",
                    json!({ "failed": failed }),
                    6,
                    pretty,
                );
            }
            Err(e) => return Err(e),
        };
        // 原始字节写盘（不加 LF）
        write_export_bytes(out, &exported.bytes)?;
        Ok(AssetExportData {
            asset_id: exported.asset_id,
            kind: exported.kind,
            sha256: exported.sha256,
            byte_len: exported.byte_len,
            out: out.display().to_string(),
            verified: true,
        })
    })();
    match r {
        Ok(data) => succeed("ASSET_OK", data, pretty),
        Err(e) => fail_error(e, pretty),
    }
}

pub fn manifest_cmd(
    root: &Path,
    seed: Option<i64>,
    budget: Option<u32>,
    out: &Path,
    pretty: bool,
) -> ! {
    if let Err(e) = guard_out_path(root, out) {
        fail_error(e, pretty);
    }
    let r: Result<AssetManifestData, VlimoError> = (|| {
        let c = open(root, seed, budget)?;
        let store = AssetStore::from_store(&c.store);
        let report = match manifest_for(&c.world, &store) {
            Ok(v) => v,
            Err(f) => {
                if f.error == VlimoError::HashMismatch {
                    if let Some(locator) = f.failed {
                        fail_data(
                            "HASH_MISMATCH",
                            "asset blob digest mismatch",
                            json!({ "failed": locator }),
                            6,
                            pretty,
                        );
                    }
                }
                return Err(f.error);
            }
        };
        let file = manifest_file_bytes(&report.manifest).map_err(|_| VlimoError::BudgetExceeded)?;
        write_export_bytes(out, &file)?;
        let m = report.manifest;
        Ok(AssetManifestData {
            manifest_hash: m.manifest_hash.clone(),
            asset_count: m.asset_count,
            source_hash: m.source_hash.clone(),
            world_schema_version: m.world_schema_version,
            manifest_schema_version: m.manifest_schema_version,
            format_version: m.format_version,
            out: out.display().to_string(),
            manifest: m,
        })
    })();
    match r {
        Ok(data) => succeed("ASSET_OK", data, pretty),
        Err(e) => fail_error(e, pretty),
    }
}
