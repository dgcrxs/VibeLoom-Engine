//! 查询面：只读，零 &mut World（NFR-05 / IV-03，CI 静态检查）。
use crate::Contract;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use vibeloom_world::{
    CanonStr, Edge, Event, LeI128, LeI64, LeU64, LinkId, LogicalHash, NodeId, NodeRuntimeState,
    NodeType, ParamName, PortName, VlimoError,
};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StateSlice {
    pub node_id: NodeId,
    pub kind: NodeType,
    pub params: BTreeMap<ParamName, LeI64>,
    pub inputs: BTreeMap<PortName, LinkId>,
    pub node_state: NodeRuntimeState,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ValueView {
    pub node_id: NodeId,
    pub value: LeI128,
    pub fingerprint: LogicalHash,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NodeView {
    pub node_id: NodeId,
    pub kind: NodeType,
    pub params: BTreeMap<ParamName, vibeloom_world::LeI64>,
    pub inputs: BTreeMap<PortName, LinkId>,
    pub node_state: NodeRuntimeState,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LinkView {
    pub link_id: LinkId,
    pub from_node: NodeId,
    pub from_port: PortName,
    pub to_node: NodeId,
    pub to_port: PortName,
}
impl From<&Edge> for LinkView {
    fn from(e: &Edge) -> Self {
        Self {
            link_id: e.link_id.clone(),
            from_node: e.from_node.clone(),
            from_port: e.from_port.clone(),
            to_node: e.to_node.clone(),
            to_port: e.to_port.clone(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GraphFormat {
    Json,
    Dot,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GraphView {
    pub nodes: Vec<NodeView>,
    pub links: Vec<LinkView>,
    pub dot: Option<CanonStr>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AuditTarget {
    ByNode(NodeId),
    ByHash(LogicalHash),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuditReport {
    pub target: AuditTarget,
    pub causal_chain: Vec<Event>,
    pub diff_sources: Vec<CanonStr>,
}

pub trait QueryApi {
    fn state(&self, target: &NodeId) -> Result<StateSlice, VlimoError>;
    fn result(&self, target: &NodeId) -> Result<ValueView, VlimoError>;
    fn hash(&self) -> LogicalHash;
    fn graph(&self, format: GraphFormat) -> GraphView;
    fn node_list(&self, filter: Option<NodeType>) -> Vec<NodeView>;
    fn events(&self, since: LeU64, limit: usize) -> Vec<Event>;
    fn audit(&self, target: AuditTarget) -> Result<AuditReport, VlimoError>;
}

impl QueryApi for Contract {
    fn state(&self, target: &NodeId) -> Result<StateSlice, VlimoError> {
        let n = self.world.nodes.get(target).ok_or(VlimoError::NodeNotFound)?;
        Ok(StateSlice {
            node_id: n.node_id.clone(),
            kind: n.kind,
            params: n.params.clone(),
            inputs: n.inputs.clone(),
            node_state: self.world.node_runtime_state(target),
        })
    }

    fn result(&self, target: &NodeId) -> Result<ValueView, VlimoError> {
        let n = self.world.nodes.get(target).ok_or(VlimoError::NodeNotFound)?;
        Ok(ValueView {
            node_id: n.node_id.clone(),
            value: n.value_cache.ok_or(VlimoError::EvalError)?,
            fingerprint: n.cache_fingerprint.unwrap_or_default(),
        })
    }

    fn hash(&self) -> LogicalHash {
        self.world.hash()
    }

    fn graph(&self, format: GraphFormat) -> GraphView {
        let nodes = self.node_list(None);
        let links: Vec<LinkView> = self.world.edges.values().map(LinkView::from).collect();
        let dot = if format == GraphFormat::Dot {
            let mut s = String::from("digraph vibeloom {\n");
            for n in &nodes {
                s.push_str(&format!("  \"{}\" [label=\"{}:{}\"];\n",
                    n.node_id.as_str(), n.node_id.as_str(), n.kind.code_name()));
            }
            for e in &links {
                s.push_str(&format!("  \"{}\" -> \"{}\" [label=\"{}->{}\"];\n",
                    e.from_node.as_str(), e.to_node.as_str(), e.from_port.as_str(), e.to_port.as_str()));
            }
            s.push_str("}\n");
            Some(CanonStr::new(&s))
        } else {
            None
        };
        GraphView { nodes, links, dot }
    }

    fn node_list(&self, filter: Option<NodeType>) -> Vec<NodeView> {
        self.world
            .nodes
            .values()
            .filter(|n| filter.map_or(true, |f| n.kind == f))
            .map(|n| NodeView {
                node_id: n.node_id.clone(),
                kind: n.kind,
                params: n.params.clone(),
                inputs: n.inputs.clone(),
                node_state: self.world.node_runtime_state(&n.node_id),
            })
            .collect()
    }

    fn events(&self, since: LeU64, limit: usize) -> Vec<Event> {
        self.events.since(since.value(), limit)
    }

    fn audit(&self, target: AuditTarget) -> Result<AuditReport, VlimoError> {
        if let AuditTarget::ByNode(id) = &target {
            if !self.world.nodes.contains_key(id) {
                return Err(VlimoError::NodeNotFound);
            }
        }
        let mut chain = Vec::new();
        let mut diffs = Vec::new();
        for e in &self.events.events {
            let matched = match &target {
                AuditTarget::ByNode(id) => e.affected_nodes.contains(id),
                AuditTarget::ByHash(h) => e.hash_after == *h || e.hash_before == *h,
            };
            if matched {
                chain.push(e.clone());
                for c in &e.cmd_ids {
                    diffs.push(CanonStr::new(&format!(
                        "{}: {} (tick={}, affected={})",
                        c.as_str(),
                        e.event_type.as_str(),
                        e.tick.value(),
                        e.affected_nodes.len()
                    )));
                }
            }
        }
        Ok(AuditReport {
            target,
            causal_chain: chain,
            diff_sources: diffs,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Contract;
    #[test]
    fn read_only_queries_do_not_change_hash() {
        let root = std::env::temp_dir().join(format!("vloom_q_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        // v0.1 黄金值口径（GH-01/GH-04）以 sv=1 复现；默认 init 已改 sv=2（docs/44 §七-1）
        let c = Contract::init_with_schema_version(&root, 0, 1).unwrap();
        let h = c.hash();
        assert_eq!(h.to_hex(), "0xefa0a4dcb4efa7160a16b95752972d41be77b0eae07deb0e8d5e7861d03393d1");
        assert!(c.node_list(None).is_empty());
        assert_eq!(c.graph(GraphFormat::Json).nodes.len(), 0);
        assert_eq!(c.events(LeU64::new(0), 10).len(), 0);
        assert_eq!(c.audit(AuditTarget::ByNode(NodeId::new("n1"))), Err(VlimoError::NodeNotFound));
        assert_eq!(c.hash(), h);
        let _ = std::fs::remove_dir_all(&root);
    }
}
