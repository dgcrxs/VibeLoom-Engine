//! CLI 成功回执 DTO（`SCENE_OK` 的 `data` 载荷；docs/84 §3.3 / §8.3，字段声明序 = JSON 键序）。
use crate::scene_graph::SceneGraphDescription;
use serde::Serialize;

/// `scene describe` 的 `data`（8 键；`out` 仅给 `--out` 时出现）。
#[derive(Clone, Debug, Serialize)]
pub struct DescribeData {
    pub scene_graph_hash: String,
    pub source_hash: String,
    pub world_schema_version: u32,
    pub scene_graph_schema_version: u32,
    pub node_count: usize,
    pub derived_mesh_count: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub out: Option<String>,
    pub scene_graph: SceneGraphDescription,
}

/// `scene mesh` 的 `meshes[]` 摘要元素（5 键）。
#[derive(Clone, Debug, Serialize)]
pub struct MeshItem {
    pub node_id: String,
    pub source_kind: &'static str,
    pub vertex_count: i64,
    pub face_count: i64,
    pub derived_hash: String,
}

/// `scene mesh` 的 `data`（4 键）。
#[derive(Clone, Debug, Serialize)]
pub struct SceneMeshReport {
    pub mesh_count: usize,
    pub meshes: Vec<MeshItem>,
    pub source_hash: String,
    pub scene_graph_hash: String,
}
