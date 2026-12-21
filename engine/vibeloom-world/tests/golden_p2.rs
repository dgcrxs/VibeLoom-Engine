//! P2 黄金值 GH-P2-01~04 双端锁定（docs/43 §六）。
//!
//! 状态定义见 docs/43 §六；`GH-P2-01~04` 由独立 Python 参考脚本
//! `scripts/gen_gh_p2.py`（按 docs/28 §0.1 口径自算，不依赖 Rust 实现）与
//! 本文件的实测值**逐字符一致**后回填（禁止预填、禁止改值过关）。
//!
//! 口径关键点（docs/45 C-01）：`params` 为 `BTreeMap`，编码序 = UTF-8 字节序，
//! 即 Box `sx,sy,sz,x,y,z`；Actor `height,radius,x,y,z`；MoveRule `dx,dy,fall_dz,step_max`；
//! Goal `horizon,sx,sy,sz,x,y,z`（**不是**文档语义序）。
use std::collections::BTreeMap;
use vibeloom_world::{
    compute_logical_hash, CanonStr, Edge, LeI64, LinkId, LogicalHash, Node, NodeId, NodeType,
    World,
};

fn h(s: &str) -> LogicalHash {
    LogicalHash::from_hex(s).expect("valid hex")
}

fn params(pairs: &[(&str, i64)]) -> BTreeMap<CanonStr, LeI64> {
    pairs.iter().map(|(k, v)| (CanonStr::new(k), LeI64::new(*v))).collect()
}

/// 5 个 P2 节点（已应用）+ 可选 l1 边；`actor_x`/`actor_z`/`n2_z` 按黄金值状态变化。
fn p2_world(tick: u64, actor_x: i64, actor_z: i64, n2_z: i64, with_link: bool) -> World {
    let mut w = World::new(2, 0);
    let mut nodes: Vec<Node> = Vec::new();
    nodes.push(Node::new(
        NodeId::new("n1"),
        NodeType::Box,
        params(&[("x", 0), ("y", 0), ("z", 0), ("sx", 1000), ("sy", 1000), ("sz", 200)]),
    ));
    nodes.push(Node::new(
        NodeId::new("n2"),
        NodeType::Box,
        params(&[("x", 1000), ("y", 0), ("z", n2_z), ("sx", 1000), ("sy", 1000), ("sz", 400)]),
    ));
    nodes.push(Node::new(
        NodeId::new("n3"),
        NodeType::Actor,
        params(&[("radius", 200), ("height", 800), ("x", actor_x), ("y", 500), ("z", actor_z)]),
    ));
    let mut n4 = Node::new(
        NodeId::new("n4"),
        NodeType::MoveRule,
        params(&[("dx", 500), ("dy", 0), ("step_max", 300), ("fall_dz", 100)]),
    );
    if with_link {
        n4.inputs.insert(CanonStr::new("actor"), LinkId::new("l1"));
    }
    nodes.push(n4);
    nodes.push(Node::new(
        NodeId::new("n5"),
        NodeType::Goal,
        params(&[
            ("x", 1200), ("y", 300), ("z", 400), ("sx", 600), ("sy", 400), ("sz", 100), ("horizon", 3),
        ]),
    ));
    for n in nodes {
        w.nodes.insert(n.node_id.clone(), n);
    }
    if with_link {
        w.edges.insert(
            LinkId::new("l1"),
            Edge {
                link_id: LinkId::new("l1"),
                from_node: NodeId::new("n3"),
                from_port: CanonStr::new("out"),
                to_node: NodeId::new("n4"),
                to_port: CanonStr::new("actor"),
            },
        );
    }
    w.tick = vibeloom_world::LeU64::new(tick);
    w.rebuild_derived();
    w.recompute_hash();
    w
}

#[test]
fn gh_p2_01_not_linked_tick_1() {
    let w = p2_world(1, 500, 200, 0, false);
    assert_eq!(compute_logical_hash(&w).unwrap(), h(
        "0x8d95600ec253bd7f4b4baaae3bbdf951346039b8346a0cd3f2713730e0393e06"));
}

#[test]
fn gh_p2_02_linked_first_move_tick_2() {
    let w = p2_world(2, 1000, 400, 0, true);
    assert_eq!(compute_logical_hash(&w).unwrap(), h(
        "0x8b4bb1f3fbb87636b6e69e91293728242fd0daefc05806b852d942709c71ea56"));
}

#[test]
fn gh_p2_03_in_goal_tick_3() {
    let w = p2_world(3, 1500, 400, 0, true);
    assert_eq!(compute_logical_hash(&w).unwrap(), h(
        "0x291427c9dbcbc20b460a6418163b687c979d8f7cab55818be11407574164d15c"));
}

#[test]
fn gh_p2_04_platform_raised_tick_4() {
    let w = p2_world(4, 2000, 700, 300, true);
    assert_eq!(compute_logical_hash(&w).unwrap(), h(
        "0x482a5bd880700dff6825d9d2399b29cda342a9155cde7b57f3a8df21568a78b5"));
}

/// 实测打印（`--nocapture` 可见）：供与 Python 参考脚本逐字符比对。
#[test]
fn gh_p2_measured_dump() {
    for (name, w) in [
        ("GH-P2-01", p2_world(1, 500, 200, 0, false)),
        ("GH-P2-02", p2_world(2, 1000, 400, 0, true)),
        ("GH-P2-03", p2_world(3, 1500, 400, 0, true)),
        ("GH-P2-04", p2_world(4, 2000, 700, 300, true)),
    ] {
        let proj = postcard::to_allocvec(&w.logical_state_projection()).unwrap();
        println!("{name} measured = {}", compute_logical_hash(&w).unwrap().to_hex());
        println!("{name} projection_len = {}", proj.len());
        let hex: String = proj.iter().map(|b| format!("{b:02x}")).collect();
        println!("{name} projection_hex = {hex}");
    }
}
