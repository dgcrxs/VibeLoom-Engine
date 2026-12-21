//! SIM 模式：**唯一** tick 实现（docs/41 §4.3）。
//!
//! tick 内固定顺序（写死，不得调换，docs/40 §2.2）：
//! 1. 应用本 tick 全部 `PENDING` 命令（原子）；
//! 2. 规则步进：有效 `MoveRule` 按 `NodeId` 升序对唯一 Actor 逐条施压一次；
//! 3. `tick += 1`；
//! 4. 增量求值（缓存；P2 世界 dirty 恒并入 Actor/Goal）；
//! 5. 计算 `logical_hash`（唯一入口 `compute_logical_hash`，口径不变）；
//! 6. `*world = staging` 提交。
//!
//! 原子性（R-P2-09）：全部在 staging 克隆上进行，任一步 `Err` → 原 World 字节与哈希零变更、
//! `pending` 原样保留、不写任何事件。
//!
//! 注：黄金值 GH-04（step 1 tick 后 tick=1, eval_mode 仍 Edit, rng=0）为 CI 硬基线，
//! 故 step 不修改 eval_mode；MVP 参数化节点不消耗 RNG，rng_pos 保持单调不减。
use crate::evaluator::{eval_incremental, StepReceipt, MAX_TICKS};
use std::collections::BTreeSet;
use vibeloom_world::{txn, CmdId, LeU32, LeU64, LogicalHash, NodeId, VlimoError, World};

/// 单 tick 提交凭据（事件顺序由契约层按此写盘）。
#[derive(Clone, Debug)]
pub struct TickFrame {
    pub before: LogicalHash,
    pub after: LogicalHash,
    /// 本 tick 应用的 pending（CmdId 升序，含各自 affected_nodes）
    pub applied: Vec<(CmdId, Vec<NodeId>)>,
}

/// 单 tick 原子推进（唯一实现，`Contract::step` 与 `step_sim` 共用）。
pub fn tick_once(world: &mut World) -> Result<TickFrame, VlimoError> {
    let before = world.hash();
    let mut staging = world.clone(); // ① 原子边界
    let applied = txn::apply_pending(&mut staging)?; // ② PENDING 全部应用（失败整体无效）
    let moves = vibeloom_game::rules::plan_tick(&staging)?; // ③ 规则步进（纯计算，Err = EVAL_ERROR）
    vibeloom_world::apply_actor_moves(&mut staging, &moves)?; // ④ 写入 Actor.params（唯一写入口）
    staging.tick = LeU64::new(
        staging
            .tick
            .value()
            .checked_add(1)
            .ok_or(VlimoError::EvalError)?,
    ); // ⑤ tick++
    let mut seeds: BTreeSet<NodeId> = applied.iter().flat_map(|(_, a)| a.iter().cloned()).collect(); // ⑥
    for m in &moves {
        seeds.insert(m.node_id.clone());
    }
    let seed_vec: Vec<NodeId> = seeds.into_iter().collect();
    eval_incremental(
        &mut staging,
        if seed_vec.is_empty() { None } else { Some(&seed_vec) },
    )?;
    staging.recompute_hash(); // ⑦
    let after = staging.hash();
    *world = staging; // ⑧ 提交（此前任一步 Err 则本行不执行）
    Ok(TickFrame { before, after, applied })
}

/// SIM 固定 tick 推进（逐 tick 各自原子：第 k tick 失败 → 1..k-1 已提交保留，第 k tick 零变更）。
pub fn step_sim(world: &mut World, ticks: LeU32) -> Result<StepReceipt, VlimoError> {
    let n = ticks.value();
    if n == 0 || n > MAX_TICKS {
        return Err(VlimoError::TicksInvalid);
    }
    let mut per_tick_hash: Vec<LogicalHash> = Vec::with_capacity(n as usize);
    for _ in 0..n {
        let frame = tick_once(world)?;
        per_tick_hash.push(frame.after);
    }
    Ok(StepReceipt {
        ticks,
        final_hash: world.hash(),
        per_tick_hash,
        rng_pos: world.rng.state,
    })
}
