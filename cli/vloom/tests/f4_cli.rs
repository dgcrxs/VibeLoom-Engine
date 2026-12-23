//! F4 CLI 端到端门禁（真实进程调用）：`preview` 契约、双产物原子写与路径守卫、
//! 只读 7 项基线零污染、确定性字节一致、异常码矩阵、GH-F4 三源一致（docs/66 §七）。
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_vloom");
const GH_F4_H1_SOURCE_HASH: &str = "0x6dd462ca0873cc625e6846ebea11579606c8d5bc8510545331b47a9b051990d2";
const GH_F4_00_SCENE_HASH: &str = "0xd8e09ca93540b3ea043e05d0a1947fad4464770df44a750767fd012180258bb3";
const GH_F4_01_FRAME_HASH: &str = "0x67df99196c1c2a70bb527e54ac5a0a3787f4df6541fa4792df523406d8bd75ae";
const GH_F4_01_SCENE_HASH: &str = "0x51212913fe80f606c8184b8b49f868cfe90c9199812cfb53e1797a6bd2f0e428";
const GH_F4_02_SVG_SHA256: &str = "0x6b7a72c8ddf324f9ddc982e16fe39b3bf9094ab63ca99ea5269fc017d7513771";

fn tmp(name: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("vloom_f4cli_{}_{}", name, std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).unwrap();
    p
}

fn run_raw(world: &Path, args: &[&str]) -> (i32, String, Value) {
    let out = Command::new(BIN)
        .arg("--world")
        .arg(world)
        .args(args)
        .arg("--json")
        .output()
        .expect("spawn vloom");
    let code = out.status.code().unwrap_or(-1);
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    let v: Value = serde_json::from_str(text.trim()).unwrap_or_else(|e| {
        panic!(
            "CLI 输出不是 JSON ({e}): stdout={text:?} stderr={:?}",
            String::from_utf8_lossy(&out.stderr)
        )
    });
    (code, text, v)
}

fn run(world: &Path, args: &[&str]) -> (i32, Value) {
    let (c, _, v) = run_raw(world, args);
    (c, v)
}

fn code_of(v: &Value) -> &str {
    v["code"].as_str().unwrap_or("")
}

/// 从 stdout 原始文本中截取 `"scene":{...}` 的对象原文（保固定键序，不经 Value 字典序重排）。
fn extract_scene_object(stdout: &str) -> String {
    let start = stdout.find("\"scene\":{").expect("stdout 缺少 data.scene 对象");
    let body = &stdout[start + "\"scene\":".len()..];
    let mut depth = 0usize;
    let mut in_str = false;
    let mut escaped = false;
    for (i, ch) in body.char_indices() {
        if in_str {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_str = false;
            }
            continue;
        }
        match ch {
            '"' => in_str = true,
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return body[..=i].to_string();
                }
            }
            _ => {}
        }
    }
    panic!("data.scene JSON 对象未闭合");
}

fn build_scene(w: &Path) {
    let (c, v) = run(w, &["init", "--schema-version", "3"]);
    assert_eq!(c, 0, "{v}");
    let adds: Vec<Vec<&str>> = vec![
        vec!["node", "add", "--type", "box", "--params", "x=0", "--params", "y=0", "--params", "z=0",
             "--params", "sx=1000", "--params", "sy=1000", "--params", "sz=200"],
        vec!["node", "add", "--type", "actor", "--params", "radius=200", "--params", "height=800",
             "--params", "x=500", "--params", "y=500", "--params", "z=200"],
        vec!["node", "add", "--type", "goal", "--params", "x=300", "--params", "y=300", "--params", "z=200",
             "--params", "sx=400", "--params", "sy=400", "--params", "sz=100", "--params", "horizon=3"],
        vec!["node", "add", "--type", "camera", "--params", "x=2000", "--params", "y=500", "--params", "z=1200",
             "--params", "tx=500", "--params", "ty=500", "--params", "tz=200",
             "--params", "far=4000", "--params", "half_span=3000"],
        vec!["node", "add", "--type", "keyframe", "--params", "t=0", "--params", "x=2000", "--params", "y=500",
             "--params", "z=1200", "--params", "tx=500", "--params", "ty=500", "--params", "tz=200"],
        vec!["node", "add", "--type", "keyframe", "--params", "t=200", "--params", "x=2000", "--params", "y=2400",
             "--params", "z=1200", "--params", "tx=500", "--params", "ty=2400", "--params", "tz=200"],
        vec!["node", "add", "--type", "compositor", "--params", "w=640", "--params", "h=360",
             "--params", "frames=3", "--params", "t0=0", "--params", "dt=100"],
    ];
    for args in adds {
        let (c, v) = run(w, &args);
        assert_eq!(c, 0, "{args:?}: {v}");
        assert_eq!(code_of(&v), "QUEUED");
    }
    let (c, v) = run(w, &["step", "--ticks", "1"]);
    assert_eq!(c, 0, "{v}");
    for to in ["n5", "n6", "n7"] {
        let (c, v) = run(w, &["link", "--from", "n4", "--to", to, "--input", "camera"]);
        assert_eq!(c, 0, "{v}");
        assert_eq!(code_of(&v), "QUEUED");
    }
    let (c, v) = run(w, &["step", "--ticks", "1"]);
    assert_eq!(c, 0, "{v}");
}

/// CLI 黑盒可观测基线（`world.bin` 字节同时覆盖 pending 与 eval_mode 两项逻辑投影字段；
/// 完整 7 项基线向量由 `verify f4-readonly-preview` 在契约层逐项硬断言）。
#[derive(Clone, Debug, PartialEq, Eq)]
struct Baseline {
    world_bin_sha: String,
    events_sha: String,
    hash: String,
    tick: String,
    rng: String,
}

fn sha_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    "0x".to_string() + &format!("{:x}", Sha256::digest(bytes))
}

fn capture(w: &Path) -> Baseline {
    let (_, hv) = run(w, &["hash"]);
    let bin = std::fs::read(w.join(".vibeloom/world.bin")).unwrap_or_default();
    let ev = std::fs::read(w.join(".vibeloom/events.log")).unwrap_or_default();
    Baseline {
        world_bin_sha: sha_hex(&bin),
        events_sha: sha_hex(&ev),
        hash: hv["data"]["hash"].as_str().unwrap_or("").to_string(),
        tick: hv["data"]["tick"].to_string(),
        rng: hv["data"]["rng_pos"].to_string(),
    }
}

#[test]
fn f4_preview_contract_and_determinism() {
    let w = tmp("contract");
    build_scene(&w);
    let b = capture(&w);
    let s_out = tmp("contract_out");
    let f1 = s_out.join("a.scene.json");
    let v1 = s_out.join("a.scene.svg");
    let f2 = s_out.join("b.scene.json");
    let v2 = s_out.join("b.scene.svg");

    let (c, stdout, r) = run_raw(&w, &[
        "preview", "--compositor", "n7", "--at", "100",
        "--scene-out", f1.to_str().unwrap(), "--svg-out", v1.to_str().unwrap(),
    ]);
    assert_eq!(c, 0, "{r}");
    assert_eq!(code_of(&r), "PREVIEW_OK");
    assert_eq!(r["data"]["backend"], "static-svg-fallback");
    assert_eq!(r["data"]["schema_version"], 1);
    assert_eq!(r["data"]["world_schema_version"], 3);
    assert_eq!(r["data"]["source_hash"], r["data"]["scene"]["source_hash"]);
    assert_eq!(r["data"]["scene_hash"], r["data"]["scene"]["scene_hash"]);
    let scene = &r["data"]["scene"];
    assert_eq!(scene["units"]["fixed_scale"], 1000);
    assert_eq!(scene["render_items"][0]["aabb"], serde_json::json!([0, 0, 0, 1000, 1000, 200]));
    assert_eq!(scene["camera"]["node_id"], "n4");
    assert_eq!(scene["keyframes"].as_array().unwrap().len(), 2);
    // CLI 分次提交的 link 派生 cmd 序号与自包含 H1 不同（docs/56 D-04），
    // 故此处与同世界 `frame --at 100` 交叉一致；绝对黄金值由 verify f4 场景断言
    let (fc, fv) = run(&w, &["frame", "--compositor", "n7", "--at", "100"]);
    assert_eq!(fc, 0, "{fv}");
    assert_eq!(scene["frame_summary"]["frame_hash"], fv["data"]["frame_hash"]);
    assert_eq!(capture(&w), b, "7 项基线向量必须逐项不变");

    // 产物内容与 data.scene 逐字节一致（紧凑单行 + 末尾恰一个 LF）
    let j1 = std::fs::read(&f1).unwrap();
    let svg1 = std::fs::read(&v1).unwrap();
    assert_eq!(j1.last(), Some(&b'\n'));
    assert_eq!(j1.iter().filter(|&&x| x == b'\n').count(), 1);
    assert!(!j1.iter().any(|&x| x == b'.'), "场景描述 JSON 禁止浮点 token");
    assert_eq!(j1, format!("{}\n", extract_scene_object(&stdout)).as_bytes());
    assert_eq!(svg1.last(), Some(&b'\n'));
    assert!(!svg1.ends_with(b"\n\n"));

    // 同参两次 preview（不同输出路径）：字节完全相同
    let (c2, r2) = run(&w, &[
        "preview", "--compositor", "n7", "--at", "100",
        "--scene-out", f2.to_str().unwrap(), "--svg-out", v2.to_str().unwrap(),
    ]);
    assert_eq!(c2, 0, "{r2}");
    assert_eq!(r["data"]["scene"], r2["data"]["scene"]);
    assert_eq!(j1, std::fs::read(&f2).unwrap());
    assert_eq!(svg1, std::fs::read(&v2).unwrap());
    assert_eq!(capture(&w), b);
}

#[test]
fn f4_preview_verify_golden_and_empty_truth() {
    let w = tmp("verify");
    build_scene(&w);
    let b = capture(&w);
    let (c, v) = run(&w, &["verify", "--scenario", "f4-readonly-preview"]);
    assert_eq!(c, 0, "{v}");
    assert_eq!(code_of(&v), "REPLAY_MATCH");
    assert_eq!(v["data"]["passed"], true);
    assert_eq!(v["data"]["expected"], GH_F4_00_SCENE_HASH);
    assert_eq!(v["data"]["actual"], GH_F4_00_SCENE_HASH);
    assert_eq!(v["data"]["source_hash"], GH_F4_H1_SOURCE_HASH);
    assert_eq!(v["data"]["scene_hash_at_100"], GH_F4_01_SCENE_HASH);
    assert_eq!(v["data"]["frame_hash_at_100"], GH_F4_01_FRAME_HASH);
    assert_eq!(v["data"]["svg_sha256"], GH_F4_02_SVG_SHA256);
    assert_eq!(capture(&w), b);
    // 旧 3 个 verify 场景回归
    for sc in ["save-step-restore", "p2-cross-domain", "p3-timeline-video"] {
        let (c, v) = run(&w, &["verify", "--scenario", sc]);
        assert_eq!(c, 0, "{sc}: {v}");
        assert_eq!(v["data"]["passed"], true, "{sc}");
    }

    // 无 compositor：frame_summary 空真，仍产出渲染项/相机/关键帧
    let (c, v) = run(&w, &["preview"]);
    assert_eq!(c, 0, "{v}");
    assert!(v["data"]["scene"]["frame_summary"].is_null());
    assert_eq!(v["data"]["scene"]["render_items"].as_array().unwrap().len(), 1);
    assert_eq!(v["data"]["scene"]["camera"]["node_id"], "n4");
    // 空场景
    let e = tmp("empty");
    let (c, v) = run(&e, &["init", "--schema-version", "1"]);
    assert_eq!(c, 0, "{v}");
    let (c, v) = run(&e, &["preview"]);
    assert_eq!(c, 0, "{v}");
    assert_eq!(code_of(&v), "PREVIEW_OK");
    assert!(v["data"]["scene"]["render_items"].as_array().unwrap().is_empty());
    assert!(v["data"]["scene"]["camera"].is_null());
    assert!(v["data"]["scene"]["frame_summary"].is_null());
}

#[test]
fn f4_preview_errors_and_path_guard() {
    let w = tmp("errors");
    build_scene(&w);
    let b = capture(&w);
    let cases: Vec<(Vec<String>, i32, &str)> = vec![
        (vec!["preview".into(), "--at".into(), "100".into()], 2, "ERR_PARAM_TYPE"),
        (vec!["preview".into(), "--compositor".into(), "n7".into(), "--at=-1".into()], 2, "ERR_PARAM_TYPE"),
        (vec!["preview".into(), "--compositor".into(), "nX".into()], 2, "ERR_NODE_NOT_FOUND"),
        (vec!["preview".into(), "--compositor".into(), "n1".into()], 2, "ERR_PARAM_TYPE"),
        (vec!["preview".into(), "--scene-out".into(), "".into()], 2, "ERR_PARAM_TYPE"),
        (vec!["preview".into(), "--scene-out".into(), w.join(".vibeloom/f.json").display().to_string()], 2, "ERR_PARAM_TYPE"),
        // `..` 绕过：词法归一后命中 .vibeloom/ 才拒（docs/66 TC-G-03 的 .vibeloom/../f.json
        // 归一后落在 <world>/f.json 属合法位置，与 TC-G-06 一致）
        (vec!["preview".into(), "--scene-out".into(), w.join("foo/../.vibeloom/f.json").display().to_string()], 2, "ERR_PARAM_TYPE"),
        (vec!["preview".into(), "--svg-out".into(), w.join(".vibeloom/f.svg").display().to_string()], 2, "ERR_PARAM_TYPE"),
        (vec!["preview".into(), "--scene-out".into(), "/no/such/dir/f.json".into()], 1, "PERSIST_FAIL"),
    ];
    for (args, ec, code) in cases {
        let refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
        let (c, v) = run(&w, &refs);
        assert_eq!(c, ec, "{args:?} => {v}");
        assert_eq!(code_of(&v), code, "{args:?} => {v}");
        assert_eq!(capture(&w), b, "失败即零副作用: {args:?}");
    }
    // 世界目录内非 .vibeloom 位置允许
    let (c, v) = run(&w, &["preview", "--scene-out", w.join("ok.json").to_str().unwrap()]);
    assert_eq!(c, 0, "{v}");
    assert_eq!(code_of(&v), "PREVIEW_OK");
    // 退出码与版本
    let out = Command::new(BIN).arg("--version").output().unwrap();
    assert!(String::from_utf8_lossy(&out.stdout).contains("0.5.0"));
}
