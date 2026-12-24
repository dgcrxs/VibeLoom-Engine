//! 场景图绑定与引用不变量（INV-F6-10，docs/82 §5.9 / docs/83 §4.7）。
//! 端口/环检测由内核保证，本层补源节点类型校验与 AssetRef ↔ blob 一致性校验（全只读）。
use vibeloom_asset::{sha256_from_h, AssetKind, AssetStore, FormatDigest};
use vibeloom_world::{CanonStr, NodeId, NodeType, VlimoError, World};

/// `Mesh(src=0)` / `Material(tex=1)` 的 AssetRef 一致性校验（唯一读取入口 `AssetStore::read_blob`）。
/// - blob 缺失/不可读/符号链接 → `RESTORE_FAIL`
/// - `sha256(blob) != sha256_from_h(h)` 或 `len != blob.len()` → `HASH_MISMATCH`
/// - `kind` 与 blob 实际格式不符或非法 → `ERR_SCHEMA_INVALID`
pub fn validate_asset_ref(
    store: &AssetStore,
    h: &[i64; 4],
    len: i64,
    kind: i64,
) -> Result<[u8; 32], VlimoError> {
    let sha = sha256_from_h(h);
    let bytes = store.read_blob(&sha)?;
    if bytes.len() as i64 != len {
        return Err(VlimoError::HashMismatch);
    }
    let k = AssetKind::from_code(kind).map_err(|_| VlimoError::SchemaInvalid)?;
    FormatDigest::from_bytes(k, &bytes).map_err(|_| VlimoError::SchemaInvalid)?;
    Ok(sha)
}

/// 校验单个输入端口绑定；返回绑定的源 `NodeId`（`None` 表示未绑定）。
fn check_port(
    world: &World,
    node_id: &NodeId,
    port: &str,
    allowed: &[NodeType],
    required: bool,
) -> Result<Option<NodeId>, VlimoError> {
    let node = world.nodes.get(node_id).ok_or(VlimoError::NodeNotFound)?;
    let Some(lid) = node.inputs.get(&CanonStr::new(port)) else {
        if required {
            return Err(VlimoError::ParamType);
        }
        return Ok(None);
    };
    let edge = world.edges.get(lid).ok_or(VlimoError::NodeNotFound)?;
    if edge.to_node != *node_id
        || edge.from_port.as_str() != "out"
        || edge.to_port.as_str() != port
    {
        return Err(VlimoError::ParamType);
    }
    let src = world.nodes.get(&edge.from_node).ok_or(VlimoError::NodeNotFound)?;
    if !allowed.contains(&src.kind) {
        return Err(VlimoError::ParamType);
    }
    Ok(Some(edge.from_node.clone()))
}

/// 定位 `HASH_MISMATCH` 的极简 locator（A-84-04：`blob:0x<64hex>`），绝不含绝对路径。
/// 仅在 `validate_asset_ref` 已返回 `HashMismatch` 后由 CLI 调用，只读。
pub fn hash_mismatch_locator(world: &World, store: &AssetStore) -> String {
    use vibeloom_asset::{hash_hex, sha256_from_h};
    use vibeloom_world::CanonStr;
    let get = |params: &std::collections::BTreeMap<CanonStr, vibeloom_world::LeI64>, k: &str| -> Option<i64> {
        params.get(&CanonStr::new(k)).map(|v| v.value())
    };
    for node in world.nodes.values() {
        let h = match node.kind {
            vibeloom_world::NodeType::Mesh if get(&node.params, "src") == Some(0) => Some([
                get(&node.params, "h0").unwrap_or(0),
                get(&node.params, "h1").unwrap_or(0),
                get(&node.params, "h2").unwrap_or(0),
                get(&node.params, "h3").unwrap_or(0),
            ]),
            vibeloom_world::NodeType::Material if get(&node.params, "tex") == Some(1) => Some([
                get(&node.params, "h0").unwrap_or(0),
                get(&node.params, "h1").unwrap_or(0),
                get(&node.params, "h2").unwrap_or(0),
                get(&node.params, "h3").unwrap_or(0),
            ]),
            _ => None,
        };
        if let Some(h) = h {
            let sha = sha256_from_h(&h);
            if let Ok(bytes) = store.read_blob(&sha) {
                if bytes.len() as i64 != get(&node.params, "len").unwrap_or(-1) {
                    return format!("blob:{}", hash_hex(&sha));
                }
            }
        }
    }
    "derived_hash".to_string()
}

/// 场景图绑定不变量总校验（内核已拦环，本层二次确认并做类型校验）。
pub fn validate_bindings(world: &World) -> Result<(), VlimoError> {
    if world.index().has_cycle(world.nodes.len()) {
        return Err(VlimoError::CycleDetected);
    }
    for (id, node) in &world.nodes {
        match node.kind {
            NodeType::Transform => {
                check_port(
                    world,
                    id,
                    "input",
                    &[
                        NodeType::Shape2D,
                        NodeType::Mesh,
                        NodeType::Box,
                        NodeType::Extrude,
                        NodeType::Transform,
                    ],
                    false,
                )?;
            }
            NodeType::Extrude => {
                check_port(world, id, "contour", &[NodeType::Shape2D], true)?;
            }
            _ => {}
        }
    }
    Ok(())
}
