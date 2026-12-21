//! 绑定有效性唯一判定（docs/52 §5.5 / docs/53 §九）。
//!
//! 与 P2 的 `MoveRule → actor` 判定同构：节点 `N`（`Keyframe` / `Compositor`）的
//! `camera` 绑定有效 ⇔ 下列五条全成立；否则 `None`（结构性 `link` 仍接受，由不变量暴露）。
use vibeloom_world::{CanonStr, NodeId, NodeType, World};

/// 节点 `node_id` 的 `camera` 绑定有效性唯一判定源（`checks` / `frame` / `time` 共用）。
///
/// 五条：① `N.inputs["camera"] = lid` 存在；② `edges[lid]` 存在；③ `edge.to_node == N`；
/// ④ `edge.to_port == "camera"`；⑤ `nodes[edge.from_node].kind == Camera`。
pub fn camera_binding_of(world: &World, node_id: &NodeId) -> Option<NodeId> {
    let node = world.nodes.get(node_id)?;
    let lid = node.inputs.get(&CanonStr::new("camera"))?;
    let edge = world.edges.get(lid)?;
    if &edge.to_node != node_id {
        return None;
    }
    if edge.to_port.as_str() != "camera" {
        return None;
    }
    let from = world.nodes.get(&edge.from_node)?;
    if from.kind != NodeType::Camera {
        return None;
    }
    Some(from.node_id.clone())
}
