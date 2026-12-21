//! 只追加因果事件日志 + 哈希链（docs/24 §3, docs/28 §二）。禁壁钟，仅逻辑 tick。
use crate::codec::LeU64;
use crate::error::VlimoError;
use crate::hash::{compute_chain_hash, genesis_hash};
use crate::types::*;
use serde::{Deserialize, Serialize};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

fn event_type_json(t: EventType) -> &'static str {
    match t {
        EventType::TxnApplied => "TXN_APPLIED",
        EventType::TickHash => "TICK_HASH",
        EventType::Restore => "RESTORE",
        EventType::Validate => "VALIDATE",
        EventType::Rejected => "REJECTED",
        EventType::Budget => "BUDGET",
    }
}
fn event_type_from_json(s: &str) -> Result<EventType, VlimoError> {
    match s {
        "TXN_APPLIED" => Ok(EventType::TxnApplied),
        "TICK_HASH" => Ok(EventType::TickHash),
        "RESTORE" => Ok(EventType::Restore),
        "VALIDATE" => Ok(EventType::Validate),
        "REJECTED" => Ok(EventType::Rejected),
        "BUDGET" => Ok(EventType::Budget),
        _ => Err(VlimoError::SchemaInvalid),
    }
}
fn validate_result_json(v: ValidateResult) -> &'static str {
    match v { ValidateResult::Pass => "PASS", ValidateResult::Fail => "FAIL" }
}
fn validate_result_from_json(s: &str) -> Result<ValidateResult, VlimoError> {
    match s { "PASS" => Ok(ValidateResult::Pass), "FAIL" => Ok(ValidateResult::Fail), _ => Err(VlimoError::SchemaInvalid) }
}

/// 行式 canonical JSON DTO，字段序与 docs/24 §3.3 一致，无任何壁钟字段。
#[derive(Serialize, Deserialize)]
pub struct EventJson {
    pub seq: u64,
    pub event_type: String,
    pub tick: u64,
    pub cmd_ids: Vec<String>,
    pub input_digest: String,
    pub affected_nodes: Vec<String>,
    pub validate_result: String,
    pub hash_before: String,
    pub hash_after: String,
    pub restore_source_sid: Option<String>,
    pub chain_hash: String,
}

impl From<&Event> for EventJson {
    fn from(e: &Event) -> Self {
        Self {
            seq: e.seq.value(),
            event_type: event_type_json(e.event_type).to_string(),
            tick: e.tick.value(),
            cmd_ids: e.cmd_ids.iter().map(|c| c.as_str().to_string()).collect(),
            input_digest: e.input_digest.to_hex(),
            affected_nodes: e.affected_nodes.iter().map(|n| n.as_str().to_string()).collect(),
            validate_result: validate_result_json(e.validate_result).to_string(),
            hash_before: e.hash_before.to_hex(),
            hash_after: e.hash_after.to_hex(),
            restore_source_sid: e.restore_source_sid.as_ref().map(|s| s.as_str().to_string()),
            chain_hash: e.chain_hash.to_hex(),
        }
    }
}

impl TryFrom<&EventJson> for Event {
    type Error = VlimoError;
    fn try_from(j: &EventJson) -> Result<Self, Self::Error> {
        Ok(Self {
            seq: LeU64::new(j.seq),
            event_type: event_type_from_json(&j.event_type)?,
            tick: LeU64::new(j.tick),
            cmd_ids: j.cmd_ids.iter().map(|s| CmdId::new(s)).collect(),
            input_digest: LogicalHash::from_hex(&j.input_digest)?,
            affected_nodes: j.affected_nodes.iter().map(|s| NodeId::new(s)).collect(),
            validate_result: validate_result_from_json(&j.validate_result)?,
            hash_before: LogicalHash::from_hex(&j.hash_before)?,
            hash_after: LogicalHash::from_hex(&j.hash_after)?,
            restore_source_sid: j.restore_source_sid.as_ref().map(|s| SnapshotId::new(s)),
            chain_hash: LogicalHash::from_hex(&j.chain_hash)?,
        })
    }
}

#[derive(Clone, Debug)]
pub struct EventLog {
    pub events: Vec<Event>,
    path: Option<PathBuf>,
}

impl EventLog {
    pub fn new(path: Option<PathBuf>) -> Self {
        let events = path
            .as_ref()
            .and_then(|p| Self::read_file(p).ok())
            .unwrap_or_default();
        Self { events, path }
    }

    pub fn read_file(path: &Path) -> Result<Vec<Event>, VlimoError> {
        let text = fs::read_to_string(path).map_err(|_| VlimoError::PersistFail)?;
        let mut out = Vec::new();
        for line in text.lines() {
            if line.trim().is_empty() {
                continue;
            }
            let j: EventJson = serde_json::from_str(line).map_err(|_| VlimoError::SchemaInvalid)?;
            out.push(Event::try_from(&j)?);
        }
        Ok(out)
    }

    /// 追加事件并计算 chain_hash；写盘失败返回 PERSIST_FAIL 且不改内存日志。
    pub fn append(
        &mut self,
        mut event: Event,
    ) -> Result<Event, VlimoError> {
        let prev = self.events.last().map(|e| e.chain_hash).unwrap_or_else(genesis_hash);
        event.seq = LeU64::new((self.events.len() + 1) as u64);
        let wc = EventWithoutChain {
            seq: event.seq,
            event_type: event.event_type,
            tick: event.tick,
            cmd_ids: &event.cmd_ids,
            input_digest: event.input_digest,
            affected_nodes: &event.affected_nodes,
            validate_result: event.validate_result,
            hash_before: event.hash_before,
            hash_after: event.hash_after,
            restore_source_sid: &event.restore_source_sid,
        };
        event.chain_hash = compute_chain_hash(&prev, &wc);
        if let Some(path) = &self.path {
            let j = EventJson::from(&event);
            let line = serde_json::to_string(&j).map_err(|_| VlimoError::PersistFail)?;
            let mut f = OpenOptions::new()
                .create(true)
                .append(true)
                .open(path)
                .map_err(|_| VlimoError::PersistFail)?;
            f.write_all(line.as_bytes()).map_err(|_| VlimoError::PersistFail)?;
            f.write_all(b"\n").map_err(|_| VlimoError::PersistFail)?;
            f.sync_all().map_err(|_| VlimoError::PersistFail)?;
        }
        self.events.push(event.clone());
        Ok(event)
    }

    pub fn since(&self, since: u64, limit: usize) -> Vec<Event> {
        self.events
            .iter()
            .filter(|e| e.seq.value() >= since)
            .take(limit)
            .cloned()
            .collect()
    }

    /// 校验整条事件链，返回首个断裂的 seq（None 表示完好）。
    pub fn verify_chain(events: &[Event]) -> Option<u64> {
        let mut prev = genesis_hash();
        for (i, e) in events.iter().enumerate() {
            let expected_seq = (i + 1) as u64;
            if e.seq.value() != expected_seq {
                return Some(expected_seq);
            }
            let wc = EventWithoutChain {
                seq: e.seq,
                event_type: e.event_type,
                tick: e.tick,
                cmd_ids: &e.cmd_ids,
                input_digest: e.input_digest,
                affected_nodes: &e.affected_nodes,
                validate_result: e.validate_result,
                hash_before: e.hash_before,
                hash_after: e.hash_after,
                restore_source_sid: &e.restore_source_sid,
            };
            let expected = compute_chain_hash(&prev, &wc);
            if e.chain_hash != expected {
                return Some(e.seq.value());
            }
            prev = expected;
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dummy_event(t: EventType, tick: u64, before: &str, after: &str) -> Event {
        Event {
            seq: LeU64::new(0),
            event_type: t,
            tick: LeU64::new(tick),
            cmd_ids: vec![CmdId::new("c1")],
            input_digest: LogicalHash::default(),
            affected_nodes: vec![NodeId::new("n1")],
            validate_result: ValidateResult::Pass,
            hash_before: LogicalHash::from_hex(before).unwrap(),
            hash_after: LogicalHash::from_hex(after).unwrap(),
            restore_source_sid: None,
            chain_hash: LogicalHash::default(),
        }
    }

    #[test]
    fn gh_e1_e2_chain_hash() {
        let mut log = EventLog::new(None);
        let e1 = log.append(dummy_event(
            EventType::TxnApplied, 0,
            "0xefa0a4dcb4efa7160a16b95752972d41be77b0eae07deb0e8d5e7861d03393d1",
            "0x8cd673c89d6c8caa3cdb4277845ebda28fa244faebe47496afa8b47a9f74c9c2",
        )).unwrap();
        // docs/28 §二公式（GENESIS=32B 0x00 + canonical event_without_chain 全 10 字段）的独立 Python 复算值。
        // SEC-03 后 input_digest(32B) 与 restore_source_sid(Option tag) 进入预映像，值相应改变。
        assert_eq!(e1.chain_hash.to_hex(),
            "0x7abfe83a4c3c621ed5ca047770d9935fe6e246732a210d5a2105a43f1f15b830");
        let e2 = log.append(Event {
            cmd_ids: vec![],
            affected_nodes: vec![],
            ..dummy_event(
                EventType::TickHash, 1,
                "0x8cd673c89d6c8caa3cdb4277845ebda28fa244faebe47496afa8b47a9f74c9c2",
                "0xfc4f7d7b00553235f3a5fb2bddf69e9f045b26e6f2e3c43713f882028e921782",
            )
        }).unwrap();
        assert_eq!(e2.chain_hash.to_hex(),
            "0xedef10fd66e9ecff8c2e762acb1aa561ca618a7a65c561bf002f1098c7d32995");
        assert_eq!(EventLog::verify_chain(&log.events), None);

        // 原有字段篡改检出
        let mut tampered = log.events.clone();
        tampered[0].tick = LeU64::new(99);
        assert_eq!(EventLog::verify_chain(&tampered), Some(1));

        // SEC-03 回归：篡改 input_digest 必须检出
        let mut tampered = log.events.clone();
        tampered[0].input_digest = LogicalHash::from_bytes([0xABu8; 32]);
        assert_eq!(EventLog::verify_chain(&tampered), Some(1),
            "SEC-03: input_digest 篡改必须被 chain_hash 检出");

        // SEC-03 回归：篡改 restore_source_sid 必须检出
        let mut tampered = log.events.clone();
        tampered[1].restore_source_sid = Some(SnapshotId::new("s999-forged"));
        assert_eq!(EventLog::verify_chain(&tampered), Some(2),
            "SEC-03: restore_source_sid 篡改必须被 chain_hash 检出");
    }
}
