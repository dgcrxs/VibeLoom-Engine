//! EDIT 模式：依赖子图增量重算（docs/15 §5）。
use std::collections::BTreeSet;
use vibeloom_world::{NodeId, VlimoError, World};
use crate::evaluator::{eval_incremental, EvalReceipt};

/// 指定节点时仅重算其上游依赖子图；未指定则全图按 topo_order 求值。
pub fn eval_edit(world: &mut World, node: Option<&NodeId>) -> Result<EvalReceipt, VlimoError> {
    match node {
        Some(id) => {
            if !world.nodes.contains_key(id) {
                return Err(VlimoError::NodeNotFound);
            }
            let mut seeds = BTreeSet::new();
            let mut stack = vec![id.clone()];
            while let Some(n) = stack.pop() {
                if !seeds.insert(n.clone()) {
                    continue;
                }
                if let Some(ups) = world.index().in_adj.get(&n) {
                    for u in ups {
                        stack.push(u.clone());
                    }
                }
            }
            eval_incremental(world, Some(&seeds.into_iter().collect::<Vec<_>>()))
        }
        None => eval_incremental(world, None),
    }
}
