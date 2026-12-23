//! P3 只读帧命令面：`frame` / `export`（docs/51 §3.3、docs/54 §4）。
//!
//! 写盘只在 `write_export_file`；求值全程走 `FrameApi`（`&self`）→ 不写 world.bin / events.log，
//! 不耗预算、不改 `eval_mode`/`tick`/`rng`/`pending`、不追加事件（零污染）。
use crate::commands::open;
use crate::output::{fail_error, succeed};
use serde_json::{json, Value};
use std::fs::{self, File};
use std::io::Write;
use std::path::{Component, Path, PathBuf};
use vibeloom_contract::{export_json, FrameApi};
use vibeloom_world::{NodeId, VlimoError};

/// 检查次序（唯一，docs/54 §4.3）：clap → 打开契约（只读）→ `frame_at` → `FRAME_OK`。
pub fn frame_cmd(
    root: &Path,
    seed: Option<i64>,
    budget: Option<u32>,
    compositor: &str,
    at: i64,
    pretty: bool,
) -> ! {
    let r: Result<Value, VlimoError> = (|| {
        let c = open(root, seed, budget)?;
        let f = c.frame_at(&NodeId::new(compositor), at)?;
        Ok(json!({
            "compositor": f.compositor.as_str(),
            "camera": f.camera.as_str(),
            "t": f.t,
            "width": f.width,
            "height": f.height,
            "eye": f.eye,
            "target": f.target,
            "axis": f.axis,
            "visible": f.visible.iter().map(|n| n.as_str()).collect::<Vec<_>>(),
            "frame_hash": f.frame_hash.to_hex(),
            "source_hash": f.source_hash.to_hex(),
        }))
    })();
    match r {
        Ok(data) => succeed("FRAME_OK", data, pretty),
        Err(e) => fail_error(e, pretty),
    }
}

/// 检查次序（唯一，docs/54 §4.3）：clap → **`--out` 路径守卫**（先于任何求值）→ 打开契约 →
/// `export_sequence` → `export_json` → `write_export_file`（原子写 + 读回校验）→ `EXPORT_OK`。
pub fn export_cmd(
    root: &Path,
    seed: Option<i64>,
    budget: Option<u32>,
    compositor: &str,
    out: &Path,
    pretty: bool,
) -> ! {
    // ② 路径守卫不依赖世界状态，必须先于任何求值/落盘
    if let Err(e) = guard_out_path(root, out) {
        fail_error(e, pretty);
    }
    let r: Result<Value, VlimoError> = (|| {
        let c = open(root, seed, budget)?;
        let seq = c.export_sequence(&NodeId::new(compositor))?;
        let text = export_json(&seq, c.world.schema_version.value())?;
        let bytes = write_export_file(out, &text)?;
        Ok(json!({
            "out": out.display().to_string(),
            "compositor": seq.compositor.as_str(),
            "camera": seq.camera.as_str(),
            "frames": seq.frames,
            "t0": seq.t0,
            "dt": seq.dt,
            "width": seq.width,
            "height": seq.height,
            "frame_hashes": seq.frame_hashes().iter().map(|h| h.to_hex()).collect::<Vec<_>>(),
            "seq_hash": seq.seq_hash.to_hex(),
            "source_hash": seq.source_hash.to_hex(),
            "bytes": bytes,
        }))
    })();
    match r {
        Ok(data) => succeed("EXPORT_OK", data, pretty),
        Err(e) => fail_error(e, pretty),
    }
}

/// 词法归一（消除 `.` / `..`，转绝对路径；不访问文件系统）。
fn lex_normalize(p: &Path) -> PathBuf {
    let abs: PathBuf = if p.is_absolute() {
        p.to_path_buf()
    } else {
        std::env::current_dir().unwrap_or_else(|_| PathBuf::from("/")).join(p)
    };
    let mut out: Vec<Component> = Vec::new();
    for c in abs.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                // 仅在栈顶为普通分量时弹栈（根目录下 `..` 保持根）
                if matches!(out.last(), Some(Component::Normal(_))) {
                    out.pop();
                }
            }
            other => out.push(other),
        }
    }
    out.iter().collect()
}

/// `--out` 路径守卫（docs/54 §4.4）：
/// ① 空路径 → `ERR_PARAM_TYPE`；② 规范化后位于 `<world>/.vibeloom/` 之下（含 `..` 词法归一
/// 与符号链接 `canonicalize` 两种口径）→ `ERR_PARAM_TYPE`。
pub fn guard_out_path(world_root: &Path, out: &Path) -> Result<(), VlimoError> {
    if out.as_os_str().is_empty() {
        return Err(VlimoError::ParamType);
    }
    let forbidden_lex = lex_normalize(&world_root.join(".vibeloom"));
    let out_lex = lex_normalize(out);
    if out_lex.starts_with(&forbidden_lex) {
        return Err(VlimoError::ParamType);
    }
    // 符号链接口径：父目录存在时对其规范化后再比前缀；目标已存在时亦比目标自身
    if let Ok(canon_forbidden) = fs::canonicalize(world_root.join(".vibeloom")) {
        if let Some(parent) = out.parent() {
            let parent = if parent.as_os_str().is_empty() { Path::new(".") } else { parent };
            if let Ok(canon_parent) = fs::canonicalize(parent) {
                if canon_parent.starts_with(&canon_forbidden) {
                    return Err(VlimoError::ParamType);
                }
            }
        }
        if let Ok(canon_out) = fs::canonicalize(out) {
            if canon_out.starts_with(&canon_forbidden) {
                return Err(VlimoError::ParamType);
            }
        }
    }
    Ok(())
}

/// 原子导出写盘：临时文件 → fsync → 原子 rename → 读回校验。
/// 任一步失败 → `PERSIST_FAIL`，且**不留下半截产物**（临时文件清理、目标文件保持原样）。
/// 返回写入的字节数（含末尾 LF）。
pub fn write_export_file(out: &Path, expected: &str) -> Result<u64, VlimoError> {
    write_export_bytes(out, expected.as_bytes())
}

/// 原子导出写盘（二进制/文本共用）：临时文件 → fsync → 原子 rename → 读回校验。
/// 不改 `guard_out_path`；文本调用方负责追加恰一个 LF，二进制（asset export）传原始字节。
pub fn write_export_bytes(out: &Path, expected: &[u8]) -> Result<u64, VlimoError> {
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
    let bytes = expected;
    let write_step = (|| -> Result<(), VlimoError> {
        let mut f = File::create(&tmp).map_err(|_| VlimoError::PersistFail)?;
        f.write_all(bytes).map_err(|_| VlimoError::PersistFail)?;
        f.sync_all().map_err(|_| VlimoError::PersistFail)?;
        drop(f);
        fs::rename(&tmp, out).map_err(|_| VlimoError::PersistFail)?;
        if let Some(p) = parent {
            if let Ok(dir) = File::open(p) {
                let _ = dir.sync_all();
            }
        }
        Ok(())
    })();
    if write_step.is_err() {
        let _ = fs::remove_file(&tmp);
        return Err(VlimoError::PersistFail);
    }
    // 读回校验（仅校验，不解析、不入状态）
    let back = fs::read(out).map_err(|_| VlimoError::PersistFail)?;
    if back != bytes {
        let _ = fs::remove_file(out);
        return Err(VlimoError::PersistFail);
    }
    Ok(bytes.len() as u64)
}
