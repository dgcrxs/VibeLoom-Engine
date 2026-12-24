//! 统一求值器核心：i128 中间运算 + checked_* 溢出即 Err（禁 wrap）。
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use vibeloom_world::{
    compute_logical_hash, CanonStr, LeI128, LeI64, LeU32, LeU64, LogicalHash, NodeId, NodeType, VlimoError,
    World,
};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EvalReceipt {
    pub results: BTreeMap<NodeId, LeI128>,
    pub affected_nodes: Vec<NodeId>,
    pub hash: LogicalHash,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StepReceipt {
    pub ticks: LeU32,
    pub per_tick_hash: Vec<LogicalHash>,
    pub final_hash: LogicalHash,
    pub rng_pos: LeU64,
}

/// SEC-02（方案 A）：MAX_TICKS=5000，使 5000 ticks × 2 成本 = BUDGET_MAX_COST=10000，
/// 与成本闸门口径统一，避免"step 独立上限"造成预算分裂。
pub const MAX_TICKS: u32 = 5_000;
/// 每 tick 的成本权重（与 docs/23 CommandKind::Step 的 ticks×2 对齐）
pub const TICK_COST: u32 = 2;

/// 计算单节点输出（i128 中间，checked_*）。
/// 返回 Ok(None) 表示输入端口未绑定（UNRESOLVED），不视为错误。
/// P2 节点（disc 5..8）：Box/Actor/MoveRule 只读 params（委托 `vibeloom_game::eval`），
/// Goal 额外只读世界内 Actor 的 `params`（无输入端口，不依赖拓扑序）。
pub fn compute_node(world: &World, id: &NodeId) -> Result<Option<i128>, VlimoError> {
    let node = world.nodes.get(id).ok_or(VlimoError::NodeNotFound)?;
    match node.kind {
        vibeloom_world::NodeType::Const => {
            let v = node
                .params
                .get(&CanonStr::new("value"))
                .ok_or(VlimoError::ParamType)?;
            Ok(Some(v.value() as i128))
        }
        vibeloom_world::NodeType::Box => {
            Ok(Some(vibeloom_game::eval::box_output(&node.params)? as i128))
        }
        vibeloom_world::NodeType::Actor => {
            Ok(Some(vibeloom_game::eval::actor_output(&node.params)? as i128))
        }
        vibeloom_world::NodeType::MoveRule => Ok(Some(vibeloom_game::eval::move_output() as i128)),
        vibeloom_world::NodeType::Goal => {
            Ok(Some(vibeloom_game::eval::goal_output(world, id)? as i128))
        }
        // P3 三类节点（docs/52 §5.4）：输出只依赖自身 params，无跨节点/跨边依赖
        vibeloom_world::NodeType::Camera => {
            Ok(Some(vibeloom_video::eval::camera_output(&node.params)? as i128))
        }
        vibeloom_world::NodeType::Keyframe => {
            Ok(Some(vibeloom_video::eval::keyframe_output(&node.params)? as i128))
        }
        vibeloom_world::NodeType::Compositor => {
            Ok(Some(vibeloom_video::eval::compositor_output(&node.params)? as i128))
        }
        // F5：Asset 为描述符节点（docs/73 A-F5-16），输出 params["kind"]；
        // 范围校验唯一权威在 NodeType::validate_param_value，value_cache 不进逻辑哈希。
        vibeloom_world::NodeType::Asset => {
            Ok(Some(asset_kind_param(&node.params)? as i128))
        }
        // F6：6 类描述符节点求值分支（docs/82 §5.10 / C-16），均只读本节点单键，
        // 不跨节点、不进默认算术输入缓存分支，value_cache 不进逻辑哈希。
        vibeloom_world::NodeType::Shape2D => {
            Ok(Some(descriptor_param(&node.params, "kind")? as i128))
        }
        vibeloom_world::NodeType::Mesh => {
            Ok(Some(descriptor_param(&node.params, "src")? as i128))
        }
        vibeloom_world::NodeType::Transform => {
            Ok(Some(descriptor_param(&node.params, "tx")? as i128))
        }
        vibeloom_world::NodeType::Material => {
            Ok(Some(descriptor_param(&node.params, "tex")? as i128))
        }
        vibeloom_world::NodeType::UV => {
            Ok(Some(descriptor_param(&node.params, "us")? as i128))
        }
        vibeloom_world::NodeType::Extrude => {
            Ok(Some(descriptor_param(&node.params, "depth")? as i128))
        }
        kind => {
            let mut vals: BTreeMap<&str, i128> = BTreeMap::new();
            for port in kind.input_ports() {
                let lid = match node.inputs.get(&CanonStr::new(port)) {
                    Some(l) => l,
                    None => return Ok(None),
                };
                let edge = world.edges.get(lid).ok_or(VlimoError::NodeNotFound)?;
                let up = world.nodes.get(&edge.from_node).ok_or(VlimoError::NodeNotFound)?;
                let cached = match up.value_cache {
                    Some(c) => c.value(),
                    None => return Ok(None),
                };
                vals.insert(port, cached);
            }
            let a = *vals.get("a").ok_or(VlimoError::EvalError)?;
            let out = match kind {
                vibeloom_world::NodeType::Add => {
                    let b = *vals.get("b").ok_or(VlimoError::EvalError)?;
                    a.checked_add(b).ok_or(VlimoError::EvalError)?
                }
                vibeloom_world::NodeType::Sub => {
                    let b = *vals.get("b").ok_or(VlimoError::EvalError)?;
                    a.checked_sub(b).ok_or(VlimoError::EvalError)?
                }
                vibeloom_world::NodeType::Mul => {
                    let b = *vals.get("b").ok_or(VlimoError::EvalError)?;
                    a.checked_mul(b).ok_or(VlimoError::EvalError)?
                }
                vibeloom_world::NodeType::Neg => a.checked_neg().ok_or(VlimoError::EvalError)?,
                _ => unreachable!("P2 节点与 Const 已在前置分支处理"),
            };
            // 中间 i128 用 checked_* 防 wrap；结果必须可表示为 i64（docs/28 A-EVAL：i64::MAX + 1 → EVAL_ERROR）
            let narrowed = i64::try_from(out).map_err(|_| VlimoError::EvalError)?;
            Ok(Some(narrowed as i128))
        }
    }
}

/// F5 Asset 描述符求值：读取 `kind` 键，缺键 → `ERR_PARAM_TYPE`（不做范围校验）。
fn asset_kind_param(params: &BTreeMap<CanonStr, LeI64>) -> Result<i64, VlimoError> {
    params
        .get(&CanonStr::new("kind"))
        .map(|v| v.value())
        .ok_or(VlimoError::ParamType)
}

/// F6 描述符求值公共入口：读取指定单键，缺键 → `ERR_PARAM_TYPE`。
fn descriptor_param(params: &BTreeMap<CanonStr, LeI64>, key: &str) -> Result<i64, VlimoError> {
    params
        .get(&CanonStr::new(key))
        .map(|v| v.value())
        .ok_or(VlimoError::ParamType)
}

/// 派生缓存指纹（不进哈希/快照，检测未变更节点复用）。
/// `Goal` 指纹额外并入全部 `Actor` 的 `(NodeId, params)`（docs/41 §4.2）。
pub fn node_fingerprint(world: &World, id: &NodeId) -> LogicalHash {
    let mut h = Sha256::new();
    if let Some(n) = world.nodes.get(id) {
        h.update(n.kind.to_code().as_bytes());
        for (k, v) in &n.params {
            h.update(postcard::to_allocvec(k).unwrap_or_default());
            h.update(v.as_bytes());
        }
        for port in n.kind.input_ports() {
            if let Some(lid) = n.inputs.get(&CanonStr::new(port)) {
                h.update(postcard::to_allocvec(lid).unwrap_or_default());
                if let Some(e) = world.edges.get(lid) {
                    if let Some(up) = world.nodes.get(&e.from_node) {
                        if let Some(c) = up.cache_fingerprint {
                            h.update(c.as_bytes());
                        }
                    }
                }
            }
        }
        if n.kind == NodeType::Goal && world.has_p2_nodes() {
            for (aid, a) in &world.nodes {
                if a.kind != NodeType::Actor {
                    continue;
                }
                h.update(postcard::to_allocvec(aid).unwrap_or_default());
                for (k, v) in &a.params {
                    h.update(postcard::to_allocvec(k).unwrap_or_default());
                    h.update(v.as_bytes());
                }
            }
        }
    }
    LogicalHash::from_bytes(h.finalize().into())
}

/// EDIT 增量重算：从 seeds 沿下游传播脏标记，按 topo_order 重算。
/// affected_nodes 与 world.index().dirty_set 同源（DR-02）。
///
/// P2 观察者规则（docs/41 §4.2 / docs/45 §七）：若世界含任一**已应用** P2 节点
/// （单一判定源 `World::has_p2_nodes`），dirty 恒并入全部 `Actor` 与全部 `Goal`
/// （`NodeId` 升序去重）—— Goal 无输入端口，其输出随 Actor 位置变化，无法经边传播。
/// v0.1 纯参数化世界不触发该规则 → dirty/affected_nodes 与 v0.1 逐项一致。
pub fn eval_incremental(
    world: &mut World,
    seeds: Option<&[NodeId]>,
) -> Result<EvalReceipt, VlimoError> {
    let mut dirty: BTreeSet<NodeId> = world.index().dirty_set.clone();
    match seeds {
        Some(s) if !s.is_empty() => {
            dirty.extend(world.index().downstream_closure(s));
        }
        _ => {
            dirty.extend(world.nodes.keys().cloned());
        }
    }
    if world.has_p2_nodes() {
        for (id, n) in &world.nodes {
            if matches!(n.kind, NodeType::Actor | NodeType::Goal) {
                dirty.insert(id.clone());
            }
        }
    }
    let order = world.index().topo_order.clone();
    for id in &order {
        if !dirty.contains(id) {
            continue;
        }
        let val = compute_node(world, id)?;
        if let Some(n) = world.nodes.get_mut(id) {
            n.value_cache = val.map(LeI128::new);
        }
    }
    // 指纹在拓扑序通过后单独更新（保证上游指纹先就绪）
    for id in &order {
        let fp = node_fingerprint(world, id);
        if let Some(n) = world.nodes.get_mut(id) {
            n.cache_fingerprint = Some(fp);
        }
    }
    world.set_dirty(dirty.clone());
    let results = world
        .nodes
        .iter()
        .filter_map(|(id, n)| n.value_cache.map(|v| (id.clone(), v)))
        .collect();
    // value_cache/cache_fingerprint 不进哈希，重算后逻辑哈希与求值前一致
    let hash = compute_logical_hash(world)?;
    world.recompute_hash();
    Ok(EvalReceipt {
        results,
        affected_nodes: dirty.into_iter().collect(),
        hash,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use vibeloom_world::{txn, CommandPayload};

    fn const_world(value: i64) -> World {
        let mut w = World::new(1, 0);
        txn::apply_command(&mut w, &CommandPayload::NodeAdd {
            kind: vibeloom_world::NodeType::Const,
            params: BTreeMap::from([txn::param("value", value)]),
        }).unwrap();
        w.pending_commands.clear();
        w.recompute_hash();
        w
    }

    #[test]
    fn const_eval_and_gh03_hash() {
        let mut w = const_world(5);
        let r = eval_incremental(&mut w, None).unwrap();
        assert_eq!(r.results.get(&NodeId::new("n1")).unwrap().value(), 5);
        assert_eq!(r.hash.to_hex(),
            "0x8cd673c89d6c8caa3cdb4277845ebda28fa244faebe47496afa8b47a9f74c9c2");
    }

    #[test]
    fn i128_overflow_returns_eval_error() {
        let mut w = World::new(1, 0);
        txn::apply_command(&mut w, &CommandPayload::NodeAdd {
            kind: vibeloom_world::NodeType::Const,
            params: BTreeMap::from([txn::param("value", i64::MAX)]),
        }).unwrap();
        txn::apply_command(&mut w, &CommandPayload::NodeAdd {
            kind: vibeloom_world::NodeType::Const,
            params: BTreeMap::from([txn::param("value", 1)]),
        }).unwrap();
        txn::apply_command(&mut w, &CommandPayload::NodeAdd {
            kind: vibeloom_world::NodeType::Add,
            params: BTreeMap::new(),
        }).unwrap();
        txn::apply_command(&mut w, &CommandPayload::Link {
            from_node: NodeId::new("n1"), from_port: CanonStr::new("out"),
            to_node: NodeId::new("n3"), to_port: CanonStr::new("a"),
        }).unwrap();
        txn::apply_command(&mut w, &CommandPayload::Link {
            from_node: NodeId::new("n2"), from_port: CanonStr::new("out"),
            to_node: NodeId::new("n3"), to_port: CanonStr::new("b"),
        }).unwrap();
        w.pending_commands.clear();
        w.recompute_hash();
        assert_eq!(eval_incremental(&mut w, None), Err(VlimoError::EvalError));
    }

    /// BUG-QA-001 红灯回归：同一上游 n1 两条边接 n2 的 a、b 端口。
    /// 修复前 topo_order 缺 n2 → n2 无缓存 → 求值结果为空。
    #[test]
    fn parallel_edges_downstream_is_evaluated() {
        let mut w = World::new(1, 0);
        txn::apply_command(&mut w, &CommandPayload::NodeAdd {
            kind: vibeloom_world::NodeType::Const,
            params: BTreeMap::from([txn::param("value", 5)]),
        }).unwrap();
        txn::apply_command(&mut w, &CommandPayload::NodeAdd {
            kind: vibeloom_world::NodeType::Add,
            params: BTreeMap::new(),
        }).unwrap();
        for port in ["a", "b"] {
            txn::apply_command(&mut w, &CommandPayload::Link {
                from_node: NodeId::new("n1"), from_port: CanonStr::new("out"),
                to_node: NodeId::new("n2"), to_port: CanonStr::new(port),
            }).unwrap();
        }
        w.pending_commands.clear();
        w.rebuild_derived();
        w.recompute_hash();
        assert!(!w.index().has_cycle(w.nodes.len()), "合法 DAG 不得误判成环");
        let r = eval_incremental(&mut w, None).unwrap();
        assert_eq!(r.results.get(&NodeId::new("n2")).map(|v| v.value()), Some(10),
            "n1=5 接 n2.a 与 n2.b，Add 应得 10");
    }

    #[test]
    fn incremental_set_param_affected_matches_dirty() {
        let mut w = const_world(5);
        eval_incremental(&mut w, None).unwrap();
        let affected = txn::apply_command(&mut w, &CommandPayload::SetParam {
            node_id: NodeId::new("n1"),
            key: CanonStr::new("value"),
            value: 7.into(),
        }).unwrap();
        assert_eq!(affected, vec![NodeId::new("n1")]);
        assert_eq!(w.index().dirty_set, BTreeSet::from([NodeId::new("n1")]));
        let r = eval_incremental(&mut w, None).unwrap();
        assert_eq!(r.results.get(&NodeId::new("n1")).unwrap().value(), 7);
        assert_eq!(r.affected_nodes, vec![NodeId::new("n1")]);
    }
}
