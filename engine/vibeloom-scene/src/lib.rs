//! F6 只读场景几何与材质领域 crate（docs/82 §2.2 / §4.1）。
//!
//! 铁律：给定 `&World` 与 F5 资产库只读句柄，回答「6 类几何/材质描述符是否合法、
//! 2D/3D 派生网格是什么、确定性场景图描述与 `scene_graph_hash` 是什么」；
//! **全只读 `&World` / `&self`，零 `&mut World`，零写文件、零写事件、零消费预算、零壁钟、零随机**。
//! 渲染层浮点换算独立隔离，绝不被任何哈希/投影/派生模块引用。
//! 严禁修改 F4 `observe` / `VIBELOOM_SCENE_V1` / `scene_hash`。
pub mod binding;
pub mod canonical;
pub mod derive;
pub mod descriptor;
pub mod float_view;
pub mod hash;
pub mod limits;
pub mod report;
pub mod scene_graph;

pub use binding::{hash_mismatch_locator, validate_asset_ref, validate_bindings};
pub use canonical::{canonical_json, canonical_json_line};
pub use derive::{derive_extrude, derive_mesh_node, box_mesh_faces, box_mesh_vertices};
pub use hash::{
    derived_hash, scene_graph_hash, DerivedMeshPreimage, SceneGraphPreimage,
    DERIVE_TAG_BOX_MESH, DERIVE_TAG_EXTRUDE_POLYLINE, DERIVE_TAG_EXTRUDE_RECT,
    DERIVE_TAG_MESH_ASSET_REF, SCENE_GRAPH_DOMAIN_SEP, SCENE_GRAPH_DOMAIN_SEP_LEN,
};
pub use limits::*;
pub use report::{DescribeData, MeshItem, SceneMeshReport};
pub use scene_graph::{
    project_scene_graph, scene_graph_json, scene_meshes, DerivedMeshItem, MeshRefItem,
    MaterialItem, RenderHints, SceneGraphDescription, SceneNodeItem, Shape2DData, Shape2DItem,
    TransformItem, Units, UVItem,
};
