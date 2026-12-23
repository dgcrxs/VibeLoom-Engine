//! P3 CLI 端到端门禁（真实进程调用）：`frame` / `export` 契约、`--out` 守卫与原子写、
//! `validate` 11 条、`verify p3-timeline-video` 与既有场景回归（docs/55 T-P3-19~28）。
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_vloom");
const GH_P3_00: &str = "0x316c5569c013dfe16bddf5ce78017ce0e305cdf2874441ab639eb803371c7274";
const GH_P3_01: &str = "0xe1b31edfc6f6d83e66819a2a05a89e1ab055cb9352c54c139dde8b8bd610bf9c";
const GH_P3_02: &str = "0x67df99196c1c2a70bb527e54ac5a0a3787f4df6541fa4792df523406d8bd75ae";
const GH_P3_03: &str = "0xf56d8f5487e19270903902eb0f4c6f2a21b9dc73bf52cf3af892dfceb11f58b5";
const GH_P3_04: &str = "0xc8c6d5fc55683d954508bc08a6322b2453f98580d5024b79549470f2a04fffee";

fn tmp(name: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("vloom_p3cli_{}_{}", name, std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).unwrap();
    p
}

fn run(world: &Path, args: &[&str]) -> (i32, Value) {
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
    (code, v)
}

fn code_of(v: &Value) -> &str {
    v["code"].as_str().unwrap_or("")
}

/// 用 CLI 搭出 docs/51 §六 场景（n1..n7 + 3 边 + tick=2），返回 H1。
fn build_scene(w: &Path) -> String {
    let (c, v) = run(w, &["init", "--schema-version", "3"]);
    assert_eq!(c, 0, "{v}");
    assert_eq!(v["data"]["schema_version"], 3);
    assert_eq!(v["data"]["hash"], GH_P3_00);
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
    v["data"]["final_hash"].as_str().unwrap().to_string()
}

/// FV-P3-04/06（CLI 端）：`frame`（t=0/100/200/250/−1）姿态与可见集合与 docs/51 §六 手算表一致，
/// 且与 `export` 逐帧哈希交叉一致、重复调用稳定。
///
/// 注（docs/56 D-04）：进程间 `link` 的 `LinkId` 由**事件派生的 cmd 序号**（`bump_cmd_seq_from`）
/// 决定，`c10 < c8` 导致 CLI 分次提交的 3 条边应用序与自包含 verify 场景不同 → 边 id 与
/// `source_hash` 不同 → 绝对帧哈希只在自包含场景（`verify p3-timeline-video`）断言黄金值；
/// CLI 侧断言状态无关项（姿态/可见集合/交叉一致/零污染）。
#[test]
fn cli_frame_and_export_scene() {
    let w = tmp("scene");
    let h1 = build_scene(&w);

    let mut frame_hashes: Vec<String> = Vec::new();
    for (t, t_s, eye, target, vis) in [
        (0i64, "0", [2000, 500, 1200], [500, 500, 200], vec!["n1"]),
        (100i64, "100", [2000, 1450, 1200], [500, 1450, 200], vec!["n1"]),
        (200i64, "200", [2000, 2400, 1200], [500, 2400, 200], vec![]),
    ] {
        let (c, v) = run(&w, &["frame", "--compositor", "n7", "--at", t_s]);
        assert_eq!(c, 0, "{v}");
        assert_eq!(code_of(&v), "FRAME_OK");
        assert_eq!(v["data"]["t"], t);
        assert_eq!(v["data"]["compositor"], "n7");
        assert_eq!(v["data"]["camera"], "n4");
        assert_eq!(v["data"]["eye"], serde_json::json!(eye));
        assert_eq!(v["data"]["target"], serde_json::json!(target));
        assert_eq!(v["data"]["axis"], 0);
        assert_eq!(v["data"]["visible"], serde_json::json!(vis));
        assert_eq!(v["data"]["width"], 640);
        assert_eq!(v["data"]["height"], 360);
        assert_eq!(v["data"]["source_hash"], h1);
        // 重复采样稳定（同世界同 t → 逐字符相同）
        let (_, v2) = run(&w, &["frame", "--compositor", "n7", "--at", t_s]);
        assert_eq!(v["data"]["frame_hash"], v2["data"]["frame_hash"]);
        frame_hashes.push(v["data"]["frame_hash"].as_str().unwrap().to_string());
    }
    // t=250：右端夹取（姿态 == n6）
    let (c, v) = run(&w, &["frame", "--compositor", "n7", "--at", "250"]);
    assert_eq!(c, 0, "{v}");
    assert_eq!(code_of(&v), "FRAME_OK");
    assert_eq!(v["data"]["eye"], serde_json::json!([2000, 2400, 1200]));
    assert_eq!(v["data"]["target"], serde_json::json!([500, 2400, 200]));
    assert_eq!(v["data"]["visible"], serde_json::json!([] as [&str; 0]));
    // --at=-1 → ERR_PARAM_TYPE (exit 2)（`--at -1` 会被 clap 当未知选项，同样 exit 2）
    let (c, v) = run(&w, &["frame", "--compositor", "n7", "--at=-1"]);
    assert_eq!((c, code_of(&v)), (2, "ERR_PARAM_TYPE"));
    // 非 Compositor → ERR_PARAM_TYPE；不存在 → ERR_NODE_NOT_FOUND
    let (c, v) = run(&w, &["frame", "--compositor", "n1", "--at", "0"]);
    assert_eq!((c, code_of(&v)), (2, "ERR_PARAM_TYPE"));
    let (c, v) = run(&w, &["frame", "--compositor", "nX", "--at", "0"]);
    assert_eq!((c, code_of(&v)), (2, "ERR_NODE_NOT_FOUND"));

    // export → EXPORT_OK；两次（不同 --out）字节完全相同；frame 与 export 交叉一致
    let out1 = w.join("out1.json");
    let out2 = w.join("out2.json");
    let (c, v1) = run(&w, &["export", "--compositor", "n7", "--out", out1.to_str().unwrap()]);
    assert_eq!(c, 0, "{v1}");
    assert_eq!(code_of(&v1), "EXPORT_OK");
    assert_eq!(v1["data"]["frames"], 3);
    assert_eq!(v1["data"]["t0"], 0);
    assert_eq!(v1["data"]["dt"], 100);
    assert_eq!(v1["data"]["source_hash"], h1);
    assert_eq!(v1["data"]["frame_hashes"], serde_json::json!(frame_hashes), "FV-P3-06 交叉一致");
    assert_eq!(v1["data"]["out"], out1.to_str().unwrap());
    let (c, v2) = run(&w, &["export", "--compositor", "n7", "--out", out2.to_str().unwrap()]);
    assert_eq!(c, 0, "{v2}");
    assert_eq!(v1["data"]["bytes"], v2["data"]["bytes"], "两次导出字节数相等");
    assert_eq!(v1["data"]["seq_hash"], v2["data"]["seq_hash"]);
    let b1 = std::fs::read(&out1).unwrap();
    let b2 = std::fs::read(&out2).unwrap();
    assert_eq!(b1, b2, "两次导出文件字节完全相同");
    assert_eq!(b1.len() as u64, v1["data"]["bytes"].as_u64().unwrap());
    assert!(b1.ends_with(b"\n") && !b1.ends_with(b"\n\n"));
    assert!(String::from_utf8(b1.clone()).unwrap().starts_with(
        r#"{"format_version":1,"kind":"vloom.frame_sequence","schema_version":3,"#));
    let _ = std::fs::remove_dir_all(&w);
}

/// FV-P3-10 / T-P3-24：`--out` 落 `<world>/.vibeloom/` 内 → ERR_PARAM_TYPE(exit 2)，目录无新文件；
/// 父目录不存在 → PERSIST_FAIL(exit 1)，无残留临时文件、目标未被破坏。
#[test]
fn cli_export_out_guard_and_persist_fail() {
    let w = tmp("guard");
    build_scene(&w);
    let vibeloom_dir = w.join(".vibeloom");
    let before: Vec<_> = std::fs::read_dir(&vibeloom_dir)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();

    // ① 目录内直写
    let inside = vibeloom_dir.join("export.json");
    let (c, v) = run(&w, &["export", "--compositor", "n7", "--out", inside.to_str().unwrap()]);
    assert_eq!((c, code_of(&v)), (2, "ERR_PARAM_TYPE"), "{v}");
    // ② `..` 绕过（词法归一后仍在 .vibeloom 内）
    let sneaky = w.join("sub/../.vibeloom/export2.json");
    let (c, v) = run(&w, &["export", "--compositor", "n7", "--out", sneaky.to_str().unwrap()]);
    assert_eq!((c, code_of(&v)), (2, "ERR_PARAM_TYPE"), "{v}");
    // ③ 符号链接指向 .vibeloom
    #[cfg(unix)]
    {
        let link = w.join("linkdir");
        std::os::unix::fs::symlink(&vibeloom_dir, &link).unwrap();
        let via_link = link.join("export3.json");
        let (c, v) = run(&w, &["export", "--compositor", "n7", "--out", via_link.to_str().unwrap()]);
        assert_eq!((c, code_of(&v)), (2, "ERR_PARAM_TYPE"), "{v}");
    }
    let after: Vec<_> = std::fs::read_dir(&vibeloom_dir)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(before, after, ".vibeloom 内不得新增任何文件");

    // ④ 父目录不存在 → PERSIST_FAIL(exit 1)，无残留
    let bad = w.join("no_such_dir/out.json");
    let (c, v) = run(&w, &["export", "--compositor", "n7", "--out", bad.to_str().unwrap()]);
    assert_eq!((c, code_of(&v)), (1, "PERSIST_FAIL"), "{v}");
    assert!(!bad.exists());

    // ⑤ 写盘失败不影响世界与既有目标文件
    let existing = w.join("keep.json");
    std::fs::write(&existing, b"OLD").unwrap();
    let (c, _) = run(&w, &["export", "--compositor", "nX", "--out", existing.to_str().unwrap()]);
    assert_eq!(c, 2);
    assert_eq!(std::fs::read(&existing).unwrap(), b"OLD", "求值失败不得改动目标文件");
    // 无残留 tmp-<pid> 文件
    let leftovers: Vec<String> = std::fs::read_dir(&w)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
        .filter(|n| n.contains(".tmp-"))
        .collect();
    assert!(leftovers.is_empty(), "不得残留临时文件: {leftovers:?}");
    let _ = std::fs::remove_dir_all(&w);
}

/// 零污染（CLI 端）：`frame` / `export` 前后 `world.bin` 与 `events.log` 字节不变、hash/tick 不变。
#[test]
fn cli_frame_export_zero_pollution() {
    let w = tmp("pollution");
    let h1 = build_scene(&w);
    let bin_path = w.join(".vibeloom/world.bin");
    let events_path = w.join(".vibeloom/events.log");
    let before_bin = std::fs::read(&bin_path).unwrap();
    let before_events = std::fs::read_to_string(&events_path).unwrap_or_default();
    let (_, h) = run(&w, &["hash"]);
    assert_eq!(h["data"]["hash"], h1);

    for t in ["0", "100", "200", "250"] {
        let (c, _) = run(&w, &["frame", "--compositor", "n7", "--at", t]);
        assert_eq!(c, 0);
    }
    let out = w.join("o.json");
    let (c, _) = run(&w, &["export", "--compositor", "n7", "--out", out.to_str().unwrap()]);
    assert_eq!(c, 0);
    let _ = run(&w, &["validate"]);

    assert_eq!(std::fs::read(&bin_path).unwrap(), before_bin, "world.bin 字节不变");
    assert_eq!(std::fs::read_to_string(&events_path).unwrap_or_default(), before_events, "events.log 不追加事件");
    let (_, h) = run(&w, &["hash"]);
    assert_eq!(h["data"]["hash"], h1);
    assert_eq!(h["data"]["tick"], 2);
    let _ = std::fs::remove_dir_all(&w);
}

/// docs/54 §三：P3 世界 `validate` 恰 11 条全 PASS；负例 `set-param(n5,t=400)` → 精确 FAIL 集合。
#[test]
fn cli_validate_p3_rules() {
    let w = tmp("validate");
    build_scene(&w);
    let (c, v) = run(&w, &["validate"]);
    assert_eq!(c, 0, "{v}");
    assert_eq!(code_of(&v), "VALIDATE_OK");
    let rs = v["data"]["results"].as_array().unwrap();
    assert_eq!(rs.len(), 11, "含 P2+P3 → 11 条");
    let names: Vec<&str> = rs.iter().map(|r| r["rule"].as_str().unwrap()).collect();
    assert_eq!(
        names,
        vec![
            "acyclic", "no_dangling_port", "no_detached_state",
            "reach_goal", "actor_supported", "no_penetration", "goal_grounded",
            "camera_clear", "camera_track_clear", "keyframe_monotonic", "view_target_framed",
        ]
    );
    assert!(rs.iter().all(|r| r["result"] == "PASS"));
    assert!(rs.iter().all(|r| r.get("detail").is_none()), "PASS 省略 detail");

    // 负例：n5.t = 400（> n6.t = 200）→ keyframe_monotonic FAIL non_monotonic:n4:n6
    let (_, v) = run(&w, &["node", "set-param", "--id", "n5", "--param", "t=400"]);
    assert_eq!(code_of(&v), "QUEUED", "{v}");
    let (c, _) = run(&w, &["step", "--ticks", "1"]);
    assert_eq!(c, 0);
    let (c, v) = run(&w, &["validate"]);
    assert_eq!(c, 4, "{v}");
    assert_eq!(code_of(&v), "VALIDATE_FAIL");
    assert_eq!(v["ok"], false);
    let rs = v["data"]["results"].as_array().unwrap();
    let fails: Vec<(String, String)> = rs
        .iter()
        .filter(|r| r["result"] == "FAIL")
        .map(|r| {
            (
                r["rule"].as_str().unwrap().to_string(),
                r.get("detail").and_then(|d| d.as_str()).unwrap_or("").to_string(),
            )
        })
        .collect();
    assert_eq!(
        fails,
        vec![("keyframe_monotonic".to_string(), "non_monotonic:n4:n6".to_string())]
    );
    assert_eq!(rs.iter().filter(|r| r["result"] == "PASS").count(), 10);
    let _ = std::fs::remove_dir_all(&w);
}

/// FV-P3-02/03 + 版本准入（CLI）：P3 参数越界 → ERR_PARAM_TYPE；sv<3 加 P3 节点 → 版本码。
#[test]
fn cli_p3_params_and_version_gate() {
    let w = tmp("params");
    let (c, _) = run(&w, &["init", "--schema-version", "3"]);
    assert_eq!(c, 0);
    let before = std::fs::read(w.join(".vibeloom/world.bin")).unwrap();
    let bad: Vec<Vec<&str>> = vec![
        vec!["node", "add", "--type", "camera", "--params", "x=0", "--params", "y=0", "--params", "z=0",
             "--params", "tx=0", "--params", "ty=0", "--params", "tz=0", "--params", "far=0",
             "--params", "half_span=1"],
        vec!["node", "add", "--type", "camera", "--params", "x=0", "--params", "y=0", "--params", "z=0",
             "--params", "tx=0", "--params", "ty=0", "--params", "tz=0", "--params", "far=1"],
        vec!["node", "add", "--type", "keyframe", "--params", "t=-1", "--params", "x=0", "--params", "y=0",
             "--params", "z=0", "--params", "tx=0", "--params", "ty=0", "--params", "tz=0"],
        vec!["node", "add", "--type", "compositor", "--params", "w=0", "--params", "h=1",
             "--params", "frames=1", "--params", "t0=0", "--params", "dt=1"],
        vec!["node", "add", "--type", "compositor", "--params", "w=4097", "--params", "h=1",
             "--params", "frames=1", "--params", "t0=0", "--params", "dt=1"],
        vec!["node", "add", "--type", "compositor", "--params", "w=1", "--params", "h=1",
             "--params", "frames=121", "--params", "t0=0", "--params", "dt=1"],
        vec!["node", "add", "--type", "compositor", "--params", "w=1", "--params", "h=1",
             "--params", "frames=1", "--params", "t0=0", "--params", "dt=60001"],
        vec!["node", "add", "--type", "compositor", "--params", "w=1", "--params", "h=1",
             "--params", "frames=1", "--params", "t0=3600001", "--params", "dt=1"],
        vec!["node", "add", "--type", "compositor", "--params", "w=1", "--params", "h=1",
             "--params", "frames=1", "--params", "t0=0", "--params", "dt=1", "--params", "extra=1"],
    ];
    for args in bad {
        let (c, v) = run(&w, &args);
        assert_eq!((c, code_of(&v)), (2, "ERR_PARAM_TYPE"), "{args:?}");
    }
    assert_eq!(std::fs::read(w.join(".vibeloom/world.bin")).unwrap(), before, "拒绝后 world.bin 不变");
    // 未知类型名仍 ERR_NODE_TYPE_UNKNOWN（不缩写 camera→cam）
    let (c, v) = run(&w, &["node", "add", "--type", "cam", "--params", "x=0"]);
    assert_eq!((c, code_of(&v)), (2, "ERR_NODE_TYPE_UNKNOWN"));
    let _ = std::fs::remove_dir_all(&w);

    // sv=2 世界加 P3 节点 → ERR_SCHEMA_VERSION_UNSUPPORTED (exit 2)
    let w2 = tmp("sv2gate");
    let (c, _) = run(&w2, &["init", "--schema-version", "2"]);
    assert_eq!(c, 0);
    let (c, v) = run(&w2, &[
        "node", "add", "--type", "camera", "--params", "x=0", "--params", "y=0", "--params", "z=0",
        "--params", "tx=1", "--params", "ty=0", "--params", "tz=0", "--params", "far=10",
        "--params", "half_span=1",
    ]);
    assert_eq!((c, code_of(&v)), (2, "ERR_SCHEMA_VERSION_UNSUPPORTED"), "{v}");
    let _ = std::fs::remove_dir_all(&w2);
}

/// RF-P3-01/02：`verify` 四场景（P3 新场景 + 三个既有场景不回退）。
#[test]
fn cli_verify_all_scenarios() {
    let w = tmp("verify");
    let (c, _) = run(&w, &["init", "--schema-version", "3"]);
    assert_eq!(c, 0);

    let (c, v) = run(&w, &["verify", "--scenario", "p3-timeline-video"]);
    assert_eq!(c, 0, "{v}");
    assert_eq!(code_of(&v), "REPLAY_MATCH");
    assert_eq!(v["data"]["scenario"], "p3-timeline-video");
    assert_eq!(v["data"]["passed"], true);
    assert_eq!(v["data"]["expected"], GH_P3_04);
    assert_eq!(v["data"]["actual"], GH_P3_04);
    assert_eq!(v["data"]["rules"], 11);
    assert_eq!(
        v["data"]["frame_hashes"],
        serde_json::json!([GH_P3_01, GH_P3_02, GH_P3_03])
    );

    for scenario in ["save-step-restore", "p2-cross-domain"] {
        let (c, v) = run(&w, &["verify", "--scenario", scenario]);
        assert_eq!(c, 0, "{scenario}: {v}");
        assert_eq!(v["data"]["passed"], true, "{scenario}");
    }
    // verify 不触碰 --world（sv=3 → GH-P3-00）
    let (_, h) = run(&w, &["hash"]);
    assert_eq!(h["data"]["hash"], GH_P3_00, "verify 场景不得修改 --world");
    let _ = std::fs::remove_dir_all(&w);
}
