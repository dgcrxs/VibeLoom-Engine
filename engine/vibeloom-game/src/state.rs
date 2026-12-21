//! 领域只读视图：ActorState（SQ-Q1 DTO）、常量、节点参数抽取、规则绑定有效性判定。
//!
//! 所有函数只读 `&World` / `&Node`，不写状态、不缓存、不消费预算（docs/42 §七）。
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use vibeloom_geom::Aabb;
use vibeloom_world::{CanonStr, Node, NodeId, NodeType, ParamName, VlimoError, World};

/// 无支撑下坠的下界（mm），防无界下坠/溢出（docs/40 §2.2，A-P2-04）。
pub const Z_FLOOR: i64 = -1_000_000_000;
/// Goal 可达性预算（tick 上限）硬护栏。
pub const HORIZON_MIN: i64 = 1;
pub const HORIZON_MAX: i64 = 60;

/// 规则参数（MoveRule）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RuleParams {
    pub dx: i64,
    pub dy: i64,
    pub step_max: i64,
    pub fall_dz: i64,
}

/// SQ-Q1 返回：Actor 当前几何/支撑状态（纯瞬态，不入 World/快照/哈希）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActorState {
    pub x: i64,
    pub y: i64,
    pub z: i64,
    pub radius: i64,
    pub height: i64,
    pub grounded: bool,
    pub support_box: Option<NodeId>,
}

/// 取节点参数（缺失 → `ERR_PARAM_TYPE`；参数集合已在准入时闭合校验）。
pub fn param(node: &Node, key: &str) -> Result<i64, VlimoError> {
    node.params
        .get(&CanonStr::new(key))
        .map(|v| v.value())
        .ok_or(VlimoError::ParamType)
}

fn param_from(params: &BTreeMap<ParamName, vibeloom_world::LeI64>, key: &str) -> Result<i64, VlimoError> {
    params
        .get(&CanonStr::new(key))
        .map(|v| v.value())
        .ok_or(VlimoError::ParamType)
}

/// 从纯 params 构造 Box 的 AABB（供 eval 纯函数路径使用）。
pub fn box_aabb_from_params(params: &BTreeMap<ParamName, vibeloom_world::LeI64>) -> Result<Aabb, VlimoError> {
    let x = param_from(params, "x")? as i128;
    let y = param_from(params, "y")? as i128;
    let z = param_from(params, "z")? as i128;
    let sx = param_from(params, "sx")? as i128;
    let sy = param_from(params, "sy")? as i128;
    let sz = param_from(params, "sz")? as i128;
    Ok(Aabb::from_box(x, y, z, sx, sy, sz))
}

/// `Box` AABB：`[x, x+sx] × [y, y+sy] × [z, z+sz]`。
pub fn box_aabb(node: &Node) -> Result<Aabb, VlimoError> {
    box_aabb_from_params(&node.params)
}

/// `Actor` AABB：`[x-r, x+r] × [y-r, y+r] × [z, z+h]`。
pub fn actor_aabb(node: &Node) -> Result<Aabb, VlimoError> {
    let radius = param(node, "radius")? as i128;
    let height = param(node, "height")? as i128;
    let x = param(node, "x")? as i128;
    let y = param(node, "y")? as i128;
    let z = param(node, "z")? as i128;
    Ok(Aabb::from_actor(radius, height, x, y, z))
}

/// `Goal` 点落区 AABB（左闭右开由 `contains_point_lc` 语义承载）。
pub fn goal_aabb(node: &Node) -> Result<Aabb, VlimoError> {
    let x = param(node, "x")? as i128;
    let y = param(node, "y")? as i128;
    let z = param(node, "z")? as i128;
    let sx = param(node, "sx")? as i128;
    let sy = param(node, "sy")? as i128;
    let sz = param(node, "sz")? as i128;
    Ok(Aabb::from_goal(x, y, z, sx, sy, sz))
}

/// 按 `NodeId` 升序返回指定类型的节点（BTreeMap 键序即确定性序）。
pub fn ids_of_kind(world: &World, kind: NodeType) -> Vec<NodeId> {
    world
        .nodes
        .values()
        .filter(|n| n.kind == kind)
        .map(|n| n.node_id.clone())
        .collect()
}

pub fn actor_ids(world: &World) -> Vec<NodeId> {
    ids_of_kind(world, NodeType::Actor)
}

pub fn move_rule_ids(world: &World) -> Vec<NodeId> {
    ids_of_kind(world, NodeType::MoveRule)
}

pub fn goal_ids(world: &World) -> Vec<NodeId> {
    ids_of_kind(world, NodeType::Goal)
}

/// 全部 `Box` 的 (NodeId, Aabb)，按 `NodeId` 升序。
pub fn collect_boxes(world: &World) -> Result<Vec<(NodeId, Aabb)>, VlimoError> {
    let mut out = Vec::new();
    for id in ids_of_kind(world, NodeType::Box) {
        let node = world.nodes.get(&id).ok_or(VlimoError::NodeNotFound)?;
        out.push((id, box_aabb(node)?));
    }
    Ok(out)
}

/// 全部 `Box` 的 AABB（按 `NodeId` 升序，几何谓词用）。
pub fn box_list(world: &World) -> Result<Vec<Aabb>, VlimoError> {
    Ok(collect_boxes(world)?.into_iter().map(|(_, b)| b).collect())
}

/// `MoveRule` 参数抽取。
pub fn rule_params(node: &Node) -> Result<RuleParams, VlimoError> {
    Ok(RuleParams {
        dx: param(node, "dx")?,
        dy: param(node, "dy")?,
        step_max: param(node, "step_max")?,
        fall_dz: param(node, "fall_dz")?,
    })
}

/// 规则绑定有效性（唯一判定，docs/42 §3.4）：
/// 有效 ⇔ `inputs["actor"]=lid` ∧ `edges[lid]` 存在 ∧ `edge.to_node==该 MoveRule`
///        ∧ `edge.to_port=="actor"` ∧ `nodes[edge.from_node].kind==Actor`。
/// 有效时返回源 Actor 的 NodeId。
pub fn binding_actor(world: &World, move_id: &NodeId) -> Option<NodeId> {
    let node = world.nodes.get(move_id)?;
    if node.kind != NodeType::MoveRule {
        return None;
    }
    let lid = node.inputs.get(&CanonStr::new("actor"))?;
    let edge = world.edges.get(lid)?;
    if &edge.to_node != move_id || edge.to_port.as_str() != "actor" {
        return None;
    }
    let from = world.nodes.get(&edge.from_node)?;
    if from.kind != NodeType::Actor {
        return None;
    }
    Some(edge.from_node.clone())
}

/// 支撑面查找：`Box` 按 `NodeId` 升序，首个「footprint 与 Actor footprint 相交且 `top == z`」的 Box。
pub fn support_box_for(boxes: &[(NodeId, Aabb)], actor_fp: &Aabb, z: i128) -> Option<NodeId> {
    boxes
        .iter()
        .find(|(_, b)| b.top() == z && actor_fp.footprint_overlaps(b))
        .map(|(id, _)| id.clone())
}

/// SQ-Q1：只读 Actor 状态（不存在 → `ERR_NODE_NOT_FOUND`；类型不符/参数缺失 → `ERR_PARAM_TYPE`）。
pub fn actor_state(world: &World, actor: &NodeId) -> Result<ActorState, VlimoError> {
    let node = world.nodes.get(actor).ok_or(VlimoError::NodeNotFound)?;
    if node.kind != NodeType::Actor {
        return Err(VlimoError::ParamType);
    }
    let radius = param(node, "radius")?;
    let height = param(node, "height")?;
    let x = param(node, "x")?;
    let y = param(node, "y")?;
    let z = param(node, "z")?;
    let boxes = collect_boxes(world)?;
    let actor_fp = Aabb::from_actor(radius as i128, height as i128, x as i128, y as i128, z as i128);
    let support = support_box_for(&boxes, &actor_fp, z as i128);
    Ok(ActorState {
        x,
        y,
        z,
        radius,
        height,
        grounded: support.is_some(),
        support_box: support,
    })
}
