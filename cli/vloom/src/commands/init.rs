use crate::output::{fail_error, fail_with, succeed};
use serde_json::json;
use std::path::Path;
use vibeloom_contract::Contract;
use vibeloom_world::VlimoError;

pub fn run(root: &Path, seed: i64, schema_version: u32, pretty: bool) -> ! {
    // 版本入参校验先于落盘：越界 → ERR_SCHEMA_INVALID（exit 2），且不创建任何目录
    match Contract::init_with_schema_version(root, seed as u64, schema_version) {
        Ok(c) => succeed("OK", json!({
            "world_id": format!("w-{:04x}", (seed as u32) ^ 0x7f3a),
            "hash": c.world.hash().to_hex(),
            "schema_version": c.world.schema_version.value(),
        }), pretty),
        Err(VlimoError::SchemaInvalid) if !(1..=2).contains(&schema_version) => {
            fail_with("ERR_SCHEMA_INVALID", "ERR_SCHEMA_INVALID", 2, pretty);
        }
        Err(e) => fail_error(e, pretty),
    }
}
