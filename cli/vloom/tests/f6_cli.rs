//! F6 CLI 端到端门禁（真实进程调用）：覆盖 docs/84 §7.2 TC-F6-C-01..30
//! 与 docs/81 AC-F6-01..30 的 CLI 侧断言。
#![allow(dead_code)]
use serde_json::Value;
use sha2::Digest;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_vloom");
const GH_F6_00: &str = "0x2f582faba6d6b6014526151f5f67e7abe970db055967ee9eb2f5e5a1221597ed";
const GH_F6_01: &str = "0xdc35057734396cb913ec39154d82b33686e192b91ae35f9ae721309174ce8b6c";
const GH_F6_02: &str = "0xca1cefd7b822acdd176c14f39b199341112fbea1d73f9019b93ad44f956d354b";
const GH_F6_03: &str = "0x1957eb306c68f6e1d7fa83be53b1036880f8c2dddaf8f14c7368a97ced2e5cfb";
const GH_F6_04: &str = "0x0334079b8d38d838de5861706f9ccc9c86653482615dc425cc36954ced704b4f";
const GH_F6_05: &str = "0xcf51ba5b0c5da87b183a6b0c68b51d891d35092ab9aa53465590092c284a9b96";

fn data_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent().unwrap().parent().unwrap().join("tests/data")
}

fn tmp(name: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("vloom_f6cli_{}_{}", name, std::process::id()));
    let _ = fs::remove_dir_all(&p);
    fs::create_dir_all(&p).unwrap();
    p
}

fn run_raw(world: &Path, args: &[&str]) -> (i32, String, String, Value) {
    let out = Command::new(BIN)
        .arg("--world").arg(world).args(args).arg("--json")
        .output().expect("spawn vloom");
    let exit = out.status.code().unwrap_or(-1);
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).to_string();
    let v: Value = serde_json::from_str(stdout.trim()).unwrap_or_else(|e| {
        panic!("CLI 输出非 JSON ({e}): stdout={stdout:?} stderr={stderr:?} args={args:?}")
    });
    (exit, stdout, stderr, v)
}

fn ok(world: &Path, args: &[&str], expected_code: &str) -> Value {
    let (c, _, _, v) = run_raw(world, args);
    assert_eq!(c, 0, "args={args:?} exit={c} out={v}");
    assert_eq!(v["ok"], true, "args={args:?} out={v}");
    assert_eq!(v["code"], expected_code, "args={args:?} out={v}");
    assert!(v["error"].is_null(), "args={args:?} out={v}");
    v
}

fn err(world: &Path, args: &[&str], expected_code: &str, expected_exit: i32) -> Value {
    let (c, _, stderr, v) = run_raw(world, args);
    assert_eq!(c, expected_exit, "args={args:?} exit={c} out={v}");
    assert_eq!(v["ok"], false, "args={args:?} out={v}");
    assert_eq!(v["code"], expected_code, "args={args:?} out={v}");
    assert_eq!(stderr.trim(), expected_code, "stderr 仅输出 code");
    v
}

fn data_keys(stdout: &str) -> Vec<String> {
    let start = stdout.find("\"data\":{").expect("data object") + "\"data\":{".len();
    let mut keys = Vec::new();
    let mut i = start;
    let mut depth = 0i32;
    let mut expect_key = true;
    while i < stdout.len() {
        let b = stdout.as_bytes()[i];
        if b == b'{' || b == b'[' { depth += 1; i += 1; continue; }
        if b == b'}' || b == b']' {
            if depth == 0 { break; }
            depth -= 1; i += 1; continue;
        }
        if depth == 0 && expect_key && b == b'"' {
            let j = stdout[i + 1..].find('"').unwrap() + i + 1;
            keys.push(stdout[i + 1..j].to_string());
            i = j + 1;
            expect_key = false;
            continue;
        }
        if depth == 0 && b == b',' { expect_key = true; }
        i += 1;
    }
    keys
}

fn tree(root: &Path) -> String {
    let mut out = Vec::new();
    fn walk(dir: &Path, base: &Path, out: &mut Vec<String>) {
        let mut entries: Vec<_> = fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).collect();
        entries.sort();
        for p in entries {
            let rel = p.strip_prefix(base).unwrap().to_string_lossy().to_string();
            if p.is_dir() { walk(&p, base, out); }
            else {
                let h = format!("{:x}", sha2::Sha256::digest(fs::read(&p).unwrap()));
                out.push(format!("{rel} {h}"));
            }
        }
    }
    walk(root, root, &mut out);
    out.join("\n")
}

fn baseline(world: &Path) -> Value {
    let v = ok(world, &["hash"], "HASH_OK");
    let ev = ok(world, &["events"], "QUERY_RESULT");
    let st = ok(world, &["query", "--kind", "state", "--target", "n3"], "QUERY_RESULT");
    serde_json::json!({
        "hash": v["data"]["hash"],
        "tick": v["data"]["tick"],
        "rng_pos": v["data"]["rng_pos"],
        "schema_version": v["data"]["schema_version"],
        "events": ev["data"],
        "node": st["data"],
    })
}

fn sample_world(world: &Path) {
    let d = data_dir();
    ok(world, &["init", "--schema-version", "5", "--seed", "0"], "OK");
    ok(world, &["asset", "import", "--file", d.join("f6_sample.gltf").to_str().unwrap()], "ASSET_OK");
    ok(world, &["asset", "import", "--file", d.join("f6_sample.png").to_str().unwrap()], "ASSET_OK");
    ok(world, &["node", "add", "--type", "box", "--params", "x=0", "--params", "y=0", "--params", "z=0",
        "--params", "sx=1000", "--params", "sy=1000", "--params", "sz=1000"], "QUEUED");
    ok(world, &["node", "add", "--type", "shape2d", "--params", "h=500", "--params", "kind=0",
        "--params", "w=1000", "--params", "x=0", "--params", "y=0"], "QUEUED");
    ok(world, &["node", "add", "--type", "extrude", "--params", "bevel=50", "--params", "depth=200"], "QUEUED");
    ok(world, &["node", "add", "--type", "mesh", "--params", "av=1",
        "--params", "h0=9205060773577721459", "--params", "h1=-4215767038325158175",
        "--params", "h2=-4751299288142316067", "--params", "h3=2898699797620362005",
        "--params", "kind=0", "--params", "len=396", "--params", "src=0"], "QUEUED");
    ok(world, &["node", "add", "--type", "transform", "--params", "rx=0", "--params", "ry=0", "--params", "rz=90000",
        "--params", "sx=1000", "--params", "sy=1000", "--params", "sz=1000",
        "--params", "tx=100", "--params", "ty=200", "--params", "tz=0"], "QUEUED");
    ok(world, &["node", "add", "--type", "material", "--params", "a=255", "--params", "av=1",
        "--params", "b=128", "--params", "g=0",
        "--params", "h0=6551781105158545445", "--params", "h1=-5444096020838188502",
        "--params", "h2=-6831990385758809603", "--params", "h3=5288232882814926772",
        "--params", "kind=2", "--params", "len=67", "--params", "metallic=500",
        "--params", "r=255", "--params", "roughness=750", "--params", "tex=1"], "QUEUED");
    ok(world, &["node", "add", "--type", "uv", "--params", "ot=0", "--params", "ou=0",
        "--params", "us=2000", "--params", "ut=2000"], "QUEUED");
    ok(world, &["step", "--ticks", "1"], "OK");
    ok(world, &["link", "--from", "n4", "--to", "n5", "--input", "contour"], "QUEUED");
    let h = ok(world, &["step", "--ticks", "1"], "OK");
    assert_eq!(h["data"]["final_hash"], GH_F6_01);
}

#[test]
fn t01_version_matrix_and_init_6_rejected() {
    let ver = Command::new(BIN).arg("--version").output().unwrap();
    assert!(String::from_utf8_lossy(&ver.stdout).contains("0.6.0"));
    let w = tmp("t01_default");
    let v = ok(&w, &["init", "--seed", "0"], "OK");
    assert_eq!(v["data"]["schema_version"], 5);
    assert_eq!(v["data"]["hash"], GH_F6_00);
    let _ = fs::remove_dir_all(&w);
    // v1~4 旧黄金值零漂移
    for (sv, gh) in [
        ("1", "0xefa0a4dcb4efa7160a16b95752972d41be77b0eae07deb0e8d5e7861d03393d1"),
        ("2", "0x19e525c1f2bcf1df50ab4a4af40180b0609e97465215af2a38b46bda77a3b984"),
        ("3", "0x316c5569c013dfe16bddf5ce78017ce0e305cdf2874441ab639eb803371c7274"),
        ("4", "0x84b0bc6394c6ca6669861541c8f219c4ecb831e93a2b2445230f2f3a4e04e6ad"),
    ] {
        let p = tmp(&format!("t01_sv{sv}"));
        let v = ok(&p, &["init", "--schema-version", sv, "--seed", "0"], "OK");
        assert_eq!(v["data"]["hash"], gh, "sv={sv}");
    }
    let bad = tmp("t01_bad6");
    let _ = fs::remove_dir_all(&bad);
    err(&bad, &["init", "--schema-version", "6"], "ERR_SCHEMA_INVALID", 2);
    assert!(!bad.join(".vibeloom").exists(), "init 6 不得建目录");
}

#[test]
fn t02_describe_mesh_determinism_and_zero_side_effect() {
    let w = tmp("t02");
    sample_world(&w);
    let b0 = baseline(&w);
    let t0 = tree(&w);
    let d1 = data_dir().join("f6_sample.scene_graph.json");
    // --out 写入世界目录之外，保证「场景只读、世界目录零写入」断言严格成立
    let odir = tmp("t02_out");
    let out1 = odir.join("describe1.json");
    let out2 = odir.join("describe2.json");
    let (_, stdout1, _, v1) = run_raw(&w, &["scene", "describe", "--out", out1.to_str().unwrap()]);
    assert_eq!(v1["code"], "SCENE_OK");
    assert_eq!(v1["ok"], true);
    let v2 = ok(&w, &["scene", "describe", "--out", out2.to_str().unwrap()], "SCENE_OK");
    assert_eq!(v1["data"]["scene_graph_hash"], GH_F6_02);
    assert_eq!(v1["data"]["source_hash"], GH_F6_01);
    assert_eq!(v1["data"]["node_count"], 6);
    assert_eq!(v1["data"]["derived_mesh_count"], 3);
    assert_eq!(v1["data"]["out"], out1.to_str().unwrap());
    assert_eq!(v2["data"]["scene_graph_hash"], GH_F6_02);
    // DescribeData 8 键序
    assert_eq!(
        data_keys(&stdout1),
        vec!["scene_graph_hash", "source_hash", "world_schema_version", "scene_graph_schema_version",
             "node_count", "derived_mesh_count", "out", "scene_graph"]
    );
    let bytes1 = fs::read(&out1).unwrap();
    let bytes2 = fs::read(&out2).unwrap();
    assert_eq!(bytes1, bytes2);
    assert_eq!(bytes1, fs::read(&d1).unwrap());
    assert_eq!(format!("0x{:x}", sha2::Sha256::digest(&bytes1)), GH_F6_05);
    // stdout data.scene_graph 原始字节 canonical + LF == --out 文件（花括号深度配对提取）
    let marker = "\"scene_graph\":";
    let sg_start = stdout1.find(marker).unwrap() + marker.len();
    let mut depth = 0i32;
    let mut in_str = false;
    let mut esc = false;
    let mut sg_end = sg_start;
    for (i, b) in stdout1[sg_start..].bytes().enumerate() {
        let abs = sg_start + i;
        if in_str {
            if esc { esc = false; }
            else if b == b'\\' { esc = true; }
            else if b == b'"' { in_str = false; }
            continue;
        }
        match b {
            b'"' => in_str = true,
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 { sg_end = abs + 1; break; }
            }
            _ => {}
        }
    }
    let sg_text = stdout1[sg_start..sg_end].to_string() + "\n";
    assert_eq!(sg_text.as_bytes(), bytes1.as_slice());
    // --pretty 仅改 stdout
    let vpretty = ok(&w, &["scene", "describe", "--pretty", "--out", out2.to_str().unwrap()], "SCENE_OK");
    assert_eq!(vpretty["data"]["scene_graph_hash"], GH_F6_02);
    assert_eq!(fs::read(&out2).unwrap(), bytes1);
    // mesh 报告 4 键 + 5 键摘要项
    let (_, stdout_m, _, m) = run_raw(&w, &["scene", "mesh"]);
    assert_eq!(m["code"], "SCENE_OK");
    assert_eq!(m["data"]["mesh_count"], 3);
    assert_eq!(m["data"]["meshes"][0]["derived_hash"], GH_F6_03);
    assert_eq!(m["data"]["meshes"][1]["derived_hash"], GH_F6_04);
    assert_eq!(m["data"]["scene_graph_hash"], GH_F6_02);
    assert_eq!(data_keys(&stdout_m),
        vec!["mesh_count", "meshes", "source_hash", "scene_graph_hash"]);
    let only = ok(&w, &["scene", "mesh", "--node", "n3"], "SCENE_OK");
    assert_eq!(only["data"]["mesh_count"], 1);
    assert_eq!(only["data"]["meshes"][0]["derived_hash"], GH_F6_03);
    // 7 项基线与目录树零变化
    assert_eq!(baseline(&w), b0);
    assert_eq!(tree(&w), t0);
}

#[test]
fn t03_error_code_matrix_and_path_guard() {
    let w = tmp("t03");
    sample_world(&w);
    err(&w, &["scene", "mesh", "--node", "n999"], "ERR_NODE_NOT_FOUND", 2);
    err(&w, &["scene", "mesh", "--node", "n4"], "ERR_PARAM_TYPE", 2);
    err(&w, &["scene", "describe", "--out", ""], "ERR_PARAM_TYPE", 2);
    err(&w, &["scene", "describe", "--out", w.join(".vibeloom/x.json").to_str().unwrap()], "ERR_PARAM_TYPE", 2);
    err(&w, &["scene", "describe", "--out", w.join("missing/out.json").to_str().unwrap()], "PERSIST_FAIL", 1);
    assert!(!w.join("missing").exists());
    err(&w, &["node", "add", "--type", "shape2d", "--params", "kind=4"], "ERR_PARAM_TYPE", 2);
    err(&w, &["node", "add", "--type", "shape2d", "--params", "kind=2", "--params", "n=4097"], "BUDGET_EXCEEDED", 3);
    // HASH_MISMATCH 带 data.failed（篡改 blob）
    let neg = tmp("t03_blob");
    ok(&neg, &["init", "--schema-version", "5", "--seed", "0"], "OK");
    ok(&neg, &["asset", "import", "--file", data_dir().join("f6_sample.gltf").to_str().unwrap()], "ASSET_OK");
    ok(&neg, &["step", "--ticks", "1"], "OK");
    ok(&neg, &["node", "add", "--type", "mesh", "--params", "av=1",
        "--params", "h0=9205060773577721459", "--params", "h1=-4215767038325158175",
        "--params", "h2=-4751299288142316067", "--params", "h3=2898699797620362005",
        "--params", "kind=0", "--params", "len=396", "--params", "src=0"], "QUEUED");
    ok(&neg, &["step", "--ticks", "1"], "OK");
    let blob = neg.join(".vibeloom/assets/7fbef200c8fb8673c57e9636f8d40ee1be0ffe788cb5fddd283a401ba3a88b15");
    let original = fs::read(&blob).unwrap();
    fs::write(&blob, b"tampered").unwrap();
    let v = err(&neg, &["scene", "describe"], "HASH_MISMATCH", 6);
    assert!(v["data"]["failed"].as_str().unwrap().starts_with("blob:") || v["data"]["failed"] == "derived_hash");
    fs::write(&blob, &original).unwrap();
    fs::remove_file(&blob).unwrap();
    err(&neg, &["scene", "describe"], "RESTORE_FAIL", 5);
}

#[test]
fn t04_command_counts_and_verify_f6() {
    let w = tmp("t04");
    ok(&w, &["init"], "OK");
    let top: Vec<&str> = ["init", "node", "link", "unlink", "graph", "eval", "step", "query", "hash",
        "validate", "events", "audit", "snapshot", "replay", "frame", "export", "preview", "verify",
        "asset", "bundle", "scene"].to_vec();
    let out = Command::new(BIN).arg("--help").output().unwrap();
    let help = String::from_utf8_lossy(&out.stdout);
    for name in &top {
        assert!(help.contains(name), "缺少顶层组 {name}");
    }
    let v = ok(&w, &["verify", "--scenario", "f6-scene-geometry"], "REPLAY_MATCH");
    assert_eq!(v["data"]["passed"], true);
    assert_eq!(v["data"]["gh_f6_00"], GH_F6_00);
    assert_eq!(v["data"]["gh_f6_05"], GH_F6_05);
}
