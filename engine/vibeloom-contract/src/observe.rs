//! 只读场景观察者契约面（`ObserveApi` + 唯一 JSON 序列化入口，docs/66 §二）。
//!
//! 只读保证（INV-F4-01/02）：全 `&self`；零 `&mut World`、零 `mem::replace`；
//! 不 `persist` / `record_event` / `recompute_hash` / `budget.check` / 读壁钟；
//! 只看已应用节点，忽略 `pending_commands`；不启用 `EvalMode::Render`。
use crate::Contract;
use vibeloom_observe::{
    check_json_size, scene_svg, SceneDescription, MAX_SCENE_JSON_BYTES,
};
use vibeloom_world::{NodeId, VlimoError};

/// 只读场景观察者（1 方法，全 `&self`；单一实现委托 `vibeloom_observe::project_scene`）。
pub trait ObserveApi {
    fn project_scene(
        &self,
        compositor: Option<&NodeId>,
        t_ms: Option<i64>,
    ) -> Result<SceneDescription, VlimoError>;
}

impl ObserveApi for Contract {
    fn project_scene(
        &self,
        compositor: Option<&NodeId>,
        t_ms: Option<i64>,
    ) -> Result<SceneDescription, VlimoError> {
        vibeloom_observe::project_scene(&self.world, compositor, t_ms)
    }
}

/// 唯一 JSON 序列化入口：字段声明序 = docs/65 §3.1 固定键序；
/// 紧凑单行 + 末尾恰一个 LF；不受 `--pretty` 影响（A-52-05 / A-64-03 同款）。
/// 序列化后执行 JSON ≤ 1 MiB 护栏（超限 → `BUDGET_EXCEEDED`，零副作用）。
pub fn scene_json(scene: &SceneDescription) -> Result<String, VlimoError> {
    let mut text = serde_json::to_string(scene).map_err(|_| VlimoError::SchemaInvalid)?;
    text.push('\n');
    check_json_size(text.as_bytes())?;
    Ok(text)
}

/// 唯一确定性 SVG 线框序列化入口（与 `scene_json` 同一投影、同一 source_hash）。
/// SVG 规模由 `observe::svg` 的 `MAX_SVG_LINES`（4096×12）护栏约束。
pub fn scene_svg_text(scene: &SceneDescription) -> Result<String, VlimoError> {
    scene_svg(scene)
}

/// 冻结的 JSON 字节上界（供 CLI/测试复用，避免重复常量）。
pub const SCENE_JSON_MAX_BYTES: usize = MAX_SCENE_JSON_BYTES;
