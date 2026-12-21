//! 显式规则顺序求值：按拓扑序固定规则执行（docs/15 §5）。
use std::collections::BTreeMap;
use vibeloom_world::{NodeId, VlimoError, World};
use crate::evaluator::compute_node;

/// 规则应用轨迹（用于 audit 与确定性调试，不进哈希）。
#[derive(Clone, Debug)]
pub struct RuleTrace {
    pub order: Vec<NodeId>,
    pub values: BTreeMap<NodeId, Option<i128>>,
}

pub fn apply_rules_in_order(world: &mut World) -> Result<RuleTrace, VlimoError> {
    let order = world.index().topo_order.clone();
    let mut values = BTreeMap::new();
    for id in &order {
        let v = compute_node(world, id)?;
        values.insert(id.clone(), v);
        if let Some(node) = world.nodes.get_mut(id) {
            node.value_cache = v.map(vibeloom_world::LeI128::new);
        }
    }
    world.recompute_hash();
    Ok(RuleTrace { order, values })
}
