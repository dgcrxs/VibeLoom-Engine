//! 事务 patch 应用原语（docs/16 world/txn.rs）。
//! apply_pending 在临时 World 上全量执行，全部成功才整体替换（原子性）。
use crate::codec::{CanonStr, LeI64, LeU64};
use crate::error::VlimoError;
use crate::types::*;
use crate::world::World;
use std::collections::BTreeSet;

/// 校验命令语义（入队前与 tick 提交时二次校验共用）。
/// P3 口径：① `schema_version` 准入为**单调版本阶**（`sv < kind.min_schema_version()`，
/// docs/52 A-52-02：sv=1 拒 5..11、sv=2 拒 9..11、sv=3 允许 0..11）；② 参数键集合闭合 + 单键约束。
pub fn validate_command(world: &World, payload: &CommandPayload) -> Result<(), VlimoError> {
    match payload {
        CommandPayload::NodeAdd { kind, params } => {
            // 版本准入（docs/52 §八，唯一判定源 min_schema_version）
            if world.schema_version.value() < kind.min_schema_version() {
                return Err(VlimoError::SchemaVersionUnsupported);
            }
            NodeType::validate_params(*kind, params)
        }
        CommandPayload::NodeRemove { node_id } => {
            if world.nodes.contains_key(node_id) { Ok(()) } else { Err(VlimoError::NodeNotFound) }
        }
        CommandPayload::SetParam { node_id, key, value } => {
            let node = world.nodes.get(node_id).ok_or(VlimoError::NodeNotFound)?;
            NodeType::validate_param_value(node.kind, key.as_str(), *value)
        }
        CommandPayload::Link { from_node, from_port, to_node, to_port } => {
            if !world.nodes.contains_key(from_node) {
                return Err(VlimoError::NodeNotFound);
            }
            let to = world.nodes.get(to_node).ok_or(VlimoError::NodeNotFound)?;
            if from_port.as_str() != "out" || !to.kind.input_ports().contains(&to_port.as_str()) {
                return Err(VlimoError::ParamType);
            }
            let extra: Vec<(NodeId, NodeId)> = world
                .pending_commands
                .values()
                .filter_map(|c| match &c.payload {
                    CommandPayload::Link { from_node: f, to_node: t, .. }
                        if c.status == CommandStatus::Pending
                            && !(f == from_node && t == to_node) =>
                    {
                        Some((f.clone(), t.clone()))
                    }
                    _ => None,
                })
                .collect();
            if world.index().would_cycle(from_node, to_node, &extra) {
                return Err(VlimoError::CycleDetected);
            }
            Ok(())
        }
        CommandPayload::Unlink { link_id } => {
            if world.edges.contains_key(link_id) { Ok(()) } else { Err(VlimoError::NodeNotFound) }
        }
        CommandPayload::Step { .. } => Ok(()),
    }
}

/// 应用单条命令到 World，返回 affected_nodes（与 dirty_set 同源）。
pub fn apply_command(world: &mut World, payload: &CommandPayload) -> Result<Vec<NodeId>, VlimoError> {
    validate_command(world, payload)?;
    let affected: BTreeSet<NodeId> = match payload {
        CommandPayload::NodeAdd { kind, params } => {
            let id = world.allocate_node_id();
            let node = Node::new(id.clone(), *kind, params.clone());
            world.nodes.insert(id.clone(), node);
            // 新增节点进入脏集合，使其因果链可被 audit 追溯（DR-02/DR-03）
            BTreeSet::from([id])
        }
        CommandPayload::NodeRemove { node_id } => {
            let mut affected = world.index().downstream_closure(&[node_id.clone()]);
            affected.remove(node_id);
            let removed_links: Vec<LinkId> = world
                .edges
                .iter()
                .filter(|(_, e)| &e.from_node == node_id || &e.to_node == node_id)
                .map(|(k, _)| k.clone())
                .collect();
            for lid in &removed_links {
                world.edges.remove(lid);
            }
            world.nodes.remove(node_id);
            for node in world.nodes.values_mut() {
                node.inputs.retain(|_, v| !removed_links.contains(v));
            }
            affected
        }
        CommandPayload::SetParam { node_id, key, value } => {
            let node = world.nodes.get_mut(node_id).ok_or(VlimoError::NodeNotFound)?;
            node.params.insert(key.clone(), *value);
            world.index().downstream_closure(&[node_id.clone()])
        }
        CommandPayload::Link { from_node, from_port, to_node, to_port } => {
            let lid = world.allocate_link_id();
            // 同一输入端口只允许一条绑定：先移除旧边
            let old = world
                .nodes
                .get_mut(to_node)
                .ok_or(VlimoError::NodeNotFound)?
                .inputs
                .insert(to_port.clone(), lid.clone());
            if let Some(old_lid) = old {
                world.edges.remove(&old_lid);
            }
            world.edges.insert(
                lid.clone(),
                Edge {
                    link_id: lid,
                    from_node: from_node.clone(),
                    from_port: from_port.clone(),
                    to_node: to_node.clone(),
                    to_port: to_port.clone(),
                },
            );
            world.index().downstream_closure(&[to_node.clone()])
        }
        CommandPayload::Unlink { link_id } => {
            let edge = world.edges.get(link_id).ok_or(VlimoError::NodeNotFound)?.clone();
            world.edges.remove(link_id);
            if let Some(node) = world.nodes.get_mut(&edge.to_node) {
                if node.inputs.get(&edge.to_port) == Some(link_id) {
                    node.inputs.remove(&edge.to_port);
                }
            }
            world.index().downstream_closure(&[edge.to_node])
        }
        CommandPayload::Step { .. } => BTreeSet::new(),
    };
    world.rebuild_derived();
    world.set_dirty(affected.clone());
    Ok(affected.into_iter().collect())
}

/// 原子提交所有 PENDING 命令：全部成功才替换 World；清空 pending 队列。
/// 返回按 CmdId 排序的 (cmd_id, affected_nodes) 列表。
pub fn apply_pending(
    world: &mut World,
) -> Result<Vec<(CmdId, Vec<NodeId>)>, VlimoError> {
    if world.pending_commands.is_empty() {
        return Ok(Vec::new());
    }
    let mut staging = world.clone();
    let mut applied = Vec::new();
    let mut dirty: BTreeSet<NodeId> = BTreeSet::new();
    let cmds: Vec<Command> = world.pending_commands.values().cloned().collect();
    for cmd in &cmds {
        if cmd.status != CommandStatus::Pending {
            continue;
        }
        let affected = apply_command(&mut staging, &cmd.payload)?;
        dirty.extend(affected.iter().cloned());
        applied.push((cmd.cmd_id.clone(), affected));
    }
    staging.pending_commands.clear();
    staging.rebuild_derived();
    staging.set_dirty(dirty);
    staging.recompute_hash();
    *world = staging;
    Ok(applied)
}

/// 从 CommandPayload 构造完整 Command（预算与幂等由 contract 层处理）。
pub fn make_command(
    id: CmdId,
    payload: CommandPayload,
    enqueue_tick: LeU64,
    cost: u32,
) -> Command {
    let kind = match &payload {
        CommandPayload::NodeAdd { .. } => CommandKind::NodeAdd,
        CommandPayload::NodeRemove { .. } => CommandKind::NodeRemove,
        CommandPayload::SetParam { .. } => CommandKind::SetParam,
        CommandPayload::Link { .. } => CommandKind::Link,
        CommandPayload::Unlink { .. } => CommandKind::Unlink,
        CommandPayload::Step { .. } => CommandKind::Step,
    };
    Command::new(id, kind, payload, enqueue_tick, cost)
}

/// 便于测试构造 BTreeMap 参数
pub fn param(k: &str, v: i64) -> (ParamName, LeI64) {
    (CanonStr::new(k), LeI64::new(v))
}
