//! F5 CLI 端到端门禁（真实进程调用）：覆盖 docs/75 §8.2 TC-F5-C-01..33
//! 与 docs/72 AC-F5-01..27 的 CLI 侧断言。
#![allow(dead_code)]
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_vloom");
const GH_F5_00: &str = "0x84b0bc6394c6ca6669861541c8f219c4ecb831e93a2b2445230f2f3a4e04e6ad";
const GH_F5_01: &str = "0xbde8f18a0ea676cef9142b8fade5e7e4e0a1c722bc1f984aee42201c6111007a";
const GH_F5_02: &str = "0xe84e4466ad4b2f274644aac9894b3cd99d89b35884ed4191535988182b9dc4fc";
const GH_F5_03: &str = "0x524d186e5fa36469bebd1bb8e0b035c5f4b8747668cdac56146e74826046ea4e";
const GH_F5_04: &str = "0xbde8f18a0ea676cef9142b8fade5e7e4e0a1c722bc1f984aee42201c6111007a";

fn data_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("tests/data")
}

fn tmp(name: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("vloom_f5cli_{}_{}", name, std::process::id()));
    let _ = fs::remove_dir_all(&p);
    fs::create_dir_all(&p).unwrap();
    p
}

fn run_raw(world: &Path, args: &[&str]) -> (i32, String, String, Value) {
    let out = Command::new(BIN)
        .arg("--world")
        .arg(world)
        .args(args)
        .arg("--json")
        .output()
        .expect("spawn vloom");
    let exit = out.status.code().unwrap_or(-1);
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).to_string();
    let v: Value = serde_json::from_str(stdout.trim()).unwrap_or_else(|e| {
        panic!("CLI 输出非 JSON ({e}): stdout={stdout:?} stderr={stderr:?} args={args:?}")
    });
    (exit, stdout, stderr, v)
}

fn run(world: &Path, args: &[&str]) -> (i32, Value) {
    let (c, _, _, v) = run_raw(world, args);
    (c, v)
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
    if v["data"].is_null() {
        assert_eq!(v["error"], expected_code, "args={args:?} out={v}");
    }
    assert_eq!(stderr.trim(), expected_code, "stderr 通道 code 不匹配 args={args:?}");
    v
}

/// 从原始 stdout 提取指定对象的第一层键序（保序，不经 Value 字典序重排）。
fn object_keys(stdout: &str, marker: &str) -> Vec<String> {
    let start = stdout.find(marker).unwrap_or_else(|| panic!("stdout 缺少 {marker}: {stdout}"))
        + marker.len();
    let body = &stdout[start..];
    let bytes = body.as_bytes();
    let mut depth = 1usize;
    let mut in_str = false;
    let mut escaped = false;
    let mut key_start = 0usize;
    let mut keys = Vec::new();
    let mut i = 0usize;
    while i < bytes.len() {
        let ch = body[i..].chars().next().unwrap();
        let clen = ch.len_utf8();
        if in_str {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_str = false;
                if depth == 1 {
                    let mut j = i + clen;
                    while j < bytes.len() && (bytes[j] == b' ' || bytes[j] == b'\t') {
                        j += 1;
                    }
                    if j < bytes.len() && bytes[j] == b':' {
                        keys.push(body[key_start..i].to_string());
                    }
                }
            }
        } else {
            match ch {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                '"' => {
                    in_str = true;
                    key_start = i + clen;
                }
                _ => {}
            }
        }
        i += clen;
    }
    keys
}

/// 从原始 stdout 截取指定对象的原文（保键序，不经 Value 重排）。
fn object_raw(stdout: &str, marker: &str) -> String {
    let start = stdout.find(marker)
        .unwrap_or_else(|| panic!("stdout 缺少 {marker}: {stdout}")) + marker.len() - 1;
    let body = &stdout[start..];
    let mut depth = 0usize;
    let mut in_str = false;
    let mut escaped = false;
    for (i, ch) in body.char_indices() {
        if in_str {
            if escaped { escaped = false; } else if ch == '\\' { escaped = true; }
            else if ch == '"' { in_str = false; }
        } else {
            match ch {
                '{' => depth += 1,
                '}' => { depth -= 1; if depth == 0 { return body[..=i].to_string(); } }
                '"' => in_str = true,
                _ => {}
            }
        }
    }
    panic!("对象未闭合: {stdout}");
}

/// F5 黄金值测试固定 sv=4（C-9 后默认 sv=5，F5 场景需显式 4 以保持黄金值口径）。
fn init(world: &Path, sv: Option<&str>) -> Value {
    fs::create_dir_all(world).unwrap();
    match sv {
        Some(s) => ok(world, &["init", "--schema-version", s], "OK"),
        None => ok(world, &["init", "--schema-version", "4"], "OK"),
    }
}

fn import(world: &Path, file: &Path, kind: Option<&str>) -> Value {
    let f = file.to_str().unwrap();
    match kind {
        Some(k) => ok(world, &["asset", "import", "--file", f, "--kind", k], "ASSET_OK"),
        None => ok(world, &["asset", "import", "--file", f], "ASSET_OK"),
    }
}

fn write(path: &Path, bytes: &[u8]) {
    if let Some(p) = path.parent() {
        fs::create_dir_all(p).unwrap();
    }
    fs::write(path, bytes).unwrap();
}

fn tree(world: &Path) -> Vec<(String, Vec<u8>)> {
    fn walk(base: &Path, dir: &Path, out: &mut Vec<(String, Vec<u8>)>) {
        if !dir.is_dir() {
            return;
        }
        for e in fs::read_dir(dir).unwrap() {
            let e = e.unwrap();
            let p = e.path();
            let rel = p.strip_prefix(base).unwrap().to_string_lossy().to_string();
            if p.is_dir() {
                walk(base, &p, out);
            } else {
                out.push((rel, fs::read(&p).unwrap()));
            }
        }
    }
    let mut out = Vec::new();
    walk(world, world, &mut out);
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

#[cfg(unix)]
fn symlink(target: &Path, link: &Path) {
    std::os::unix::fs::symlink(target, link).unwrap();
}

/// TC-F5-C-01：init 默认 sv=5；sv=1/2/3/4/5 均成功；sv=6 拒且不建目录（C-9/C-11）
#[test]
fn tc01_init_schema_versions() {
    let base = tmp("tc01");
    for (sv, gh) in [
        ("1", "0xefa0a4dcb4efa7160a16b95752972d41be77b0eae07deb0e8d5e7861d03393d1"),
        ("2", "0x19e525c1f2bcf1df50ab4a4af40180b0609e97465215af2a38b46bda77a3b984"),
        ("3", "0x316c5569c013dfe16bddf5ce78017ce0e305cdf2874441ab639eb803371c7274"),
        ("4", GH_F5_00),
        ("5", "0x2f582faba6d6b6014526151f5f67e7abe970db055967ee9eb2f5e5a1221597ed"),
    ] {
        let w = base.join(format!("sv{sv}"));
        let v = init(&w, Some(sv));
        assert_eq!(v["data"]["schema_version"], sv.parse::<u32>().unwrap());
        assert_eq!(v["data"]["hash"], gh);
    }
    let wd = base.join("default");
    let v = ok(&wd, &["init"], "OK");
    assert_eq!(v["data"]["schema_version"], 5);
    assert_eq!(v["data"]["hash"], "0x2f582faba6d6b6014526151f5f67e7abe970db055967ee9eb2f5e5a1221597ed");
    let w6 = base.join("sv6");
    fs::create_dir_all(&w6).unwrap();
    err(&w6, &["init", "--schema-version", "6"], "ERR_SCHEMA_INVALID", 2);
    assert!(!w6.join(".vibeloom").exists(), "越界版本不得建目录");
}

/// TC-F5-C-02：三类样例导入 + data 11 键冻结序 + format_digest 计数
#[test]
fn tc02_import_three_samples() {
    let base = tmp("tc02");
    let w = base.join("w");
    init(&w, None);
    let receipts = [
        ("gltf", 396, r#"{"format":"gltf","scenes":1,"nodes":2,"meshes":1,"accessors":3,"buffers":1}"#),
        ("obj", 134, r#"{"format":"obj","v":3,"vt":2,"vn":1,"f":1}"#),
        ("png", 67, r#"{"format":"png","width":1,"height":1,"bit_depth":8,"color_type":0,"compression":0,"filter":0,"interlace":0,"chunks":3}"#),
    ];
    for (kind, len, digest) in receipts {
        let f = data_dir().join(format!("f5_sample.{kind}"));
        let (c, stdout, _, v) = run_raw(&w, &["asset", "import", "--file", f.to_str().unwrap()]);
        assert_eq!(c, 0);
        assert_eq!(v["code"], "ASSET_OK");
        let d = &v["data"];
        // 冻结键序 A-75-05（从原始 stdout 提取，Value 会字典序重排）
        let keys = object_keys(&stdout, "\"data\":{");
        assert_eq!(
            keys,
            vec![
                "asset_id", "kind", "sha256", "byte_len", "asset_schema_version",
                "format_digest", "deduped", "cmd_id", "status", "world_hash", "assets_dir",
            ],
            "kind={kind}"
        );
        assert_eq!(d["kind"], kind);
        assert_eq!(d["byte_len"], len);
        assert_eq!(d["asset_schema_version"], 1);
        assert_eq!(d["deduped"], false);
        assert_eq!(d["status"], "PENDING");
        assert!(d["cmd_id"].is_string());
        assert_eq!(d["assets_dir"], format!("{}/.vibeloom/assets", w.display()));
        assert_eq!(object_raw(&stdout, "\"format_digest\":{"), digest, "kind={kind}");
    }
}

/// TC-F5-C-03：去重命中（deduped=true / APPLIED / 无 cmd_id / hash 不变 / 零写）
#[test]
fn tc03_dedup() {
    let base = tmp("tc03");
    let w = base.join("w");
    init(&w, None);
    let f = data_dir().join("f5_sample.gltf");
    let r1 = import(&w, &f, None);
    let id1 = r1["data"]["asset_id"].as_str().unwrap().to_string();
    ok(&w, &["step", "--ticks", "1"], "OK");
    let h1 = ok(&w, &["hash"], "HASH_OK")["data"]["hash"].as_str().unwrap().to_string();
    let before = tree(&w);
    let r2 = import(&w, &f, None);
    let d = &r2["data"];
    assert_eq!(d["deduped"], true);
    assert_eq!(d["status"], "APPLIED");
    assert_eq!(d["asset_id"], id1);
    assert_eq!(d["world_hash"], h1);
    assert!(d.get("cmd_id").is_none(), "去重命中必须省略 cmd_id");
    assert_eq!(tree(&w), before, "去重命中零写");
}

/// TC-F5-C-04..08：格式/结构/参数负例与零副作用
#[test]
fn tc04_08_import_invalid() {
    let base = tmp("tc04");
    let w = base.join("w");
    init(&w, None);
    let h0 = ok(&w, &["hash"], "HASH_OK")["data"]["hash"].as_str().unwrap().to_string();
    let assets = w.join(".vibeloom/assets");
    let before_assets = if assets.exists() { tree(&assets) } else { vec![] };
    let before_tree = tree(&w);

    let gltf = fs::read(data_dir().join("f5_sample.gltf")).unwrap();
    let gltf_ext = String::from_utf8(gltf.clone()).unwrap()
        .replace("data:application/octet-stream;base64,AAAAAAAAAAAAAAAA", "external.bin");
    let gltf_v1 = String::from_utf8(gltf.clone()).unwrap().replace("\"2.0\"", "\"1.0\"");
    let obj = fs::read(data_dir().join("f5_sample.obj")).unwrap();
    let mut obj_nonascii = obj.clone();
    obj_nonascii.extend_from_slice("o 你好\n".as_bytes());
    let png = fs::read(data_dir().join("f5_sample.png")).unwrap();
    let mut png_crc = png.clone();
    png_crc[35] ^= 0x01;
    let mut png_tail = png.clone();
    png_tail.push(0x00);
    let png_trunc = png[..png.len() - 1].to_vec();

    let cases: Vec<(&str, Vec<u8>, Option<&str>, &str)> = vec![
        ("ext.gltf", gltf_ext.into_bytes(), None, "ERR_SCHEMA_INVALID"),
        ("v1.gltf", gltf_v1.into_bytes(), None, "ERR_SCHEMA_INVALID"),
        ("nonascii.obj", obj_nonascii, None, "ERR_SCHEMA_INVALID"),
        ("crc.png", png_crc, None, "ERR_SCHEMA_INVALID"),
        ("tail.png", png_tail, None, "ERR_SCHEMA_INVALID"),
        ("trunc.png", png_trunc, None, "ERR_SCHEMA_INVALID"),
        ("zero.obj", vec![], None, "ERR_SCHEMA_INVALID"),
        ("no_ext", gltf.clone(), None, "ERR_SCHEMA_INVALID"),
        ("model.glb", gltf.clone(), None, "ERR_SCHEMA_INVALID"),
        ("conflict.obj", gltf.clone(), Some("gltf"), "ERR_SCHEMA_INVALID"),
        ("upper.gltf", gltf.clone(), Some("GLTF"), "ERR_PARAM_TYPE"),
        ("unknown.dae", gltf.clone(), Some("dae"), "ERR_PARAM_TYPE"),
        ("emptykind.gltf", gltf.clone(), Some(""), "ERR_PARAM_TYPE"),
    ];
    for (name, bytes, kind, expected) in cases {
        let p = base.join(name);
        write(&p, &bytes);
        let f = p.to_str().unwrap();
        let args: Vec<&str> = match kind {
            Some(k) => vec!["asset", "import", "--file", f, "--kind", k],
            None => vec!["asset", "import", "--file", f],
        };
        err(&w, &args, expected, 2);
    }
    // 空 --file 走 clap 默认解析错误（stderr、exit 2、非 JSON 包装，docs/75 §5.1）
    let clap_out = Command::new(BIN)
        .arg("--world").arg(&w)
        .args(["asset", "import", "--file", ""]).arg("--json")
        .output().unwrap();
    assert_eq!(clap_out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&clap_out.stderr).contains("--file"));
    err(&w, &["asset", "import", "--file", base.to_str().unwrap()], "ERR_PARAM_TYPE", 2);
    err(&w, &["asset", "import", "--file", base.join("missing.gltf").to_str().unwrap()],
        "ERR_PARAM_TYPE", 2);

    let after_assets = if assets.exists() { tree(&assets) } else { vec![] };
    assert_eq!(before_assets, after_assets, "负例不得新增 blob");
    assert_eq!(tree(&w), before_tree, "负例零副作用");
    assert_eq!(ok(&w, &["hash"], "HASH_OK")["data"]["hash"], h0);
}

/// TC-F5-C-09 / C-32：v3 世界提交 Asset 被拒；旧 `node add --type asset` 在 v4/v3 的准入
#[test]
fn tc09_32_schema_gate() {
    let base = tmp("tc09");
    let w3 = base.join("v3");
    init(&w3, Some("3"));
    let f = data_dir().join("f5_sample.gltf");
    let before = tree(&w3);
    err(&w3, &["asset", "import", "--file", f.to_str().unwrap()],
        "ERR_SCHEMA_VERSION_UNSUPPORTED", 2);
    let charged = ["--params", "av=1", "--params", "h0=0", "--params", "h1=0",
        "--params", "h2=0", "--params", "h3=0", "--params", "kind=0", "--params", "len=1"];
    let mut args3 = vec!["node", "add", "--type", "asset"];
    args3.extend_from_slice(&charged);
    err(&w3, &args3, "ERR_SCHEMA_VERSION_UNSUPPORTED", 2);
    assert_eq!(tree(&w3), before, "v3 拒绝零副作用");

    let w4 = base.join("v4");
    init(&w4, None);
    let mut args4 = vec!["node", "add", "--type", "asset"];
    args4.extend_from_slice(&charged);
    let v = ok(&w4, &args4, "QUEUED");
    assert_eq!(v["data"]["status"], "PENDING");
}

/// TC-F5-C-10：8 MiB+1 与 PNG chunks 4097 超限 → BUDGET_EXCEEDED
#[test]
fn tc10_budget() {
    let base = tmp("tc10");
    let w = base.join("w");
    init(&w, None);
    let big = base.join("big.gltf");
    write(&big, &vec![b' '; 8_388_609]);
    err(&w, &["asset", "import", "--file", big.to_str().unwrap()], "BUDGET_EXCEEDED", 3);

    // PNG：IEND 之前放 4097 个私有 ancillary chunk（每 chunk 12B），保证 chunks>4096
    let mut png = Vec::new();
    png.extend_from_slice(&[137, 80, 78, 71, 13, 10, 26, 10]);
    let ihdr = b"IHDR";
    let mut ihdr_data = Vec::new();
    ihdr_data.extend_from_slice(&1u32.to_be_bytes());
    ihdr_data.extend_from_slice(&1u32.to_be_bytes());
    ihdr_data.extend_from_slice(&[8, 6, 0, 0, 0]);
    png.extend_from_slice(&(ihdr_data.len() as u32).to_be_bytes());
    png.extend_from_slice(ihdr);
    png.extend_from_slice(&ihdr_data);
    png.extend_from_slice(&crc32(&[ihdr.as_slice(), ihdr_data.as_slice()].concat()).to_be_bytes());
    let idat = b"IDAT";
    png.extend_from_slice(&0u32.to_be_bytes());
    png.extend_from_slice(idat);
    png.extend_from_slice(&crc32(idat).to_be_bytes());
    for _ in 0..4094 {
        let tag = b"tEXt";
        let body = b"a\0";
        png.extend_from_slice(&(body.len() as u32).to_be_bytes());
        png.extend_from_slice(tag);
        png.extend_from_slice(body);
        png.extend_from_slice(&crc32(&[tag.as_slice(), body.as_slice()].concat()).to_be_bytes());
    }
    let iend = b"IEND";
    png.extend_from_slice(&0u32.to_be_bytes());
    png.extend_from_slice(iend);
    png.extend_from_slice(&crc32(iend).to_be_bytes());
    let p = base.join("chunks.png");
    write(&p, &png);
    err(&w, &["asset", "import", "--file", p.to_str().unwrap()], "BUDGET_EXCEEDED", 3);
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &b in bytes {
        crc ^= b as u32;
        for _ in 0..8 {
            if crc & 1 != 0 { crc = (crc >> 1) ^ 0xEDB8_8320; } else { crc >>= 1; }
        }
    }
    !crc
}

/// TC-F5-C-11 / C-16：asset list 排序与 pending 忽略；manifest 字节精确与确定性
#[test]
fn tc11_16_ledger_manifest() {
    let base = tmp("tc11");
    let w = base.join("w");
    let empty = base.join("empty");
    fs::create_dir_all(&empty).unwrap();
    let v = ok(&empty, &["asset", "list"], "ASSET_OK");
    assert_eq!(v["data"]["asset_count"], 0);
    assert_eq!(v["data"]["assets"], serde_json::json!([]));
    assert!(!empty.join(".vibeloom").exists(), "空账本 list 不得建目录");

    init(&w, None);
    for kind in ["gltf", "obj", "png"] {
        import(&w, &data_dir().join(format!("f5_sample.{kind}")), None);
    }
    ok(&w, &["step", "--ticks", "1"], "OK");
    let (_, stdout, _, v) = run_raw(&w, &["asset", "list"]);
    assert_eq!(v["code"], "ASSET_OK");
    assert_eq!(v["data"]["asset_count"], 3);
    let arr = v["data"]["assets"].as_array().unwrap();
    assert_eq!(arr.len(), 3);
    assert_eq!(
        object_keys(&stdout, "\"assets\":[{"),
        ["node_id", "kind", "sha256", "byte_len", "asset_schema_version", "blob_present"]
    );
    let mut prev = "".to_string();
    for a in arr {
        assert_eq!(a["blob_present"], true);
        let sha = a["sha256"].as_str().unwrap().to_string();
        assert!(sha > prev, "asset list 须按 sha256 升序");
        prev = sha;
    }
    let m1 = base.join("m1.json");
    let m2 = base.join("m2.json");
    let r1 = ok(&w, &["asset", "manifest", "--out", m1.to_str().unwrap()], "ASSET_OK");
    let r2 = ok(&w, &["asset", "manifest", "--out", m2.to_str().unwrap()], "ASSET_OK");
    assert_eq!(r1["data"]["manifest_hash"], GH_F5_02);
    assert_eq!(r2["data"]["manifest_hash"], GH_F5_02);
    let b1 = fs::read(&m1).unwrap();
    let b2 = fs::read(&m2).unwrap();
    assert_eq!(b1, b2);
    assert_eq!(b1.len(), 1242);
    assert!(b1.ends_with(b"\n") && !b1.ends_with(b"\n\n"));
    let (_, mout, _, _) = run_raw(&w, &["asset", "manifest", "--out", m1.to_str().unwrap()]);
    let canonical = format!("{}\n", object_raw(&mout, "\"manifest\":{"));
    assert_eq!(String::from_utf8(b1.clone()).unwrap(), canonical, "A-75-13 字节恒等式");
    let text = String::from_utf8(b1).unwrap();
    for forbidden in ["timestamp", "created_at", "host", "/tmp", "render_settings", "absolute"] {
        assert!(!text.contains(forbidden), "manifest 不得含 {forbidden}");
    }
    // 1 条 pending node add --type asset：账本忽略 pending
    ok(&w, &["node", "add", "--type", "asset",
        "--params", "av=1", "--params", "h0=0", "--params", "h1=0", "--params", "h2=0", "--params", "h3=0", "--params", "kind=0", "--params", "len=1"], "QUEUED");
    let v = ok(&w, &["asset", "list"], "ASSET_OK");
    assert_eq!(v["data"]["asset_count"], 3);
}

/// TC-F5-C-12 / C-13：asset export 原字节、错误矩阵与 HASH_MISMATCH 定位
#[test]
fn tc12_13_asset_export() {
    let base = tmp("tc12");
    let w = base.join("w");
    init(&w, None);
    let src = data_dir().join("f5_sample.gltf");
    let r = import(&w, &src, None);
    ok(&w, &["step", "--ticks", "1"], "OK");
    let id = r["data"]["asset_id"].as_str().unwrap().to_string();
    let out = base.join("out.gltf");
    let v = ok(&w, &["asset", "export", "--id", &id, "--out", out.to_str().unwrap()], "ASSET_OK");
    assert_eq!(v["data"]["verified"], true);
    assert_eq!(v["data"]["sha256"], r["data"]["sha256"]);
    assert_eq!(fs::read(&out).unwrap(), fs::read(&src).unwrap(), "原字节、不加 LF");

    err(&w, &["asset", "export", "--id", "n99", "--out", out.to_str().unwrap()],
        "ERR_NODE_NOT_FOUND", 2);
    let boxv = ok(&w, &["node", "add", "--type", "box",
        "--params", "x=0", "--params", "y=0", "--params", "z=0", "--params", "sx=1", "--params", "sy=1", "--params", "sz=1"], "QUEUED");
    let box_id = boxv["data"]["node_id"].as_str().unwrap().to_string();
    ok(&w, &["step", "--ticks", "1"], "OK");
    err(&w, &["asset", "export", "--id", &box_id, "--out", out.to_str().unwrap()],
        "ERR_PARAM_TYPE", 2);

    let blob = w.join(".vibeloom/assets").join(r["data"]["sha256"].as_str().unwrap().trim_start_matches("0x"));
    let blob_bytes = fs::read(&blob).unwrap();
    fs::remove_file(&blob).unwrap();
    err(&w, &["asset", "export", "--id", &id, "--out", out.to_str().unwrap()], "RESTORE_FAIL", 5);
    let mut tampered = blob_bytes.clone();
    tampered[0] ^= 0x01;
    write(&blob, &tampered);
    let e = err(&w, &["asset", "export", "--id", &id, "--out", out.to_str().unwrap()], "HASH_MISMATCH", 6);
    assert_eq!(e["data"]["failed"], format!("blob:{}", r["data"]["sha256"].as_str().unwrap()));
    assert_eq!(fs::read(&blob).unwrap(), tampered, "不修复、不覆盖 blob");
}

/// TC-F5-C-14 / C-15：三处 --out 路径守卫与写失败
#[test]
fn tc14_15_out_guard() {
    let base = tmp("tc14");
    let w = base.join("w");
    init(&w, None);
    let src = data_dir().join("f5_sample.gltf");
    let r = import(&w, &src, None);
    ok(&w, &["step", "--ticks", "1"], "OK");
    let id = r["data"]["asset_id"].as_str().unwrap();
    let inner = w.join(".vibeloom/evil.json");
    let nested = w.join(".vibeloom/../.vibeloom/evil.json");
    let too_dir = w.join(".vibeloom");
    #[cfg(unix)]
    let link_dir = {
        let l = base.join("link_to_vibeloom");
        symlink(&w.join(".vibeloom"), &l);
        l.join("evil.json")
    };
    let mut outs: Vec<String> = vec![
        inner.display().to_string(),
        nested.display().to_string(),
        too_dir.display().to_string(),
    ];
    #[cfg(unix)]
    outs.push(link_dir.display().to_string());
    for o in &outs {
        let before = tree(&w);
        err(&w, &["asset", "export", "--id", id, "--out", o], "ERR_PARAM_TYPE", 2);
        err(&w, &["asset", "manifest", "--out", o], "ERR_PARAM_TYPE", 2);
        err(&w, &["bundle", "export", "--out", o], "ERR_PARAM_TYPE", 2);
        assert_eq!(tree(&w), before, "越界 --out 零写 o={o}");
    }
    // 写盘失败：目标为目录 / 父目录不存在
    let existing_dir = base.join("dir");
    fs::create_dir_all(&existing_dir).unwrap();
    for cmd in [
        vec!["asset", "export", "--id", id, "--out", existing_dir.to_str().unwrap()],
        vec!["asset", "manifest", "--out", existing_dir.to_str().unwrap()],
        vec!["bundle", "export", "--out", existing_dir.to_str().unwrap()],
        vec!["asset", "manifest", "--out", base.join("nope/x.json").to_str().unwrap()],
    ] {
        err(&w, &cmd, "PERSIST_FAIL", 1);
    }
    assert!(tree(&base).iter().all(|(p, _)| !p.ends_with(".tmp") && !p.contains(".tmp-")));
}

/// TC-F5-C-17..27：bundle export / verify / replay 主路径与失败定位
#[test]
fn tc17_27_bundle() {
    let base = tmp("tc17");
    let w = base.join("w");
    init(&w, None);
    for kind in ["gltf", "obj", "png"] {
        import(&w, &data_dir().join(format!("f5_sample.{kind}")), None);
    }
    ok(&w, &["step", "--ticks", "1"], "OK");
    assert_eq!(ok(&w, &["hash"], "HASH_OK")["data"]["hash"], GH_F5_01);

    let b1 = base.join("b1.json");
    let b2 = base.join("b2.json");
    let r = ok(&w, &["bundle", "export", "--out", b1.to_str().unwrap()], "BUNDLE_OK");
    assert_eq!(r["data"]["bundle_hash"], GH_F5_03);
    assert_eq!(r["data"]["manifest_hash"], GH_F5_02);
    assert_eq!(r["data"]["asset_count"], 3);
    assert_eq!(r["data"]["event_count"], 2);
    assert_eq!(r["data"]["bundle_bytes"], fs::metadata(&b1).unwrap().len());
    ok(&w, &["bundle", "export", "--out", b2.to_str().unwrap()], "BUNDLE_OK");
    assert_eq!(fs::read(&b1).unwrap(), fs::read(&b2).unwrap());
    assert_eq!(fs::read(&b1).unwrap(), fs::read(data_dir().join("f5_sample.bundle.json")).unwrap());
    let bytes = fs::read(&b1).unwrap();
    assert!(bytes.ends_with(b"\n") && !bytes.ends_with(b"\n\n"));

    // G3: pending → VALIDATE_FAIL / exit 4 / data null
    ok(&w, &["node", "add", "--type", "box", "--params", "x=0", "--params", "y=0", "--params", "z=0", "--params", "sx=1", "--params", "sy=1", "--params", "sz=1"], "QUEUED");
    let e = err(&w, &["bundle", "export", "--out", base.join("nope.json").to_str().unwrap()],
        "VALIDATE_FAIL", 4);
    assert!(e["data"].is_null(), "EX-F5-09 不带 failed");
    assert!(!base.join("nope.json").exists());
    ok(&w, &["step", "--ticks", "1"], "OK");
    let b1 = base.join("b1.json"); // 重新导出（含新事件）

    // verify 成功：checks 6 键冻结序
    let (_, stdout, _, v) = run_raw(&w, &["bundle", "verify", "--bundle", b1.to_str().unwrap()]);
    assert_eq!(v["code"], "BUNDLE_OK");
    assert_eq!(v["data"]["verified"], true);
    let checks = object_keys(&stdout, "\"checks\":{");
    assert_eq!(checks, ["bundle_hash", "manifest_hash", "event_chain", "blobs", "asset_refs", "snapshot_hash"]);
    assert!(v["data"]["checks"].as_object().unwrap().values().all(|x| x == true));

    let raw = String::from_utf8(fs::read(&b1).unwrap()).unwrap();
    let obj: Value = serde_json::from_slice(raw.as_bytes()).unwrap();
    let actual_bundle_hash = obj["bundle_hash"].as_str().unwrap().to_string();

    // TC-F5-C-22：去 render_settings 仍合法
    let rs_raw = object_raw(&raw, "\"render_settings\":{");
    let no_rs = raw.replacen(&format!(",\"render_settings\":{}", rs_raw), "", 1);
    assert_ne!(no_rs, raw, "应移除 render_settings 片段");
    let p = base.join("no_rs.json");
    write(&p, no_rs.as_bytes());
    ok(&w, &["bundle", "verify", "--bundle", p.to_str().unwrap()], "BUNDLE_OK");

    // TC-F5-C-23：规范化失败（缩进 / CRLF / 少 LF / 多 LF / 大写 hex / 重复键 / 多键）
    let bad_cases = [
        ("pretty.json", serde_json::to_string_pretty(&obj).unwrap() + "\n"),
        ("crlf.json", raw.replace('\n', "\r\n")),
        ("nolf.json", raw.trim_end_matches('\n').to_string()),
        ("twolf.json", raw.clone() + "\n"),
        ("upper.json", raw.replace(&actual_bundle_hash[2..], &actual_bundle_hash[2..].to_uppercase())),
        ("dup.json", raw.replacen("\"bundle_hash\":", "\"bundle_hash\":\"0x00\",\"bundle_hash\":", 1)),
        ("extra.json", raw.trim_end_matches('\n').replace('}', ",\"extra\":1}") + "\n"),
    ];
    for (name, content) in bad_cases {
        let p = base.join(name);
        write(&p, content.as_bytes());
        err(&w, &["bundle", "verify", "--bundle", p.to_str().unwrap()], "ERR_SCHEMA_INVALID", 2);
    }

    // TC-F5-C-24：文件层
    err(&w, &["bundle", "verify", "--bundle", base.join("missing.json").to_str().unwrap()], "RESTORE_FAIL", 5);
    err(&w, &["bundle", "verify", "--bundle", base.to_str().unwrap()], "RESTORE_FAIL", 5);
    let z = base.join("zero.json"); write(&z, b"");
    err(&w, &["bundle", "verify", "--bundle", z.to_str().unwrap()], "ERR_SCHEMA_INVALID", 2);
    let big = base.join("big.json"); write(&big, &vec![b' '; 33_554_433]);
    err(&w, &["bundle", "verify", "--bundle", big.to_str().unwrap()], "BUDGET_EXCEEDED", 3);

    // TC-F5-C-25 / C-26 / C-27 / C-28：未 init 目录 verify/replay + expect
    let uninit = base.join("never_init");
    fs::create_dir_all(&uninit).unwrap();
    let nw = base.join("no_such_world");
    ok(&nw, &["bundle", "verify", "--bundle", b1.to_str().unwrap()], "BUNDLE_OK");
    let rep = ok(&nw, &["bundle", "replay", "--bundle", b1.to_str().unwrap()], "BUNDLE_OK");
    assert_eq!(rep["data"]["matched"], true);
    assert_eq!(rep["data"]["isolated"], true);
    assert!(rep["data"].get("expected").is_none());
    assert_eq!(tree(&uninit), vec![]);
    assert!(!nw.exists(), "bundle verify/replay 不得创建 --world");
    let rebuilt = rep["data"]["rebuilt_hash"].as_str().unwrap().to_string();
    let good = ok(&nw, &["bundle", "replay", "--bundle", b1.to_str().unwrap(),
        "--expect", &rebuilt], "BUNDLE_OK");
    assert_eq!(good["data"]["expected"], rebuilt);
    let bad_hash = format!("0x{}", "1".repeat(64));
    let e = err(&nw, &["bundle", "replay", "--bundle", b1.to_str().unwrap(),
        "--expect", &bad_hash], "HASH_MISMATCH", 6);
    assert_eq!(e["data"]["rebuilt_hash"], rebuilt);
    assert_eq!(e["data"]["expected"], bad_hash);
    for bad_expect in [&rebuilt[2..].to_uppercase(), rebuilt.trim_start_matches("0x"),
        &format!("0x{}", "a".repeat(63)), &format!("0X{}", "a".repeat(64))] {
        err(&nw, &["bundle", "replay", "--bundle", b1.to_str().unwrap(),
            "--expect", bad_expect], "ERR_PARAM_TYPE", 2);
    }

    // TC-F5-C-21：篡改定位优先序（blob / manifest_hash / event_chain / bundle_hash）
    // 通过重编码 snapshot.data 内 blob 制造 blob 级失败较复杂；用 verify.rs 的负例矩阵覆盖，
    // 这里覆盖 event_chain 与 bundle_hash 声明值篡改。
    let mut chain_bad = raw.clone();
    let head = obj["event_chain_head"].as_str().unwrap();
    let bad_head = format!("0x{}", "f".repeat(64));
    chain_bad = chain_bad.replacen(head, &bad_head, 1);
    let p = base.join("chain_bad.json");
    write(&p, chain_bad.as_bytes());
    let e = err(&nw, &["bundle", "verify", "--bundle", p.to_str().unwrap()], "HASH_MISMATCH", 6);
    assert_eq!(e["data"]["verified"], false);
    assert_eq!(e["data"]["failed"], "event_chain");
    let e = err(&nw, &["bundle", "replay", "--bundle", p.to_str().unwrap()], "HASH_MISMATCH", 6);
    assert_eq!(e["data"]["failed"], "event_chain");
    let bh_bad = raw.replace(&actual_bundle_hash, &format!("0x{}", "1".repeat(64)));
    let p = base.join("bh_bad.json");
    write(&p, bh_bad.as_bytes());
    let e = err(&nw, &["bundle", "verify", "--bundle", p.to_str().unwrap()], "HASH_MISMATCH", 6);
    assert_eq!(e["data"]["failed"], "bundle_hash");
}

/// TC-F5-C-29 / C-30：5 条只读命令零副作用 + --pretty 不改变写盘字节
#[test]
fn tc29_30_readonly_pretty() {
    let base = tmp("tc29");
    let w = base.join("w");
    init(&w, None);
    for kind in ["gltf", "obj", "png"] {
        import(&w, &data_dir().join(format!("f5_sample.{kind}")), None);
    }
    ok(&w, &["step", "--ticks", "1"], "OK");
    let b = base.join("b.json");
    ok(&w, &["bundle", "export", "--out", b.to_str().unwrap()], "BUNDLE_OK");
    let a = base.join("a.gltf");
    let id = ok(&w, &["asset", "list"], "ASSET_OK")["data"]["assets"][0]["node_id"].as_str().unwrap().to_string();
    let before = tree(&w);
    let before_bundle = fs::read(&b).unwrap();
    ok(&w, &["asset", "list"], "ASSET_OK");
    ok(&w, &["asset", "export", "--id", &id, "--out", a.to_str().unwrap()], "ASSET_OK");
    ok(&w, &["asset", "manifest", "--out", base.join("m.json").to_str().unwrap()], "ASSET_OK");
    ok(&w, &["bundle", "verify", "--bundle", b.to_str().unwrap()], "BUNDLE_OK");
    ok(&w, &["bundle", "replay", "--bundle", b.to_str().unwrap(), "--expect", GH_F5_01], "BUNDLE_OK");
    assert_eq!(tree(&w), before, "5 条只读命令前后 world 目录逐字节不变");
    assert_eq!(fs::read(&b).unwrap(), before_bundle, "bundle 文件字节不变");

    let mp = base.join("m_pretty.json");
    let bp = base.join("b_pretty.json");
    ok(&w, &["--pretty", "asset", "manifest", "--out", mp.to_str().unwrap()], "ASSET_OK");
    ok(&w, &["--pretty", "bundle", "export", "--out", bp.to_str().unwrap()], "BUNDLE_OK");
    assert_eq!(fs::read(&mp).unwrap(), fs::read(base.join("m.json")).unwrap());
    assert_eq!(fs::read(&bp).unwrap(), before_bundle);
}

/// TC-F5-C-31 / C-33：verify 五场景 + CLI 叶命令 30 / 顶层组 20
#[test]
fn tc31_33_verify_and_counts() {
    let base = tmp("tc31");
    let w = base.join("w");
    init(&w, None);
    for sc in ["save-step-restore", "p2-cross-domain", "p3-timeline-video",
        "f4-readonly-preview", "f5-asset-bundle", "f6-scene-geometry"] {
        let v = ok(&w, &["verify", "--scenario", sc], "REPLAY_MATCH");
        assert_eq!(v["data"]["passed"], true, "scenario={sc}");
    }
    let top = help_subcommands(&[]);
    assert_eq!(top.len(), 21, "顶层命令组应为 21（18 旧 + asset + bundle + scene）: {top:?}");
    let mut leaves = 0usize;
    for name in &top {
        let sub = help_subcommands(&[name]);
        if sub.is_empty() {
            leaves += 1;
        } else {
            leaves += sub.len();
        }
    }
    assert_eq!(leaves, 32, "叶命令应为 32（23 旧 + asset 4 + bundle 3 + scene 2）");
}

fn help_subcommands(args: &[&str]) -> Vec<String> {
    let out = Command::new(BIN).args(args).arg("--help").output().unwrap();
    let s = String::from_utf8_lossy(&out.stdout).to_string();
    let mut names = Vec::new();
    if let Some(block) = s.split("Commands:").nth(1) {
        for line in block.lines() {
            let t = line.trim();
            if t.starts_with("Options:") { break; }
            if t.is_empty() || t.starts_with('-') { continue; }
            let name = t.split_whitespace().next().unwrap_or("").to_string();
            if name.is_empty() || name == "help" { continue; }
            names.push(name);
        }
    }
    names
}
