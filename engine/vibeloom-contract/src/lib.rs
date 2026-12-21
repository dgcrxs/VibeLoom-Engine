//! vibeloom-contract：四面窄契约（命令/查询/验证/快照回放）+ 命令预算。
//! CLI 一命令 = 一契约调用（docs/26）。
pub mod budget;
pub mod command;
pub mod query;
pub mod snapshot_api;
pub mod validation;

pub use budget::{Budget, BudgetPolicy, BUDGET_MAX_COMMANDS, BUDGET_MAX_COST};
pub use command::{CmdReceipt, CommandApi};
pub use query::{AuditReport, AuditTarget, GraphFormat, GraphView, NodeView, QueryApi, StateSlice, ValueView};
pub use snapshot_api::{parse_node_type, ReplayCommand, ReplayReceipt, RestoreReceipt, SnapshotApi, SnapshotReceipt};
pub use validation::{ValidationApi, ValidationResult, Validator};

use std::path::Path;
use vibeloom_world::{
    CmdId, Event, EventType, EventLog, LeU64, LogicalHash, NodeId, SnapshotId, SnapshotStore,
    ValidateResult, VlimoError, World,
};

/// 契约对象：持有 World 主权状态 + 因果事件日志 + 快照存储 + 预算。
pub struct Contract {
    pub world: World,
    pub events: EventLog,
    pub store: SnapshotStore,
    pub budget: Budget,
    /// 副本执行（replay/verify）只读内存副本，禁止落盘污染原 World
    pub no_persist: bool,
}

impl Contract {
    pub fn open(
        root: impl Into<std::path::PathBuf>,
        seed: u64,
        max_commands: Option<u32>,
        max_cost: Option<u32>,
    ) -> Result<Self, VlimoError> {
        let store = SnapshotStore::new(root);
        let events = EventLog::new(Some(store.events_log()));
        let world = if store.world_bin().exists() {
            store.load_world()?
        } else {
            let mut w = World::new(1, seed);
            w.rng.state = LeU64::new(seed);
            w.recompute_hash();
            w
        };
        let mut world = world;
        let cmd_ids: Vec<String> = events
            .events
            .iter()
            .flat_map(|e| e.cmd_ids.iter().map(|c| c.as_str().to_string()))
            .collect();
        world.bump_cmd_seq_from(cmd_ids.iter().map(|s| s.as_str()));
        let budget = Budget::new(
            max_commands.unwrap_or(BUDGET_MAX_COMMANDS),
            max_cost.unwrap_or(BUDGET_MAX_COST),
        );
        Ok(Self { world, events, store, budget, no_persist: false })
    }

    /// init：不得覆盖已存在 World（无 --force）。
    pub fn init(root: impl Into<std::path::PathBuf>, seed: u64) -> Result<Self, VlimoError> {
        let root: std::path::PathBuf = root.into();
        if root.join(".vibeloom").join("world.bin").exists() {
            return Err(VlimoError::SchemaInvalid);
        }
        let c = Self::open(root, seed, None, None)?;
        c.store.persist_world(&c.world)?;
        Ok(c)
    }

    pub fn persist(&self) -> Result<(), VlimoError> {
        if self.no_persist {
            return Ok(());
        }
        self.store.persist_world(&self.world)
    }

    pub fn record_event(&mut self, event: Event) -> Result<Event, VlimoError> {
        self.events.append(event)
    }
}

pub fn make_event(
    event_type: EventType,
    tick: u64,
    cmd_ids: Vec<CmdId>,
    affected_nodes: Vec<NodeId>,
    validate_result: ValidateResult,
    hash_before: LogicalHash,
    hash_after: LogicalHash,
    restore_source_sid: Option<SnapshotId>,
) -> Event {
    Event {
        seq: LeU64::new(0),
        event_type,
        tick: LeU64::new(tick),
        cmd_ids,
        input_digest: hash_before,
        affected_nodes,
        validate_result,
        hash_before,
        hash_after,
        restore_source_sid,
        chain_hash: LogicalHash::default(),
    }
}

/// 检查路径是否可作为 World 根目录。
pub fn validate_root(root: &Path) -> Result<(), VlimoError> {
    if root.as_os_str().is_empty() {
        return Err(VlimoError::SchemaInvalid);
    }
    Ok(())
}
