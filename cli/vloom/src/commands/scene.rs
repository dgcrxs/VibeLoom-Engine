//! `vloom scene` 命令组（F6，docs/84 §3）：`describe [--out <file>]` / `mesh [--node <id>]`。
//! 检查次序 A-84-08：① clap → ② `guard_out_path` 前置 → ③ `open` → ④ 只读投影 → ⑤ 原子写 → ⑥ `succeed`。
//! 零 `&mut World`、零写 World、不消费预算；失败仅 `HASH_MISMATCH` 带 `data.failed`（A-84-04）。
use crate::commands::{frame, open};
use crate::output::{fail_data, fail_error, succeed};
use serde_json::json;
use std::path::Path;
use vibeloom_asset::AssetStore;
use vibeloom_contract::{DescribeData, SceneApi};
use vibeloom_scene::{hash_mismatch_locator, MAX_SCENE_GRAPH_JSON_BYTES};
use vibeloom_world::{NodeId, VlimoError};

fn fail_readonly(e: VlimoError, root: &Path, seed: Option<i64>, budget: Option<u32>, pretty: bool) -> ! {
    if e == VlimoError::HashMismatch {
        let locator = match open(root, seed, budget) {
            Ok(c) => hash_mismatch_locator(&c.world, &AssetStore::from_store(&c.store)),
            Err(_) => "derived_hash".to_string(),
        };
        fail_data("HASH_MISMATCH", "asset blob digest mismatch", json!({"failed": locator}), e.exit_code(), pretty);
    }
    fail_error(e, pretty)
}

/// 只读导出确定性场景图描述 JSON；`--out` 原子写 + 读回校验；`--pretty` 仅排版 stdout。
pub fn describe_cmd(
    root: &Path,
    seed: Option<i64>,
    budget: Option<u32>,
    out: Option<&str>,
    pretty: bool,
) -> ! {
    // ② 路径守卫先于任何求值/落盘（A-84-08）
    if let Some(out_str) = out {
        if let Err(e) = frame::guard_out_path(root, Path::new(out_str)) {
            fail_error(e, pretty);
        }
    }
    // ③ 只读打开
    let c = match open(root, seed, budget) {
        Ok(c) => c,
        Err(e) => fail_error(e, pretty),
    };
    // ④ 只读投影（SceneApi 3 方法之一，现场构造 AssetStore 不缓存）
    let sg = match c.project_scene_graph() {
        Ok(sg) => sg,
        Err(e) => fail_readonly(e, root, seed, budget, pretty),
    };
    let text = match vibeloom_scene::canonical_json_line(&sg) {
        Ok(t) => t,
        Err(e) => fail_error(e, pretty),
    };
    if text.len() > MAX_SCENE_GRAPH_JSON_BYTES {
        fail_error(VlimoError::BudgetExceeded, pretty);
    }
    // ⑤ 原子写（紧凑单行 + 末尾恰一个 LF；不受 --pretty 影响）
    if let Some(out_str) = out {
        if let Err(e) = frame::write_export_file(Path::new(out_str), &text) {
            fail_error(e, pretty);
        }
    }
    // ⑥ 统一成功体（A-84-07：out 仅回显用户传入的原始路径字符串）
    let data = DescribeData {
        scene_graph_hash: sg.scene_graph_hash.clone(),
        source_hash: sg.source_hash.clone(),
        world_schema_version: sg.world_schema_version,
        scene_graph_schema_version: sg.scene_graph_schema_version,
        node_count: sg.nodes.len(),
        derived_mesh_count: sg.derived_meshes.len(),
        out: out.map(|s| s.to_string()),
        scene_graph: sg,
    };
    succeed("SCENE_OK", data, pretty);
}

/// 只读导出节点网格描述符摘要（零写盘）。
pub fn mesh_cmd(
    root: &Path,
    seed: Option<i64>,
    budget: Option<u32>,
    node: Option<&str>,
    pretty: bool,
) -> ! {
    let c = match open(root, seed, budget) {
        Ok(c) => c,
        Err(e) => fail_error(e, pretty),
    };
    let nid = node.map(NodeId::new);
    let report = match c.scene_meshes(nid.as_ref()) {
        Ok(r) => r,
        Err(e) => fail_readonly(e, root, seed, budget, pretty),
    };
    succeed("SCENE_OK", report, pretty);
}
