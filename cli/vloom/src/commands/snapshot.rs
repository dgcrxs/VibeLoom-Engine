use crate::commands::open;
use crate::output::{fail_data, fail_error, succeed};
use serde_json::{json, Value};
use std::path::Path;
use vibeloom_contract::{ReplayCommand, SnapshotApi};
use vibeloom_world::{CanonStr, LogicalHash, SnapshotId, VlimoError};

type R = Result<(&'static str, Value), VlimoError>;

pub fn save(root: &Path, seed: Option<i64>, budget: Option<u32>, tag: &str, pretty: bool) -> ! {
    let r: R = (|| {
        let c = open(root, seed, budget)?;
        let sr = c.save(&CanonStr::new(tag))?;
        Ok(("SNAPSHOT_OK", json!({
            "snapshot_id": sr.snapshot_id.as_str(),
            "hash": sr.hash.to_hex(),
            "format_version": sr.format_version,
        })))
    })();
    emit(r, pretty)
}

pub fn list(root: &Path, seed: Option<i64>, budget: Option<u32>, pretty: bool) -> ! {
    let r: R = (|| {
        let c = open(root, seed, budget)?;
        let items: Vec<Value> = c.list().iter().map(|m| json!({
            "snapshot_id": m.snapshot_id.as_str(),
            "tag": m.tag.as_str(),
            "tick": m.tick.value(),
            "hash": m.hash.to_hex(),
        })).collect();
        let count = items.len();
        Ok(("QUERY_RESULT", json!({ "snapshots": items, "count": count })))
    })();
    emit(r, pretty)
}

pub fn restore(root: &Path, seed: Option<i64>, budget: Option<u32>, id: &str, pretty: bool) -> ! {
    let r: R = (|| {
        let mut c = open(root, seed, budget)?;
        let rr = c.restore(&SnapshotId::new(id))?;
        Ok(("RESTORE_OK", json!({
            "from": rr.from.as_str(),
            "hash": rr.hash.to_hex(),
            "atomic": rr.atomic,
        })))
    })();
    emit(r, pretty)
}

pub fn replay(
    root: &Path,
    seed: Option<i64>,
    budget: Option<u32>,
    commands: &Path,
    to_hash: Option<&str>,
    pretty: bool,
) -> ! {
    let r: R = (|| {
        let text = std::fs::read_to_string(commands).map_err(|_| VlimoError::SchemaInvalid)?;
        let parsed: Vec<ReplayCommand> = serde_json::from_str(&text).map_err(|_| VlimoError::SchemaInvalid)?;
        let cmds: Vec<vibeloom_world::Command> = parsed
            .into_iter()
            .enumerate()
            .map(|(i, rc)| rc.to_command((i + 1) as u64))
            .collect::<Result<_, _>>()?;
        let expected = match to_hash {
            Some(h) => Some(LogicalHash::from_hex(h)?),
            None => None,
        };
        let probe = expected.unwrap_or_default();
        let c = open(root, seed, budget)?;
        let rr = c.replay(&cmds, &probe)?;
        let mut data = json!({
            "final_hash": rr.final_hash.to_hex(),
            "matched": rr.matched,
            "ticks": rr.ticks.value(),
        });
        if !rr.matched {
            data["expected"] = json!(expected.unwrap().to_hex());
            data["actual"] = json!(rr.final_hash.to_hex());
            fail_data("HASH_MISMATCH", "replay final_hash != expected", data, 6, pretty);
        }
        Ok(("REPLAY_MATCH", data))
    })();
    emit(r, pretty)
}

fn emit(r: R, pretty: bool) -> ! {
    match r {
        Ok((code, data)) => succeed(code, data, pretty),
        Err(e) => fail_error(e, pretty),
    }
}
