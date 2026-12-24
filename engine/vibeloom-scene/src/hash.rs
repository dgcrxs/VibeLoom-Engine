//! F6 场景图独立哈希域（23B）与 `scene_graph_hash` / `derived_hash` 纯函数（docs/82 §7.4 / §6.3）。
//! 本模块全整数/定点、零无序容器、零浮点依赖。
use crate::canonical::canonical_json;
use crate::limits::SCENE_GRAPH_SCHEMA_VERSION;
use crate::scene_graph::{
    DerivedMeshItem, MeshRefItem, MaterialItem, SceneGraphDescription, SceneNodeItem, Shape2DItem,
    TransformItem, UVItem, Units,
};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use vibeloom_asset::hash_hex;
use vibeloom_world::VlimoError;

///独立域串（23B，hex `564942454c4f4f4d5f5343454e455f47524150485f5631`）。
pub const SCENE_GRAPH_DOMAIN_SEP: &[u8] = b"VIBELOOM_SCENE_GRAPH_V1";
pub const SCENE_GRAPH_DOMAIN_SEP_LEN: usize = 23;

pub const DERIVE_TAG_BOX_MESH: u32 = 101;
pub const DERIVE_TAG_EXTRUDE_RECT: u32 = 102;
pub const DERIVE_TAG_EXTRUDE_POLYLINE: u32 = 103;
pub const DERIVE_TAG_MESH_ASSET_REF: u32 = 104;

/// 预映像 12 字段（声明序 = canonical 键序；排除自身与外壳私有/布局字段）。
#[derive(Serialize)]
pub struct SceneGraphPreimage<'a> {
    pub format_version: u32,
    pub scene_graph_schema_version: u32,
    pub world_schema_version: u32,
    pub source_hash: &'a str,
    pub units: &'a Units,
    pub nodes: &'a [SceneNodeItem],
    pub shape2d: &'a [Shape2DItem],
    pub transform: &'a [TransformItem],
    pub material: &'a [MaterialItem],
    pub uv: &'a [UVItem],
    pub mesh_refs: &'a [MeshRefItem],
    pub derived_meshes: &'a [DerivedMeshItem],
}

impl<'a> SceneGraphPreimage<'a> {
    pub fn from_description(sg: &'a SceneGraphDescription) -> Self {
        Self {
            format_version: sg.format_version,
            scene_graph_schema_version: sg.scene_graph_schema_version,
            world_schema_version: sg.world_schema_version,
            source_hash: &sg.source_hash,
            units: &sg.units,
            nodes: &sg.nodes,
            shape2d: &sg.shape2d,
            transform: &sg.transform,
            material: &sg.material,
            uv: &sg.uv,
            mesh_refs: &sg.mesh_refs,
            derived_meshes: &sg.derived_meshes,
        }
    }
}

/// 派生网格预映像 8 字段（声明序 = canonical 键序；排除 `derived_hash` 自身）。
#[derive(Serialize)]
pub struct DerivedMeshPreimage<'a> {
    pub node_id: &'a str,
    pub source_kind: &'static str,
    pub derive_tag: u32,
    pub vertex_count: i64,
    pub face_count: i64,
    pub vertices: &'a [[i64; 3]],
    pub faces: &'a [[i64; 3]],
    pub params: &'a BTreeMap<String, i64>,
}

fn hash_with_u32_prefix(prefix: u32, body: &str) -> String {
    let mut h = Sha256::new();
    h.update(SCENE_GRAPH_DOMAIN_SEP);
    h.update(prefix.to_le_bytes());
    h.update(body.as_bytes());
    hash_hex(&h.finalize().into())
}

/// 场景图哈希：`SHA256(23B 域 ‖ scene_graph_schema_version:LeU32 ‖ canonical_json(Preimage))`。
pub fn scene_graph_hash(pre: &SceneGraphPreimage<'_>) -> Result<String, VlimoError> {
    let body = canonical_json(pre)?;
    Ok(hash_with_u32_prefix(SCENE_GRAPH_SCHEMA_VERSION, &body))
}

/// 派生网格哈希：`SHA256(23B 域 ‖ derive_tag:LeU32 ‖ canonical_json(DerivedMeshPreimage))`。
pub fn derived_hash(pre: &DerivedMeshPreimage<'_>) -> Result<String, VlimoError> {
    let body = canonical_json(pre)?;
    Ok(hash_with_u32_prefix(pre.derive_tag, &body))
}

pub(crate) fn derived_hash_of(item: &DerivedMeshItem) -> Result<String, VlimoError> {
    derived_hash(&DerivedMeshPreimage {
        node_id: &item.node_id,
        source_kind: item.source_kind,
        derive_tag: item.derive_tag,
        vertex_count: item.vertex_count,
        face_count: item.face_count,
        vertices: &item.vertices,
        faces: &item.faces,
        params: &item.params,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn domain_sep_locked() {
        assert_eq!(SCENE_GRAPH_DOMAIN_SEP.len(), 23);
        let hex: String = SCENE_GRAPH_DOMAIN_SEP
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert_eq!(hex, "564942454c4f4f4d5f5343454e455f47524150485f5631");
    }
}
