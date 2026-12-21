//! 快照回放面：save/list/restore（原子）+ replay（副本执行）（docs/26 §4.4）。
use crate::{make_event, Contract};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use vibeloom_world::{
    txn, CanonStr, CmdId, Command, CommandPayload, EventType, LeI64, LeU32, LeU64, LogicalHash,
    NodeType, SnapshotId, SnapshotMeta, ValidateResult, VlimoError,
};

#[derive(Clone, Debug)]
pub struct SnapshotReceipt {
    pub snapshot_id: SnapshotId,
    pub hash: LogicalHash,
    pub format_version: u32,
}

#[derive(Clone, Debug)]
pub struct RestoreReceipt {
    pub from: SnapshotId,
    pub hash: LogicalHash,
    pub atomic: bool,
}

#[derive(Clone, Debug)]
pub struct ReplayReceipt {
    pub final_hash: LogicalHash,
    pub matched: bool,
    pub ticks: LeU64,
    pub expected: Option<LogicalHash>,
}

pub trait SnapshotApi {
    fn save(&self, tag: &CanonStr) -> Result<SnapshotReceipt, VlimoError>;
    fn list(&self) -> Vec<SnapshotMeta>;
    fn restore(&mut self, sid: &SnapshotId) -> Result<RestoreReceipt, VlimoError>;
    fn replay(&self, cmds: &[Command], to_hash: &LogicalHash) -> Result<ReplayReceipt, VlimoError>;
}

impl SnapshotApi for Contract {
    fn save(&self, tag: &CanonStr) -> Result<SnapshotReceipt, VlimoError> {
        let (sid, hash) = self.store.save(&self.world, tag.as_str())?;
        Ok(SnapshotReceipt {
            snapshot_id: sid,
            hash,
            format_version: vibeloom_world::FORMAT_VERSION,
        })
    }

    fn list(&self) -> Vec<SnapshotMeta> {
        self.store.list()
    }

    fn restore(&mut self, sid: &SnapshotId) -> Result<RestoreReceipt, VlimoError> {
        let before = self.world.hash();
        let hash = self.store.restore(&mut self.world, sid)?;
        self.record_event(make_event(
            EventType::Restore, self.world.tick.value(),
            vec![], vec![], ValidateResult::Pass, before, hash, Some(sid.clone()),
        ))?;
        Ok(RestoreReceipt { from: sid.clone(), hash, atomic: true })
    }

    fn replay(&self, cmds: &[Command], to_hash: &LogicalHash) -> Result<ReplayReceipt, VlimoError> {
        // 副本执行：不改原 World / 不写磁盘 / 不写事件日志
        let mut temp = Contract {
            world: self.world.clone(),
            events: vibeloom_world::EventLog::new(None),
            store: self.store.clone(),
            budget: self.budget,
            no_persist: true,
        };
        let mut ticks = 0u64;
        for cmd in cmds {
            if let CommandPayload::Step { ticks: t } = &cmd.payload {
                temp.step(*t)?;
                ticks += t.value() as u64;
            } else {
                use crate::CommandApi;
                temp.submit(cmd.clone())?;
            }
        }
        let final_hash = temp.world.hash();
        let matched = to_hash.as_bytes() == &[0u8; 32] || final_hash == *to_hash;
        Ok(ReplayReceipt {
            final_hash,
            matched,
            ticks: LeU64::new(ticks),
            expected: if to_hash.as_bytes() == &[0u8; 32] { None } else { Some(*to_hash) },
        })
    }
}

/// 命令文件（replay --commands）的 JSON 输入格式。
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ReplayCommand {
    NodeAdd { #[serde(rename = "type")] node_type: String, #[serde(default)] params: BTreeMap<String, i64> },
    NodeRemove { id: String },
    SetParam { id: String, param: String, value: i64 },
    Link { from: String, to: String, input: String, #[serde(default = "default_out")] from_port: String },
    Unlink { link: String },
    Step { ticks: u32 },
}

fn default_out() -> String { "out".to_string() }

impl ReplayCommand {
    pub fn to_command(self, seq: u64) -> Result<Command, VlimoError> {
        let payload = match self {
            Self::NodeAdd { node_type, params } => {
                let kind = parse_node_type(&node_type)?;
                CommandPayload::NodeAdd {
                    kind,
                    params: params.into_iter().map(|(k, v)| (CanonStr::new(&k), LeI64::new(v))).collect(),
                }
            }
            Self::NodeRemove { id } => CommandPayload::NodeRemove { node_id: vibeloom_world::NodeId::new(&id) },
            Self::SetParam { id, param, value } => CommandPayload::SetParam {
                node_id: vibeloom_world::NodeId::new(&id),
                key: CanonStr::new(&param),
                value: LeI64::new(value),
            },
            Self::Link { from, to, input, from_port } => CommandPayload::Link {
                from_node: vibeloom_world::NodeId::new(&from),
                from_port: CanonStr::new(&from_port),
                to_node: vibeloom_world::NodeId::new(&to),
                to_port: CanonStr::new(&input),
            },
            Self::Unlink { link } => CommandPayload::Unlink { link_id: vibeloom_world::LinkId::new(&link) },
            Self::Step { ticks } => CommandPayload::Step { ticks: LeU32::new(ticks) },
        };
        let kind = Command::kind_of(&payload);
        let cost = Command::base_cost(kind, &payload);
        Ok(txn::make_command(CmdId::new(&format!("r{}", seq)), payload, LeU64::new(0), cost))
    }
}

pub fn parse_node_type(s: &str) -> Result<NodeType, VlimoError> {
    match s.to_ascii_lowercase().as_str() {
        "const" => Ok(NodeType::Const),
        "add" => Ok(NodeType::Add),
        "sub" => Ok(NodeType::Sub),
        "mul" => Ok(NodeType::Mul),
        "neg" => Ok(NodeType::Neg),
        _ => Err(VlimoError::NodeTypeUnknown),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::CommandApi;

    #[test]
    fn save_step_restore_replay_deterministic() {
        let root = std::env::temp_dir().join(format!("vloom_snap_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let mut c = Contract::init(&root, 0).unwrap();
        c.submit(txn::make_command(CmdId::new("c1"), CommandPayload::NodeAdd {
            kind: NodeType::Const,
            params: BTreeMap::from([txn::param("value", 5)]),
        }, LeU64::new(0), 10)).unwrap();
        c.step(LeU32::new(1)).unwrap();
        let h1 = c.world.hash();
        assert_eq!(h1.to_hex(), "0xfc4f7d7b00553235f3a5fb2bddf69e9f045b26e6f2e3c43713f882028e921782");
        let sr = c.save(&CanonStr::new("base")).unwrap();
        let ea = c.step(LeU32::new(3)).unwrap().per_tick_hash;
        let rr = c.restore(&sr.snapshot_id).unwrap();
        assert_eq!(rr.hash, h1);
        let eb = c.step(LeU32::new(3)).unwrap().per_tick_hash;
        assert_eq!(ea, eb, "DH-01 save→step N 与 restore→step N 逐 tick 一致");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// 回归测试（Bug 修复）：replay 在内存副本执行，绝不覆盖真实 world.bin / events.log。
    #[test]
    fn replay_never_mutates_real_world_bin() {
        let root = std::env::temp_dir().join(format!("vloom_replay_ro_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let c = Contract::init(&root, 0).unwrap();
        let wb = c.store.world_bin();
        let el = c.store.events_log();
        let before_bin = std::fs::read(&wb).unwrap();
        let before_events = std::fs::read(&el).unwrap_or_default();
        let cmds = vec![
            ReplayCommand::NodeAdd { node_type: "const".into(), params: BTreeMap::from([("value".into(), 5i64)]) }
                .to_command(1).unwrap(),
            ReplayCommand::Step { ticks: 1 }.to_command(2).unwrap(),
        ];
        let rr = c.replay(&cmds, &LogicalHash::default()).unwrap();
        assert_eq!(rr.final_hash.to_hex(),
            "0xfc4f7d7b00553235f3a5fb2bddf69e9f045b26e6f2e3c43713f882028e921782");
        let after_bin = std::fs::read(&wb).unwrap();
        let after_events = std::fs::read(&el).unwrap_or_default();
        assert_eq!(before_bin, after_bin, "replay 后 world.bin 字节必须完全一致");
        assert_eq!(before_events, after_events, "replay 后 events.log 字节必须完全一致");
        assert_eq!(c.world.hash().to_hex(),
            "0xefa0a4dcb4efa7160a16b95752972d41be77b0eae07deb0e8d5e7861d03393d1");
        let _ = std::fs::remove_dir_all(&root);
    }
}
