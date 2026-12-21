//! 4 个 P2 节点类型的输出值（纯函数，只读 `params` / `&World`，进 `value_cache`，不进哈希）。
//!
//! | 节点 | 输出（LeI128） | 溢出 |
//! |---|---|---|
//! | `Box`(5) | `z + sz`（顶面高度 mm；须可回窄 i64） | `EVAL_ERROR` |
//! | `Actor`(6) | `z`（底面高度 mm） | 无 |
//! | `MoveRule`(7) | `0`（保留常量，避免状态泄露进值） | 无 |
//! | `Goal`(8) | 任一 Actor 底面中心落区 → `1`，否则 `0` | 无（几何用 i128） |
use std::collections::BTreeMap;
use vibeloom_world::{CanonStr, LeI64, NodeId, ParamName, VlimoError, World};
use crate::state;

fn param(params: &BTreeMap<ParamName, LeI64>, key: &str) -> Result<i64, VlimoError> {
    params
        .get(&CanonStr::new(key))
        .map(|v| v.value())
        .ok_or(VlimoError::ParamType)
}

/// `Box` 输出：`z + sz`（i128 计算后必须可表示为 i64，否则 `EVAL_ERROR`）。
pub fn box_output(params: &BTreeMap<ParamName, LeI64>) -> Result<i64, VlimoError> {
    let z = param(params, "z")? as i128;
    let sz = param(params, "sz")? as i128;
    let top = z.checked_add(sz).ok_or(VlimoError::EvalError)?;
    i64::try_from(top).map_err(|_| VlimoError::EvalError)
}

/// `Actor` 输出：`z`（底面高度）。
pub fn actor_output(params: &BTreeMap<ParamName, LeI64>) -> Result<i64, VlimoError> {
    param(params, "z")
}

/// `MoveRule` 输出：保留常量 `0`。
pub fn move_output() -> i64 {
    0
}

/// `Goal` 输出：任一 Actor 底面中心落在点落区（左闭右开）→ `1`，否则 `0`。
pub fn goal_output(world: &World, goal_id: &NodeId) -> Result<i64, VlimoError> {
    let goal = world.nodes.get(goal_id).ok_or(VlimoError::NodeNotFound)?;
    let region = state::goal_aabb(goal)?;
    for aid in state::actor_ids(world) {
        let a = world.nodes.get(&aid).ok_or(VlimoError::NodeNotFound)?;
        let px = state::param(a, "x")? as i128;
        let py = state::param(a, "y")? as i128;
        let pz = state::param(a, "z")? as i128;
        if region.contains_point_lc(px, py, pz) {
            return Ok(1);
        }
    }
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use vibeloom_world::{LeI64, Node, NodeType};

    fn params(pairs: &[(&str, i64)]) -> BTreeMap<ParamName, LeI64> {
        pairs
            .iter()
            .map(|(k, v)| (CanonStr::new(k), LeI64::new(*v)))
            .collect()
    }

    #[test]
    fn box_output_is_top_and_narrows() {
        assert_eq!(
            box_output(&params(&[("x", 0), ("y", 0), ("z", 300), ("sx", 10), ("sy", 10), ("sz", 400)])),
            Ok(700)
        );
        // i64 越界 → EVAL_ERROR（禁回绕）
        assert_eq!(
            box_output(&params(&[("x", 0), ("y", 0), ("z", i64::MAX), ("sx", 10), ("sy", 10), ("sz", 1)])),
            Err(VlimoError::EvalError)
        );
        // 缺参 → ERR_PARAM_TYPE
        assert_eq!(box_output(&params(&[("x", 0)])), Err(VlimoError::ParamType));
    }

    #[test]
    fn actor_and_move_outputs() {
        assert_eq!(
            actor_output(&params(&[("radius", 200), ("height", 800), ("x", 5), ("y", 5), ("z", 7)])),
            Ok(7)
        );
        assert_eq!(move_output(), 0);
        assert_eq!(actor_output(&params(&[])), Err(VlimoError::ParamType));
    }

    #[test]
    fn goal_output_reads_actor_params() {
        let mut w = World::new(2, 0);
        let gid = NodeId::new("n2");
        w.nodes.insert(
            gid.clone(),
            Node::new(
                gid.clone(),
                NodeType::Goal,
                params(&[("x", 1200), ("y", 300), ("z", 400), ("sx", 600), ("sy", 400), ("sz", 100), ("horizon", 3)]),
            ),
        );
        let aid = NodeId::new("n1");
        w.nodes.insert(
            aid.clone(),
            Node::new(aid, NodeType::Actor, params(&[("radius", 200), ("height", 800), ("x", 1500), ("y", 500), ("z", 400)])),
        );
        assert_eq!(goal_output(&w, &gid), Ok(1));
        // 边界：x == 1800（右开）→ 不在区内
        w.nodes.get_mut(&NodeId::new("n1")).unwrap().params.insert(CanonStr::new("x"), LeI64::new(1800));
        assert_eq!(goal_output(&w, &gid), Ok(0));
        // 左闭：x == 1200 → 在内
        w.nodes.get_mut(&NodeId::new("n1")).unwrap().params.insert(CanonStr::new("x"), LeI64::new(1200));
        assert_eq!(goal_output(&w, &gid), Ok(1));
    }
}
