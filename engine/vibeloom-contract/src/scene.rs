//! F6 场景图只读契约面（全 `&self`；不 persist / record_event / recompute_hash /
//! budget.check / eval_edit / tick_once / 读壁钟；只看已应用节点，忽略 pending_commands）。
//! 本模块只产 DTO/字节；`--out` 落盘在 CLI 层（docs/82 A-F6-11）。
use crate::Contract;
use vibeloom_scene::{SceneGraphDescription, SceneMeshReport};
use vibeloom_world::{NodeId, VlimoError};

pub trait SceneApi {
    /// 只读投影 F6 场景图描述（含 scene_graph_hash；校验绑定与 AssetRef 一致性）
    fn project_scene_graph(&self) -> Result<SceneGraphDescription, VlimoError>;

    /// 只读导出场景图描述 canonical JSON 文本（末尾恰一个 LF；超 8 MiB → BUDGET_EXCEEDED）
    fn scene_graph_json(&self) -> Result<String, VlimoError>;

    /// 只读导出节点网格描述符（None → 全部；Some(id) → 仅该项）
    fn scene_meshes(&self, node: Option<&NodeId>) -> Result<SceneMeshReport, VlimoError>;
}

impl SceneApi for Contract {
    fn project_scene_graph(&self) -> Result<SceneGraphDescription, VlimoError> {
        let store = vibeloom_asset::store::AssetStore::from_store(&self.store);
        vibeloom_scene::project_scene_graph(&self.world, &store)
    }

    fn scene_graph_json(&self) -> Result<String, VlimoError> {
        let store = vibeloom_asset::store::AssetStore::from_store(&self.store);
        vibeloom_scene::scene_graph_json(&self.world, &store)
    }

    fn scene_meshes(&self, node: Option<&NodeId>) -> Result<SceneMeshReport, VlimoError> {
        let store = vibeloom_asset::store::AssetStore::from_store(&self.store);
        vibeloom_scene::scene_meshes(&self.world, &store, node)
    }
}
