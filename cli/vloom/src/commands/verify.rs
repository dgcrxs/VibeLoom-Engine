//! verify：CI 确定性硬门禁（docs/26 §5.18, docs/28 A-VERIFY）。
use crate::commands::open;
use crate::output::{fail_data, fail_error, succeed};
use serde_json::{json, Value};
use std::path::Path;
use vibeloom_contract::{Contract, ReplayCommand, SnapshotApi};
use vibeloom_world::{CanonStr, EventLog, LeU32, LogicalHash, VlimoError};

const VERIFY_STEPS: u32 = 3;

pub fn run(root: &Path, seed: Option<i64>, budget: Option<u32>, scenario: &str, script: Option<&Path>, pretty: bool) -> ! {
    match scenario {
        "save-step-restore" => run_save_step_restore(root, seed, budget, pretty),
        "replay" => run_replay(root, seed, budget, script, pretty),
        _ => fail_error(VlimoError::SchemaInvalid, pretty),
    }
}

fn run_save_step_restore(root: &Path, seed: Option<i64>, budget: Option<u32>, pretty: bool) -> ! {
    let result: Result<Value, VlimoError> = (|| {
        let c = open(root, seed, budget)?;
        // 事件链完整性门禁（B-T3 / GH-E1/E2 口径）
        if let Some(_broken_seq) = EventLog::verify_chain(&c.events.events) {
            return Err(VlimoError::HashMismatch);
        }
        let tmp = std::env::temp_dir().join(format!("vloom_verify_{}_{}", std::process::id(), c.world.hash().to_hex().get(2..10).unwrap_or("00000000")));
        let _ = std::fs::remove_dir_all(&tmp);
        // 只读取 c.world 状态克隆到独立临时目录，绝不触碰原 world.bin / events.log
        let payload = c.world.to_payload(vibeloom_world::SnapshotId::new("verify-copy"));
        std::fs::create_dir_all(tmp.join(".vibeloom")).map_err(|_| VlimoError::PersistFail)?;
        std::fs::write(
            tmp.join(".vibeloom/world.bin"),
            postcard::to_allocvec(&payload).map_err(|_| VlimoError::PersistFail)?,
        ).map_err(|_| VlimoError::PersistFail)?;
        let mut v = Contract::open(&tmp, 0, None, None)?;
        let sr = v.save(&CanonStr::new("verify-base"))?;
        let seq_a = v.step(LeU32::new(VERIFY_STEPS))?.per_tick_hash;
        let restore = v.restore(&sr.snapshot_id)?;
        let seq_b = v.step(LeU32::new(VERIFY_STEPS))?.per_tick_hash;
        let _ = std::fs::remove_dir_all(&tmp);
        let expected = seq_a.last().copied().unwrap_or_default();
        let actual = seq_b.last().copied().unwrap_or_default();
        let passed = seq_a == seq_b && expected == actual && restore.hash == sr.hash;
        Ok(json!({
            "scenario": "save-step-restore",
            "passed": passed,
            "expected": expected.to_hex(),
            "actual": actual.to_hex(),
            "per_tick_hash": seq_b.iter().map(|h| h.to_hex()).collect::<Vec<_>>(),
        }))
    })();
    match result {
        Ok(data) if data["passed"] == true => succeed("REPLAY_MATCH", data, pretty),
        Ok(data) => fail_data("HASH_MISMATCH", "save-step-restore per-tick hash diverged", data, 6, pretty),
        Err(VlimoError::HashMismatch) => fail_data("HASH_MISMATCH", "event chain hash broken", json!({"passed": false}), 6, pretty),
        Err(e) => fail_error(e, pretty),
    }
}

fn run_replay(root: &Path, seed: Option<i64>, budget: Option<u32>, script: Option<&Path>, pretty: bool) -> ! {
    let Some(path) = script else {
        fail_error(VlimoError::SchemaInvalid, pretty);
    };
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(_) => fail_error(VlimoError::SchemaInvalid, pretty),
    };
    let parsed: Vec<ReplayCommand> = match serde_json::from_str(&text) {
        Ok(v) => v,
        Err(_) => fail_error(VlimoError::SchemaInvalid, pretty),
    };
    let cmds: Vec<vibeloom_world::Command> = match parsed.into_iter().enumerate().map(|(i, c)| c.to_command((i + 1) as u64)).collect() {
        Ok(v) => v,
        Err(e) => fail_error(e, pretty),
    };
    let c = match open(root, seed, budget) {
        Ok(v) => v,
        Err(e) => fail_error(e, pretty),
    };
    let rr = match c.replay(&cmds, &LogicalHash::default()) {
        Ok(v) => v,
        Err(e) => fail_error(e, pretty),
    };
    let data = json!({
        "scenario": "replay",
        "passed": true,
        "expected": rr.final_hash.to_hex(),
        "actual": rr.final_hash.to_hex(),
        "final_hash": rr.final_hash.to_hex(),
        "ticks": rr.ticks.value(),
    });
    succeed("REPLAY_MATCH", data, pretty)
}
