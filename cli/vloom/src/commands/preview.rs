//! F4 只读 `preview` 命令面（docs/62 §3.1 / docs/64 §7.2 / docs/66 §三）。
//!
//! 检查次序（唯一，防先写后错）：
//! ① clap 参数解析 → ② 双产物路径守卫（先于任何求值/落盘）→ ③ `--at`↔`--compositor` 约束组合
//! → ④ 打开 Contract（只读，不 persist）→ ⑤ `project_scene`（存在→类型→`t≥0`→绑定→姿态/溢出→护栏）
//! → ⑥ `scene_json` + `scene_svg_text` → ⑦ 双产物原子写 + 读回校验 → ⑧ `PREVIEW_OK`。
//!
//! 只读保证：全链 `&self`；零 `&mut World`；不 persist / record_event / recompute_hash /
//! budget.check；不读壁钟/随机；只看已应用节点，忽略 pending_commands；7 项基线向量不变。
use crate::commands::frame::guard_out_path;
use crate::commands::open;
use crate::output::succeed;
use serde::Serialize;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use vibeloom_contract::{scene_json, scene_svg_text, ObserveApi, SceneDescription};
use vibeloom_world::{NodeId, VlimoError};

/// `PREVIEW_OK` 成功码（非 `VlimoError` 枚举成员，与 `FRAME_OK`/`EXPORT_OK` 同款）。
pub const PREVIEW_OK: &str = "PREVIEW_OK";
/// CLI 静态回退后端标识（docs/62 §3.1）。
pub const BACKEND: &str = "static-svg-fallback";

/// 返回体 `data`（字段声明序 = docs/66 §3.3；`scene` 直接按结构体序列化以保固定键序）。
#[derive(Serialize)]
pub struct PreviewData {
    pub schema_version: u32,
    pub world_schema_version: u32,
    pub source_hash: String,
    pub scene_hash: String,
    pub scene: SceneDescription,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scene_out: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub svg_out: Option<String>,
    pub backend: &'static str,
}

pub fn preview_cmd(
    root: &Path,
    seed: Option<i64>,
    budget: Option<u32>,
    compositor: Option<&str>,
    at: Option<i64>,
    scene_out: Option<&Path>,
    svg_out: Option<&Path>,
    pretty: bool,
) -> ! {
    // ② 双产物路径守卫（先于任何求值/落盘）；同一路径重复指定视为用法错误
    for out in [scene_out, svg_out].into_iter().flatten() {
        if let Err(e) = guard_out_path(root, out) {
            crate::output::fail_error(e, pretty);
        }
    }
    if let (Some(a), Some(b)) = (scene_out, svg_out) {
        if a == b {
            crate::output::fail_error(VlimoError::ParamType, pretty);
        }
    }
    // ③ 约束组合：`--at` 必须同时给出 `--compositor`
    if at.is_some() && compositor.is_none() {
        crate::output::fail_error(VlimoError::ParamType, pretty);
    }

    let r: Result<PreviewData, VlimoError> = (|| {
        // ④ 只读打开 Contract（不 persist）
        let c = open(root, seed, budget)?;
        // ⑤ 只读投影（单一实现源）
        let scene = c.project_scene(compositor.map(NodeId::new).as_ref(), at)?;
        // ⑥ 两份同源文本（同一投影、同一 source_hash）
        let scene_text = scene_json(&scene)?;
        let svg_text = scene_svg_text(&scene)?;
        // ⑦ 双产物一次提交（先全守卫、先全临时 fsync，再统一 rename + 读回）
        write_preview_files(scene_out, &scene_text, svg_out, &svg_text)?;
        Ok(PreviewData {
            schema_version: scene.schema_version,
            world_schema_version: scene.world_schema_version,
            source_hash: scene.source_hash.clone(),
            scene_hash: scene.scene_hash.clone(),
            scene,
            scene_out: scene_out.map(|p| p.display().to_string()),
            svg_out: svg_out.map(|p| p.display().to_string()),
            backend: BACKEND,
        })
    })();
    match r {
        Ok(data) => succeed(PREVIEW_OK, data, pretty),
        Err(e) => crate::output::fail_error(e, pretty),
    }
}

struct PendingFile {
    out: PathBuf,
    tmp: PathBuf,
    expected: Vec<u8>,
    backup: Option<Vec<u8>>,
    renamed: bool,
}

/// 双产物原子写：全部临时文件写+fsync 成功后统一 rename，再逐项读回校验；
/// 任一步失败则清理临时文件并撤销本次已 rename 的产物（无半截产物、无 `.tmp` 残留）。
pub fn write_preview_files(
    scene_out: Option<&Path>,
    scene_text: &str,
    svg_out: Option<&Path>,
    svg_text: &str,
) -> Result<(), VlimoError> {
    let jobs: [(Option<&Path>, &str); 2] = [(scene_out, scene_text), (svg_out, svg_text)];
    let mut pending: Vec<PendingFile> = Vec::new();
    let result = (|| -> Result<(), VlimoError> {
        // 阶段 1：全部临时文件写 + fsync（此时不触碰任何目标文件）
        for (out_opt, text) in jobs {
            let Some(out) = out_opt else { continue };
            let file_name = out.file_name().ok_or(VlimoError::PersistFail)?;
            let parent = out.parent().filter(|p| !p.as_os_str().is_empty());
            if let Some(p) = parent {
                if !p.is_dir() {
                    return Err(VlimoError::PersistFail);
                }
            }
            if out.is_dir() {
                return Err(VlimoError::PersistFail);
            }
            let tmp_name = format!("{}.tmp-{}", file_name.to_string_lossy(), std::process::id());
            let tmp = match parent {
                Some(p) => p.join(&tmp_name),
                None => PathBuf::from(&tmp_name),
            };
            let backup = if out.exists() {
                Some(fs::read(out).map_err(|_| VlimoError::PersistFail)?)
            } else {
                None
            };
            let mut f = File::create(&tmp).map_err(|_| VlimoError::PersistFail)?;
            f.write_all(text.as_bytes()).map_err(|_| VlimoError::PersistFail)?;
            f.sync_all().map_err(|_| VlimoError::PersistFail)?;
            drop(f);
            pending.push(PendingFile {
                out: out.to_path_buf(),
                tmp,
                expected: text.as_bytes().to_vec(),
                backup,
                renamed: false,
            });
        }
        // 阶段 2：统一 rename
        for p in &mut pending {
            fs::rename(&p.tmp, &p.out).map_err(|_| VlimoError::PersistFail)?;
            p.renamed = true;
        }
        // 阶段 3：逐项读回校验
        for p in &pending {
            let back = fs::read(&p.out).map_err(|_| VlimoError::PersistFail)?;
            if back != p.expected {
                return Err(VlimoError::PersistFail);
            }
        }
        // 目录 fsync（尽力而为）
        for p in &pending {
            if let Some(parent) = p.out.parent() {
                if let Ok(dir) = File::open(parent) {
                    let _ = dir.sync_all();
                }
            }
        }
        Ok(())
    })();
    if result.is_err() {
        // 逆序回滚：撤销本次已 rename 的目标并清理临时文件
        for mut p in pending.into_iter().rev() {
            if p.renamed {
                match p.backup.take() {
                    Some(bytes) => {
                        if let Ok(mut f) = File::create(&p.out) {
                            if f.write_all(&bytes).is_ok() {
                                let _ = f.sync_all();
                            }
                        }
                    }
                    None => {
                        let _ = fs::remove_file(&p.out);
                    }
                }
            }
            let _ = fs::remove_file(&p.tmp);
        }
    }
    result
}
