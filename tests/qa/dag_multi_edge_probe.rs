//! QA 独立缺陷探针（红灯证据）：同一对节点间多条边导致 DAG 被误判为有环。
//! 运行：cargo test -p vibeloom-world --test dag_multi_edge_probe -- --nocapture
//! 本文件由 QA 编写，不修改任何后端实现代码；用于证明 BUG-QA-001 可稳定复现。
use std::collections::BTreeMap;
use vibeloom_world::codec::{CanonStr, LeI64};
use vibeloom_world::graph::GraphIndex;
use vibeloom_world::types::{Edge, Node, NodeId, NodeType};

fn edge(id: &str, from: &str, to: &str, port: &str) -> Edge {
    Edge {
        link_id: vibeloom_world::types::LinkId::new(id),
        from_node: NodeId::new(from),
        from_port: CanonStr::new("out"),
        to_node: NodeId::new(to),
        to_port: CanonStr::new(port),
    }
}

#[test]
fn dag_with_two_edges_same_node_pair_must_be_acyclic() {
    let mut nodes = BTreeMap::new();
    for name in ["n1", "n2"] {
        let mut p = BTreeMap::new();
        p.insert(CanonStr::new("value"), LeI64::new(5));
        nodes.insert(NodeId::new(name), Node::new(NodeId::new(name), NodeType::Const, p));
    }
    // n1 -> n2.a 与 n1 -> n2.b：同一对节点两条边，图仍是 DAG（无环）
    let mut edges = BTreeMap::new();
    edges.insert(vibeloom_world::types::LinkId::new("l1"), edge("l1", "n1", "n2", "a"));
    edges.insert(vibeloom_world::types::LinkId::new("l2"), edge("l2", "n1", "n2", "b"));

    let idx = GraphIndex::rebuild(&nodes, &edges);
    println!("topo_order = {:?}", idx.topo_order);
    println!("in_degree  = {:?}", idx.in_degree);
    println!("has_cycle  = {}", idx.has_cycle(nodes.len()));
    assert_eq!(idx.topo_order.len(), nodes.len(), "DAG 的拓扑序应包含全部节点");
    assert!(!idx.has_cycle(nodes.len()), "同一对节点两条边不构成环，必须判为无环");
}
