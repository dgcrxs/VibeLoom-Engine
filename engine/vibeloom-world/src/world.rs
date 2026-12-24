//! World：状态主权载体（docs/22 §5）。
//! 运行期派生索引与 ID 计数器不进哈希/快照，restore 后 O(V+E) 重建（T2）。
use crate::codec::{CanonStr, LeI64, LeU32, LeU64};
use crate::graph::GraphIndex;
use crate::hash::compute_logical_hash;
use crate::types::*;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug)]
pub struct World {
    pub nodes: BTreeMap<NodeId, Node>,
    pub edges: BTreeMap<LinkId, Edge>,
    pub components: BTreeMap<ModuleId, ComponentState>,
    pub resources: BTreeMap<ResourceId, ResourceMeta>,
    pub rng: RngState,
    pub tick: LeU64,
    pub eval_mode: EvalMode,
    pub pending_commands: BTreeMap<CmdId, Command>,
    pub schema_version: LeU32,
    pub logical_hash: LogicalHash,
    // 以下派生，不进哈希/快照
    next_cmd_seq: u64,
    next_node_seq: u64,
    next_link_seq: u64,
    index: GraphIndex,
}

impl World {
    pub fn new(schema_version: u32, seed: u64) -> Self {
        let mut w = Self {
            nodes: BTreeMap::new(),
            edges: BTreeMap::new(),
            components: BTreeMap::new(),
            resources: BTreeMap::new(),
            rng: RngState { state: LeU64::new(seed) },
            tick: LeU64::new(0),
            eval_mode: EvalMode::Edit,
            pending_commands: BTreeMap::new(),
            schema_version: LeU32::new(schema_version),
            logical_hash: LogicalHash::default(),
            next_cmd_seq: 1,
            next_node_seq: 1,
            next_link_seq: 1,
            index: GraphIndex::default(),
        };
        w.recompute_hash();
        w
    }

    /// 哈希白名单唯一实现：严禁出现派生缓存/布局元数据标识符。
    pub fn logical_state_projection(&self) -> LogicalStateProjection {
        let nodes = self
            .nodes
            .iter()
            .map(|(id, n)| {
                (
                    id.clone(),
                    NodeProjection {
                        kind: n.kind.to_code(),
                        params: n.params.clone(),
                        inputs: n.inputs.clone(),
                    },
                )
            })
            .collect();
        let edges = self
            .edges
            .iter()
            .map(|(id, e)| {
                (
                    id.clone(),
                    EdgeProjection {
                        from_node: e.from_node.clone(),
                        from_port: e.from_port.clone(),
                        to_node: e.to_node.clone(),
                        to_port: e.to_port.clone(),
                    },
                )
            })
            .collect();
        let pending = self
            .pending_commands
            .iter()
            .map(|(id, c)| {
                (
                    id.clone(),
                    CommandProjection {
                        kind: c.kind.to_code(),
                        payload: c.payload.clone(),
                        status: c.status.to_code(),
                        enqueue_tick: c.enqueue_tick,
                        cost: c.cost,
                    },
                )
            })
            .collect();
        LogicalStateProjection {
            nodes,
            edges,
            eval_mode: self.eval_mode.to_code(),
            rng_state: self.rng.state,
            tick: self.tick,
            pending,
        }
    }

    pub fn recompute_hash(&mut self) -> LogicalHash {
        self.logical_hash = compute_logical_hash(self).expect("canonical encode is infallible");
        self.logical_hash
    }

    pub fn hash(&self) -> LogicalHash {
        self.logical_hash
    }

    pub fn index(&self) -> &GraphIndex {
        &self.index
    }

    /// 设置派生脏集合（affected_nodes 与 dirty_set 同源，DR-02）。
    pub fn set_dirty(&mut self, set: BTreeSet<NodeId>) {
        self.index.dirty_set = set;
    }

    pub fn rebuild_derived(&mut self) {
        self.index = GraphIndex::rebuild(&self.nodes, &self.edges);
        self.next_node_seq = max_num_suffix(self.nodes.keys().map(|k| k.as_str())) + 1;
        self.next_link_seq = max_num_suffix(self.edges.keys().map(|k| k.as_str())) + 1;
        self.next_cmd_seq = max_num_suffix(self.pending_commands.keys().map(|k| k.as_str())) + 1;
    }

    pub fn allocate_node_id(&mut self) -> NodeId {
        let id = NodeId::new(&format!("n{}", self.next_node_seq));
        self.next_node_seq += 1;
        id
    }
    pub fn allocate_link_id(&mut self) -> LinkId {
        let id = LinkId::new(&format!("l{}", self.next_link_seq));
        self.next_link_seq += 1;
        id
    }
    pub fn allocate_cmd_id(&mut self) -> CmdId {
        let id = CmdId::new(&format!("c{}", self.next_cmd_seq));
        self.next_cmd_seq += 1;
        id
    }
    pub fn peek_node_id(&self) -> NodeId {
        NodeId::new(&format!("n{}", self.next_node_seq))
    }
    pub fn peek_link_id(&self) -> LinkId {
        LinkId::new(&format!("l{}", self.next_link_seq))
    }
    pub fn peek_link_id_offset(&self, offset: u64) -> LinkId {
        LinkId::new(&format!("l{}", self.next_link_seq + offset))
    }
    /// 从事件日志恢复幂等键计数器（T2：不进快照，由历史事件+待处理队列推导）。
    pub fn bump_cmd_seq_from<'a>(&mut self, ids: impl Iterator<Item = &'a str>) {
        let max_seen = max_num_suffix(ids);
        self.next_cmd_seq = self.next_cmd_seq.max(max_seen + 1);
    }

    pub fn to_payload(&self, snapshot_id: SnapshotId) -> SnapshotPayload {
        SnapshotPayload {
            graph: GraphSnapshot {
                nodes: self.nodes.clone(),
                edges: self.edges.clone(),
            },
            components: self.components.clone(),
            resources: self.resources.clone(),
            rng: self.rng.clone(),
            tick: self.tick,
            eval_mode: self.eval_mode,
            pending_commands: self.pending_commands.clone(),
            schema_version: self.schema_version,
            snapshot_id,
            logical_hash: self.logical_hash,
        }
    }

    /// 从快照 payload 构造临时 World（失败不触碰原 World）。
    /// 版本准入（docs/73 A-F5-17 单源）：`schema_version ∉ {1,2,3,4,5}` 或任一节点
    /// `min_schema_version() > schema_version` → `ERR_SCHEMA_VERSION_UNSUPPORTED`（先于任何状态构造/哈希比对）。
    pub fn from_payload(payload: &SnapshotPayload) -> Result<Self, crate::error::VlimoError> {
        check_schema_version(
            payload.schema_version.value(),
            payload.graph.nodes.values().map(|n| n.kind),
        )?;
        let mut w = Self {
            nodes: payload.graph.nodes.clone(),
            edges: payload.graph.edges.clone(),
            components: payload.components.clone(),
            resources: payload.resources.clone(),
            rng: payload.rng.clone(),
            tick: payload.tick,
            eval_mode: payload.eval_mode,
            pending_commands: payload.pending_commands.clone(),
            schema_version: payload.schema_version,
            logical_hash: payload.logical_hash,
            next_cmd_seq: 1,
            next_node_seq: 1,
            next_link_seq: 1,
            index: GraphIndex::default(),
        };
        w.rebuild_derived();
        w.recompute_hash();
        if w.logical_hash != payload.logical_hash {
            return Err(crate::error::VlimoError::HashMismatch);
        }
        Ok(w)
    }

    /// 派生节点运行态（不进哈希/快照）。
    pub fn node_runtime_state(&self, id: &NodeId) -> NodeRuntimeState {
        let Some(n) = self.nodes.get(id) else {
            return NodeRuntimeState::Error;
        };
        if self.index.dirty_set.contains(id) {
            return NodeRuntimeState::Dirty;
        }
        match n.kind.input_ports() {
            [] => NodeRuntimeState::Active,
            ports => {
                if ports.iter().all(|p| n.inputs.contains_key(&CanonStr::new(p))) {
                    NodeRuntimeState::Active
                } else {
                    NodeRuntimeState::Unresolved
                }
            }
        }
    }

    /// 单一判定源（docs/45 C-02）：世界是否含**已应用** P2 节点（disc 5..8）。
    /// `pending` 未应用不计；`validate` 规则集扩展与 `eval_incremental` 的 dirty 并入共用本函数。
    pub fn has_p2_nodes(&self) -> bool {
        self.nodes.values().any(|n| n.kind.is_p2())
    }

    /// 单一判定源（docs/54 §2.2）：世界是否含**已应用** P3 节点（disc 9..11）。
    /// 与 `has_p2_nodes` 同源口径：只看 `world.nodes`，`pending_commands` 未应用不计。
    pub fn has_p3_nodes(&self) -> bool {
        self.nodes.values().any(|n| n.kind.is_p3())
    }

    /// 单一判定源（docs/82 §4.2）：世界是否含**已应用** F6 节点（disc 13..18）。
    /// 与 `has_p2_nodes` 同源口径：只看 `world.nodes`，`pending_commands` 未应用不计。
    pub fn has_f6_nodes(&self) -> bool {
        self.nodes.values().any(|n| n.kind.is_f6())
    }
}

/// 支持的 `schema_version` 集合 = {1, 2, 3, 4, 5}（docs/81 C-10 / docs/82 §4.2，唯一权威）。
pub const SCHEMA_VERSION_SUPPORTED: [u32; 5] = [1, 2, 3, 4, 5];

/// 校验 schema 版本准入（加载 / 快照 / 跨版本）单一判定源（docs/73 A-F5-17）：
/// ① `sv ∉ {1,2,3,4,5}` → 拒；② 任一节点 `kind.min_schema_version() > sv` → 拒。
/// 对 v1~4 与旧 13 类节点判定结果逐例等价；一律 `ERR_SCHEMA_VERSION_UNSUPPORTED`。
pub fn check_schema_version(
    schema_version: u32,
    mut nodes: impl Iterator<Item = NodeType>,
) -> Result<(), crate::error::VlimoError> {
    if !SCHEMA_VERSION_SUPPORTED.contains(&schema_version) {
        return Err(crate::error::VlimoError::SchemaVersionUnsupported);
    }
    if nodes.any(|k| k.min_schema_version() > schema_version) {
        return Err(crate::error::VlimoError::SchemaVersionUnsupported);
    }
    Ok(())
}

/// 唯一位置写入口（docs/41 §五）：只改 `Actor.params` 的 `x/y/z` 三键的值（不增键、不改结构）。
/// 写值已由领域层 `i64::try_from` 校验收窄，逐字节进哈希与快照。
pub fn apply_actor_moves(
    world: &mut World,
    moves: &[crate::types::ActorMove],
) -> Result<(), crate::error::VlimoError> {
    for mv in moves {
        let node = world
            .nodes
            .get_mut(&mv.node_id)
            .ok_or(crate::error::VlimoError::NodeNotFound)?;
        if node.kind != NodeType::Actor {
            return Err(crate::error::VlimoError::ParamType);
        }
        node.params.insert(CanonStr::new("x"), LeI64::new(mv.x));
        node.params.insert(CanonStr::new("y"), LeI64::new(mv.y));
        node.params.insert(CanonStr::new("z"), LeI64::new(mv.z));
    }
    Ok(())
}

fn max_num_suffix<'a>(keys: impl Iterator<Item = &'a str>) -> u64 {
    keys.filter_map(|k| {
        let rest = k.trim_start_matches(|c: char| !c.is_ascii_digit());
        rest.parse::<u64>().ok()
    })
    .max()
    .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codec::{CanonStr, LeI128, LeI64};

    #[test]
    fn projection_excludes_cache_and_metadata() {
        let mut w = World::new(1, 0);
        let mut params = BTreeMap::new();
        params.insert(CanonStr::new("value"), LeI64::new(5));
        let mut n = Node::new(NodeId::new("n1"), NodeType::Const, params);
        n.value_cache = Some(LeI128::new(999));
        n.cache_fingerprint = Some(LogicalHash::from_bytes([7u8; 32]));
        w.nodes.insert(n.node_id.clone(), n);
        w.components.insert(
            ModuleId::new("m1"),
            ComponentState {
                module_id: ModuleId::new("m1"),
                abi_version: LeU32::new(1),
                projection: BTreeMap::new(),
            },
        );
        let bytes = postcard::to_allocvec(&w.logical_state_projection()).unwrap();
        // 与 GH-03 完全一致：缓存/组件不进哈希
        assert_eq!(bytes.len(), 52);
        assert_eq!(compute_logical_hash(&w).unwrap().to_hex(),
            "0x8cd673c89d6c8caa3cdb4277845ebda28fa244faebe47496afa8b47a9f74c9c2");
    }

    #[test]
    fn derived_id_allocation_after_restore() {
        let mut w = World::new(1, 0);
        let mut params = BTreeMap::new();
        params.insert(CanonStr::new("value"), LeI64::new(5));
        w.nodes.insert(NodeId::new("n7"), Node::new(NodeId::new("n7"), NodeType::Const, params));
        w.rebuild_derived();
        w.recompute_hash();
        assert_eq!(w.allocate_node_id().as_str(), "n8");
        let payload = w.to_payload(SnapshotId::new("s1"));
        let mut w2 = World::from_payload(&payload).unwrap();
        assert_eq!(w2.allocate_node_id().as_str(), "n8");
    }
}
