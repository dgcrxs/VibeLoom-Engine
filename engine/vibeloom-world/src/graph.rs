//! 图派生索引（不进哈希/快照，restore 后 O(V+E) 重建）。
//! topo_order 用 Kahn + BTreeSet 队列保证确定性（docs/14, docs/25）。
use crate::error::VlimoError;
use crate::types::{Edge, LinkId, NodeId};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Default)]
pub struct GraphIndex {
    /// 去重下游集合（供 downstream_closure / would_cycle 用，那里按节点去重是正确的）
    pub out_adj: BTreeMap<NodeId, BTreeSet<NodeId>>,
    pub in_adj: BTreeMap<NodeId, BTreeSet<NodeId>>,
    /// 逐边邻接（供 Kahn 入度递减用）：同一 (from,to) 两条边必须保留两条记录，
    /// 否则 in_degree 按边累加 2 但递减只做 1 次 → 合法 DAG 被误判成环（BUG-QA-001）。
    /// 按 LinkId 排序遍历，保证确定性。
    pub out_edges: BTreeMap<NodeId, Vec<(NodeId, LinkId)>>,
    pub topo_order: Vec<NodeId>,
    pub in_degree: BTreeMap<NodeId, usize>,
    pub dirty_set: BTreeSet<NodeId>,
}

impl GraphIndex {
    pub fn rebuild(nodes: &BTreeMap<NodeId, crate::types::Node>, edges: &BTreeMap<LinkId, Edge>) -> Self {
        let mut idx = Self::default();
        for id in nodes.keys() {
            idx.out_adj.entry(id.clone()).or_default();
            idx.in_adj.entry(id.clone()).or_default();
            idx.out_edges.entry(id.clone()).or_default();
            idx.in_degree.insert(id.clone(), 0);
        }
        // edges 是 BTreeMap<LinkId, Edge>，values() 已按 LinkId 有序 → 逐边邻接顺序确定
        for e in edges.values() {
            if nodes.contains_key(&e.from_node) && nodes.contains_key(&e.to_node) {
                idx.out_adj.entry(e.from_node.clone()).or_default().insert(e.to_node.clone());
                idx.in_adj.entry(e.to_node.clone()).or_default().insert(e.from_node.clone());
                idx.out_edges.entry(e.from_node.clone()).or_default()
                    .push((e.to_node.clone(), e.link_id.clone()));
                *idx.in_degree.entry(e.to_node.clone()).or_insert(0) += 1;
            }
        }
        idx.topo_order = Self::kahn(nodes, &idx.out_edges, &idx.in_degree);
        idx
    }

    fn kahn(
        nodes: &BTreeMap<NodeId, crate::types::Node>,
        out_edges: &BTreeMap<NodeId, Vec<(NodeId, LinkId)>>,
        in_degree: &BTreeMap<NodeId, usize>,
    ) -> Vec<NodeId> {
        let mut degree = in_degree.clone();
        let mut ready: BTreeSet<NodeId> = degree
            .iter()
            .filter(|(_, &d)| d == 0)
            .map(|(k, _)| k.clone())
            .collect();
        let mut order = Vec::with_capacity(nodes.len());
        while let Some(n) = ready.pop_first() {
            order.push(n.clone());
            // 按边递减：同 (from,to) 两条边减两次，与 in_degree 按边累加口径一致
            if let Some(edges) = out_edges.get(&n) {
                for (m, _lid) in edges {
                    if let Some(d) = degree.get_mut(m) {
                        *d = d.saturating_sub(1);
                        if *d == 0 {
                            ready.insert(m.clone());
                        }
                    }
                }
            }
        }
        order
    }

    pub fn has_cycle(&self, node_count: usize) -> bool {
        self.topo_order.len() < node_count
    }

    /// 从 seeds 沿 out_adj 传播传递闭包（含 seeds 自身，由调用方决定如何使用）。
    pub fn downstream_closure(&self, seeds: &[NodeId]) -> BTreeSet<NodeId> {
        let mut visited: BTreeSet<NodeId> = BTreeSet::new();
        let mut stack: Vec<NodeId> = seeds.to_vec();
        while let Some(n) = stack.pop() {
            if !visited.insert(n.clone()) {
                continue;
            }
            if let Some(nexts) = self.out_adj.get(&n) {
                for m in nexts {
                    if !visited.contains(m) {
                        stack.push(m.clone());
                    }
                }
            }
        }
        visited
    }

    /// 检测加入 from -> to 边后是否成环（考虑 pending 中的虚拟边）。
    pub fn would_cycle(
        &self,
        from: &NodeId,
        to: &NodeId,
        extra_edges: &[(NodeId, NodeId)],
    ) -> bool {
        if from == to {
            return true;
        }
        let mut adj = self.out_adj.clone();
        for (a, b) in extra_edges {
            adj.entry(a.clone()).or_default().insert(b.clone());
        }
        let mut visited = BTreeSet::new();
        let mut stack = vec![to.clone()];
        while let Some(n) = stack.pop() {
            if &n == from {
                return true;
            }
            if !visited.insert(n.clone()) {
                continue;
            }
            if let Some(nexts) = adj.get(&n) {
                for m in nexts {
                    stack.push(m.clone());
                }
            }
        }
        false
    }

    /// 检查所有边是否无环；返回违背的节点数（调试用）
    pub fn validate_acyclic(&self, node_count: usize) -> Result<(), VlimoError> {
        if self.has_cycle(node_count) {
            Err(VlimoError::CycleDetected)
        } else {
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codec::{CanonStr, LeI64};
    use crate::types::{Edge, Node, NodeType};

    fn nid(s: &str) -> NodeId { NodeId::new(s) }
    fn lid(s: &str) -> LinkId { LinkId::new(s) }

    fn sample() -> (BTreeMap<NodeId, Node>, BTreeMap<LinkId, Edge>) {
        let mut nodes = BTreeMap::new();
        for name in ["n1", "n2", "n3"] {
            let mut p = BTreeMap::new();
            p.insert(CanonStr::new("value"), LeI64::new(1));
            nodes.insert(nid(name), Node::new(nid(name), NodeType::Const, p));
        }
        let mut edges = BTreeMap::new();
        edges.insert(lid("l1"), Edge {
            link_id: lid("l1"), from_node: nid("n1"), from_port: CanonStr::new("out"),
            to_node: nid("n3"), to_port: CanonStr::new("a"),
        });
        edges.insert(lid("l2"), Edge {
            link_id: lid("l2"), from_node: nid("n3"), from_port: CanonStr::new("out"),
            to_node: nid("n2"), to_port: CanonStr::new("a"),
        });
        (nodes, edges)
    }

    #[test]
    fn kahn_deterministic_topo_order() {
        let (nodes, edges) = sample();
        let idx = GraphIndex::rebuild(&nodes, &edges);
        assert_eq!(idx.topo_order, vec![nid("n1"), nid("n3"), nid("n2")]);
        assert!(!idx.has_cycle(nodes.len()));
        assert_eq!(idx.downstream_closure(&[nid("n1")]), BTreeSet::from([nid("n1"), nid("n3"), nid("n2")]));
        assert_eq!(idx.downstream_closure(&[nid("n2")]), BTreeSet::from([nid("n2")]));
    }

    /// BUG-QA-001 红灯回归：同一对节点 n1→n2 两条边（a、b 两个输入端口）
    /// 是合法 DAG。修复前 in_degree[n2]=2 但 Kahn 只减 1 → topo_order 缺 n2 → 误判成环。
    #[test]
    fn parallel_edges_same_pair_is_a_valid_dag() {
        let mut nodes = BTreeMap::new();
        for name in ["n1", "n2"] {
            let mut p = BTreeMap::new();
            p.insert(CanonStr::new("value"), LeI64::new(5));
            nodes.insert(nid(name), Node::new(nid(name), NodeType::Const, p));
        }
        let mut edges = BTreeMap::new();
        for (lid_, port) in [("l1", "a"), ("l2", "b")] {
            edges.insert(lid(lid_), Edge {
                link_id: lid(lid_),
                from_node: nid("n1"), from_port: CanonStr::new("out"),
                to_node: nid("n2"), to_port: CanonStr::new(port),
            });
        }
        let idx = GraphIndex::rebuild(&nodes, &edges);
        assert_eq!(idx.in_degree.get(&nid("n2")), Some(&2), "两条边应累加入度 2");
        assert_eq!(idx.topo_order, vec![nid("n1"), nid("n2")], "n2 必须出现在拓扑序");
        assert!(!idx.has_cycle(nodes.len()), "合法 DAG 不得误判成环");
        assert_eq!(idx.validate_acyclic(nodes.len()), Ok(()));
    }

    #[test]
    fn cycle_detection() {
        let (nodes, edges) = sample();
        let idx = GraphIndex::rebuild(&nodes, &edges);
        assert!(idx.would_cycle(&nid("n2"), &nid("n1"), &[]));
        assert!(!idx.would_cycle(&nid("n1"), &nid("n2"), &[]));
        assert!(idx.would_cycle(&nid("n3"), &nid("n3"), &[]));
        let mut cyc = edges.clone();
        cyc.insert(lid("l3"), Edge {
            link_id: lid("l3"), from_node: nid("n2"), from_port: CanonStr::new("out"),
            to_node: nid("n1"), to_port: CanonStr::new("a"),
        });
        let cyc_idx = GraphIndex::rebuild(&nodes, &cyc);
        assert!(cyc_idx.has_cycle(nodes.len()));
        assert_eq!(cyc_idx.validate_acyclic(nodes.len()), Err(VlimoError::CycleDetected));
    }
}
