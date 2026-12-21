//! 命令面：schema/语义校验 → 预算检查 → 入队(PENDING) → 下一 tick 生效（BR-02）。
use crate::budget::BudgetPolicy;
use crate::{make_event, Contract};
use std::collections::BTreeSet;
use vibeloom_eval::{EvalReceipt, StepReceipt, MAX_TICKS, TICK_COST};
use vibeloom_world::{
    txn, CmdId, Command, CommandPayload, CommandStatus, EventType, LeU32, LeU64, LogicalHash,
    NodeId, ValidateResult, VlimoError,
};

#[derive(Clone, Debug)]
pub struct CmdReceipt {
    pub cmd_id: CmdId,
    pub status: CommandStatus,
    pub affected_nodes: Vec<NodeId>,
    pub enqueue_tick: LeU64,
    pub cost: LeU32,
}

pub trait CommandApi {
    fn submit(&mut self, cmd: Command) -> Result<CmdReceipt, VlimoError>;
    fn submit_batch(&mut self, cmds: &[Command]) -> Result<Vec<CmdReceipt>, VlimoError>;
    fn contains_cmd(&self, id: &CmdId) -> bool;
}

/// 预测受影响节点集合（与 tick 提交时 dirty_set 同源，DR-02）。
pub fn predict_affected(world: &vibeloom_world::World, payload: &CommandPayload) -> Vec<NodeId> {
    let set: BTreeSet<NodeId> = match payload {
        CommandPayload::NodeAdd { .. } | CommandPayload::Step { .. } => BTreeSet::new(),
        CommandPayload::NodeRemove { node_id } => {
            let mut s = world.index().downstream_closure(&[node_id.clone()]);
            s.remove(node_id);
            s
        }
        CommandPayload::SetParam { node_id, .. } => {
            world.index().downstream_closure(&[node_id.clone()])
        }
        CommandPayload::Link { to_node, .. } => {
            world.index().downstream_closure(&[to_node.clone()])
        }
        CommandPayload::Unlink { link_id } => match world.edges.get(link_id) {
            Some(e) => world.index().downstream_closure(&[e.to_node.clone()]),
            None => BTreeSet::new(),
        },
    };
    set.into_iter().collect()
}

impl CommandApi for Contract {
    fn submit(&mut self, mut cmd: Command) -> Result<CmdReceipt, VlimoError> {
        // 幂等键：cmd_id 已存在于 pending 则去重，不重复入队
        if self.world.pending_commands.contains_key(&cmd.cmd_id) {
            let existing = &self.world.pending_commands[&cmd.cmd_id];
            return Ok(CmdReceipt {
                cmd_id: existing.cmd_id.clone(),
                status: existing.status,
                affected_nodes: Vec::new(),
                enqueue_tick: existing.enqueue_tick,
                cost: existing.cost,
            });
        }
        let before = self.world.hash();
        // 语义校验（成环/类型/存在性）
        if let Err(e) = txn::validate_command(&self.world, &cmd.payload) {
            let _ = self.record_event(make_event(
                EventType::Rejected, self.world.tick.value(),
                vec![cmd.cmd_id.clone()], vec![], ValidateResult::Fail,
                before, before, None,
            ));
            return Err(e);
        }
        let kind = Command::kind_of(&cmd.payload);
        let cost = Command::base_cost(kind, &cmd.payload).max(cmd.cost.value());
        // 预算检查（用实际权重成本，防绕过）
        if let Err(e) = self.budget.check(&self.world, cost) {
            let _ = self.record_event(make_event(
                EventType::Budget, self.world.tick.value(),
                vec![cmd.cmd_id.clone()], vec![], ValidateResult::Fail,
                before, before, None,
            ));
            return Err(e);
        }
        if cmd.cmd_id.as_str().is_empty() {
            cmd.cmd_id = self.world.allocate_cmd_id();
        }
        cmd.kind = kind;
        cmd.status = match self.budget.policy {
            BudgetPolicy::Reject => CommandStatus::Pending,
            BudgetPolicy::Defer => CommandStatus::BudgetQueued,
        };
        cmd.enqueue_tick = self.world.tick;
        cmd.cost = LeU32::new(cost);
        let affected = predict_affected(&self.world, &cmd.payload);
        self.world.set_dirty(affected.iter().cloned().collect());
        self.world.pending_commands.insert(cmd.cmd_id.clone(), cmd.clone());
        // pending 进哈希白名单（docs/22 §6, docs/26 §2.1）：入队后必须重算并持久化
        self.world.recompute_hash();
        self.persist()?;
        Ok(CmdReceipt {
            cmd_id: cmd.cmd_id,
            status: cmd.status,
            affected_nodes: affected,
            enqueue_tick: cmd.enqueue_tick,
            cost: cmd.cost,
        })
    }

    fn submit_batch(&mut self, cmds: &[Command]) -> Result<Vec<CmdReceipt>, VlimoError> {
        // 先在副本上校验全部，全通过再原子应用（避免半提交）
        let mut staging = Contract {
            world: self.world.clone(),
            events: self.events.clone(),
            store: self.store.clone(),
            budget: self.budget,
            no_persist: true,
        };
        let mut receipts = Vec::with_capacity(cmds.len());
        for c in cmds {
            receipts.push(staging.submit(c.clone())?);
        }
        self.world = staging.world;
        self.events = staging.events;
        self.persist()?;
        Ok(receipts)
    }

    fn contains_cmd(&self, id: &CmdId) -> bool {
        self.world.pending_commands.contains_key(id)
    }
}

impl Contract {
    /// 统一求值（EDIT 模式）：&mut self 更新派生缓存，逻辑哈希不变。
    pub fn eval(&mut self, node: Option<&NodeId>) -> Result<EvalReceipt, VlimoError> {
        let r = vibeloom_eval::eval_edit(&mut self.world, node)?;
        self.persist()?;
        Ok(r)
    }

    /// SIM 固定 tick 推进（唯一实现收敛到 `vibeloom_eval::tick_once`，docs/41 §4.3）：
    /// 每 tick 应用 pending → 规则步进 → tick++ → 增量求值 → 哈希，任一步 Err 整 tick 零变更
    /// （pending 保留、无事件）；事件顺序与 v0.1 完全一致（`TXN_APPLIED` 先、`TICK_HASH` 后）。
    pub fn step(&mut self, ticks: LeU32) -> Result<StepReceipt, VlimoError> {
        let n = ticks.value();
        if n == 0 || n > MAX_TICKS {
            return Err(VlimoError::TicksInvalid);
        }
        // SEC-02：ticks×2 必须计入成本闸门，禁止 extra_cost=0 绕过 BUDGET_MAX_COST。
        // 5000 ticks × 2 = 10000，正好等于默认成本上限（pending 为空时通过）。
        let step_cost = n.saturating_mul(TICK_COST);
        self.budget.check(&self.world, step_cost)?;
        let mut per_tick_hash: Vec<LogicalHash> = Vec::with_capacity(n as usize);
        for _ in 0..n {
            let frame = vibeloom_eval::tick_once(&mut self.world)?;
            let cmd_ids: Vec<CmdId> = frame.applied.iter().map(|(c, _)| c.clone()).collect();
            let affected: Vec<NodeId> = frame
                .applied
                .iter()
                .flat_map(|(_, a)| a.iter().cloned())
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect();
            let tick = self.world.tick.value();
            if !frame.applied.is_empty() {
                self.record_event(make_event(
                    EventType::TxnApplied, tick,
                    cmd_ids, affected, ValidateResult::Pass, frame.before, frame.after, None,
                ))?;
            }
            self.record_event(make_event(
                EventType::TickHash, tick,
                vec![], vec![], ValidateResult::Pass, frame.before, frame.after, None,
            ))?;
            per_tick_hash.push(frame.after);
        }
        self.persist()?;
        Ok(StepReceipt {
            ticks,
            final_hash: self.world.hash(),
            per_tick_hash,
            rng_pos: self.world.rng.state,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Contract;
    use vibeloom_world::{CanonStr, NodeType};

    fn tmp_root(name: &str) -> std::path::PathBuf {
        let p = std::env::temp_dir().join(format!("vloom_cmd_{}_{}", name, std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        p
    }

    fn add_const_cmd(id: &str, value: i64) -> Command {
        txn::make_command(
            CmdId::new(id),
            CommandPayload::NodeAdd {
                kind: NodeType::Const,
                params: std::collections::BTreeMap::from([txn::param("value", value)]),
            },
            LeU64::new(0),
            10,
        )
    }

    #[test]
    fn br02_pending_then_applied() {
        let root = tmp_root("br02");
        // BR-02/GH-04 口径：v0.1 世界（sv=1）
        let mut c = Contract::init_with_schema_version(&root, 0, 1).unwrap();
        let h0 = c.world.hash();
        let r = c.submit(add_const_cmd("c1", 5)).unwrap();
        assert_eq!(r.status, CommandStatus::Pending);
        // BR-02：图状态零变更（节点数仍为 0）；pending 进哈希白名单，故逻辑哈希随队列变化
        assert!(c.world.nodes.is_empty());
        assert_ne!(c.world.hash(), h0);
        assert!(c.contains_cmd(&CmdId::new("c1")));
        // 幂等去重
        let r2 = c.submit(add_const_cmd("c1", 5)).unwrap();
        assert_eq!(r2.cmd_id.as_str(), "c1");
        assert_eq!(c.world.pending_commands.len(), 1);
        let step = c.step(LeU32::new(1)).unwrap();
        assert_eq!(step.final_hash.to_hex(),
            "0xfc4f7d7b00553235f3a5fb2bddf69e9f045b26e6f2e3c43713f882028e921782");
        assert_eq!(c.world.nodes.len(), 1);
        assert!(c.world.pending_commands.is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }

    /// SEC-02 回归：MAX_TICKS=5000 且 ticks×2 计入成本闸门。
    #[test]
    fn sec02_max_ticks_and_step_cost_gate() {
        let root = tmp_root("sec02");
        let mut c = Contract::init(&root, 0).unwrap();
        // 边界：超 MAX_TICKS → ERR_TICKS_INVALID
        assert_eq!(c.step(LeU32::new(10000)).unwrap_err(), VlimoError::TicksInvalid);
        assert_eq!(c.step(LeU32::new(5001)).unwrap_err(), VlimoError::TicksInvalid);
        // 成本闸门：收紧 max_cost=5，ticks=3 成本=6 > 5 → 拒绝；ticks=2 成本=4 → 通过
        c.budget.max_cost = 5;
        assert_eq!(c.step(LeU32::new(3)).unwrap_err(), VlimoError::BudgetExceeded);
        assert_eq!(c.step(LeU32::new(2)).unwrap().per_tick_hash.len(), 2);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// SEC-02 回归：5000 ticks 正好满默认预算（10000），pending 空时必须通过。
    #[test]
    fn sec02_5000_ticks_full_budget_passes() {
        let root = tmp_root("sec02_full");
        let mut c = Contract::init(&root, 0).unwrap();
        // 关闭磁盘 IO 与事件日志，避免 5000 tick 的 fsync 拖慢单测；逻辑路径不变
        c.no_persist = true;
        c.events = vibeloom_world::EventLog::new(None);
        let r = c.step(LeU32::new(5000)).unwrap();
        assert_eq!(r.per_tick_hash.len(), 5000);
        assert_eq!(r.final_hash, r.per_tick_hash.last().copied().unwrap());
        assert_eq!(c.world.tick.value(), 5000);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn cycle_rejected_with_zero_change() {
        let root = tmp_root("cycle");
        let mut c = Contract::init(&root, 0).unwrap();
        for i in 1..=2 {
            c.submit(add_const_cmd(&format!("c{}", i), 1)).unwrap();
        }
        c.submit(txn::make_command(CmdId::new("c3"), CommandPayload::NodeAdd {
            kind: NodeType::Add, params: std::collections::BTreeMap::new(),
        }, LeU64::new(0), 10)).unwrap();
        c.step(LeU32::new(1)).unwrap();
        c.submit(txn::make_command(CmdId::new("c4"), CommandPayload::Link {
            from_node: NodeId::new("n1"), from_port: CanonStr::new("out"),
            to_node: NodeId::new("n3"), to_port: CanonStr::new("a"),
        }, LeU64::new(1), 2)).unwrap();
        c.step(LeU32::new(1)).unwrap();
        let before = c.world.hash();
        let err = c.submit(txn::make_command(CmdId::new("c5"), CommandPayload::Link {
            from_node: NodeId::new("n3"), from_port: CanonStr::new("out"),
            to_node: NodeId::new("n3"), to_port: CanonStr::new("a"),
        }, LeU64::new(2), 2)).unwrap_err();
        assert_eq!(err, VlimoError::CycleDetected);
        assert_eq!(c.world.hash(), before);
        let _ = std::fs::remove_dir_all(&root);
    }
}
