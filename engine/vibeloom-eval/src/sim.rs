//! SIM 模式：固定 tick 推进 + 每 tick 哈希（docs/15 §5, docs/28 A-STEP）。
//! 注：黄金值 GH-04（step 1 tick 后 tick=1, eval_mode 仍 Edit, rng=0）为 CI 硬基线，
//! 故 step 不修改 eval_mode；MVP 纯参数化节点不消耗 RNG，rng_pos 保持单调不减。
use vibeloom_world::{txn, LeU32, LeU64, LogicalHash, NodeId, VlimoError, World};
use crate::evaluator::{eval_incremental, EvalReceipt, StepReceipt, MAX_TICKS};

pub fn step_sim(world: &mut World, ticks: LeU32) -> Result<StepReceipt, VlimoError> {
    let n = ticks.value();
    if n == 0 || n > MAX_TICKS {
        return Err(VlimoError::TicksInvalid);
    }
    let mut per_tick_hash: Vec<LogicalHash> = Vec::with_capacity(n as usize);
    for _ in 0..n {
        // 1. 原子应用所有 PENDING 命令
        let applied = txn::apply_pending(world)?;
        let seeds: Vec<NodeId> = applied.iter().flat_map(|(_, a)| a.iter().cloned()).collect();
        // 2. 逻辑 tick 推进
        world.tick = LeU64::new(world.tick.value() + 1);
        // 3. 增量求值（无 pending 时全图按 topo_order 求值）
        let _receipt: EvalReceipt = eval_incremental(world, if seeds.is_empty() { None } else { Some(&seeds) })?;
        // 4. 每 tick 逻辑哈希
        per_tick_hash.push(world.hash());
    }
    Ok(StepReceipt {
        ticks,
        final_hash: world.hash(),
        per_tick_hash,
        rng_pos: world.rng.state,
    })
}
