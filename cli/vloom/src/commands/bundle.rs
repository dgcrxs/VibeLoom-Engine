//! F5 `vloom bundle` 3 子命令（docs/75 §4）。
//! `verify` / `replay` **忽略 `--world`**：本模块不调用 `crate::commands::open` 或 `Contract::open`，
//! 直接调用纯字节自由函数 `verify_bundle_bytes` / `replay_bundle_bytes`，零写盘、零临时文件。
use crate::commands::frame::{guard_out_path, write_export_bytes};
use crate::commands::open;
use crate::output::{fail_data, fail_error, succeed};
use serde::Serialize;
use serde_json::json;
use std::fs;
use std::path::Path;
use vibeloom_asset::{is_hash_hex, replay_bundle_bytes, verify_bundle_bytes, MAX_BUNDLE_BYTES};
use vibeloom_contract::BundleApi;
use vibeloom_world::{LogicalHash, VlimoError};

#[derive(Serialize)]
struct BundleExportData {
    bundle_hash: String,
    manifest_hash: String,
    world_schema_version: u32,
    source_hash: String,
    event_count: u32,
    asset_count: u32,
    bundle_bytes: u64,
    out: String,
    format_version: u32,
    bundle_schema_version: u32,
}

/// L0 文件层：普通文件、非空、体量上限（仅只读 `--bundle`）。
fn read_bundle_file(bundle: &Path) -> Result<Vec<u8>, VlimoError> {
    let md = fs::metadata(bundle).map_err(|_| VlimoError::RestoreFail)?;
    if !md.is_file() {
        return Err(VlimoError::RestoreFail);
    }
    if md.len() == 0 {
        return Err(VlimoError::SchemaInvalid);
    }
    if md.len() > MAX_BUNDLE_BYTES as u64 {
        return Err(VlimoError::BudgetExceeded);
    }
    fs::read(bundle).map_err(|_| VlimoError::RestoreFail)
}

pub fn export_cmd(
    root: &Path,
    seed: Option<i64>,
    budget: Option<u32>,
    out: &Path,
    pretty: bool,
) -> ! {
    if let Err(e) = guard_out_path(root, out) {
        fail_error(e, pretty);
    }
    let r: Result<BundleExportData, VlimoError> = (|| {
        let c = open(root, seed, budget)?;
        let exported = c.bundle_export()?;
        write_export_bytes(out, exported.json.as_bytes())?;
        Ok(BundleExportData {
            bundle_hash: exported.bundle_hash,
            manifest_hash: exported.manifest_hash,
            world_schema_version: exported.world_schema_version,
            source_hash: exported.source_hash,
            event_count: exported.event_count,
            asset_count: exported.asset_count,
            bundle_bytes: exported.bundle_bytes,
            out: out.display().to_string(),
            format_version: exported.format_version,
            bundle_schema_version: exported.bundle_schema_version,
        })
    })();
    match r {
        Ok(data) => succeed("BUNDLE_OK", data, pretty),
        Err(e) => fail_error(e, pretty),
    }
}

pub fn verify_cmd(bundle: &Path, pretty: bool) -> ! {
    let bytes = match read_bundle_file(bundle) {
        Ok(b) => b,
        Err(e) => fail_error(e, pretty),
    };
    match verify_bundle_bytes(&bytes) {
        Ok(report) => succeed("BUNDLE_OK", report, pretty),
        Err(f) => {
            if let Some(locator) = f.failed_locator() {
                fail_data(
                    "HASH_MISMATCH",
                    "bundle asset digest mismatch",
                    json!({ "verified": false, "failed": locator }),
                    6,
                    pretty,
                );
            }
            fail_error(f.error, pretty);
        }
    }
}

pub fn replay_cmd(bundle: &Path, expect: Option<&str>, pretty: bool) -> ! {
    let expected = match expect {
        Some(s) => {
            if !is_hash_hex(s) {
                fail_error(VlimoError::ParamType, pretty);
            }
            match LogicalHash::from_hex(s) {
                Ok(h) => Some(h),
                Err(_) => fail_error(VlimoError::ParamType, pretty),
            }
        }
        None => None,
    };
    let bytes = match read_bundle_file(bundle) {
        Ok(b) => b,
        Err(e) => fail_error(e, pretty),
    };
    match replay_bundle_bytes(&bytes, expected.as_ref()) {
        Ok(report) => succeed("BUNDLE_OK", report, pretty),
        Err(f) => {
            let locator = f.failed_locator();
            if let (Some(rebuilt), Some(exp)) = (f.rebuilt_hash, f.expected) {
                fail_data(
                    "HASH_MISMATCH",
                    "rebuilt hash does not match --expect",
                    json!({ "rebuilt_hash": rebuilt, "expected": exp }),
                    6,
                    pretty,
                );
            }
            if let Some(locator) = locator {
                fail_data(
                    "HASH_MISMATCH",
                    "bundle asset digest mismatch",
                    json!({ "verified": false, "failed": locator }),
                    6,
                    pretty,
                );
            }
            fail_error(f.error, pretty);
        }
    }
}
