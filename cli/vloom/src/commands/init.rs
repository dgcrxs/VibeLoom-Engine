use crate::output::{fail_error, succeed};
use serde_json::json;
use std::path::Path;
use vibeloom_contract::Contract;

pub fn run(root: &Path, seed: i64, pretty: bool) -> ! {
    match Contract::init(root, seed as u64) {
        Ok(c) => succeed("OK", json!({
            "world_id": format!("w-{:04x}", (seed as u32) ^ 0x7f3a),
            "hash": c.world.hash().to_hex(),
            "schema_version": c.world.schema_version.value(),
        }), pretty),
        Err(e) => fail_error(e, pretty),
    }
}
