//! P2 CLI 集成门禁（真实进程调用）：init 版本、参数/版本错误码、validate 退出码、
//! 语义查询取值与格式校验、verify 双场景（docs/44 T-P2-14/19/20/24，docs/43 §4）。
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_vloom");
const GH_01: &str = "0xefa0a4dcb4efa7160a16b95752972d41be77b0eae07deb0e8d5e7861d03393d1";
const GH_02: &str = "0x19e525c1f2bcf1df50ab4a4af40180b0609e97465215af2a38b46bda77a3b984";
const GH_P3_00: &str = "0x316c5569c013dfe16bddf5ce78017ce0e305cdf2874441ab639eb803371c7274";
const GH_F5_00: &str = "0x84b0bc6394c6ca6669861541c8f219c4ecb831e93a2b2445230f2f3a4e04e6ad";
const GH_P2_03: &str = "0x291427c9dbcbc20b460a6418163b687c979d8f7cab55818be11407574164d15c";

fn tmp(name: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("vloom_cli_{}_{}", name, std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).unwrap();
    p
}

/// 执行 CLI，返回 (退出码, JSON body)。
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
        panic!("CLI 输出不是 JSON ({e}): stdout={text:?} stderr={:?}", String::from_utf8_lossy(&out.stderr))
    });
    (code, v)
}

fn code_of(v: &Value) -> &str {
    v["code"].as_str().unwrap_or("")
}

fn add_p2_world(w: &Path) {
    for args in [
        vec!["node", "add", "--type", "box", "--params", "x=0", "--params", "y=0", "--params", "z=0",
             "--params", "sx=1000", "--params", "sy=1000", "--params", "sz=200"],
        vec!["node", "add", "--type", "box", "--params", "x=1000", "--params", "y=0", "--params", "z=0",
             "--params", "sx=1000", "--params", "sy=1000", "--params", "sz=400"],
        vec!["node", "add", "--type", "actor", "--params", "radius=200", "--params", "height=800",
             "--params", "x=500", "--params", "y=500", "--params", "z=200"],
        vec!["node", "add", "--type", "move", "--params", "dx=500", "--params", "dy=0",
             "--params", "step_max=300", "--params", "fall_dz=100"],
        vec!["node", "add", "--type", "goal", "--params", "x=1200", "--params", "y=300", "--params", "z=400",
             "--params", "sx=600", "--params", "sy=400", "--params", "sz=100", "--params", "horizon=3"],
    ] {
        let (c, v) = run(w, &args);
        assert_eq!(c, 0, "{args:?} 应成功: {v}");
        assert_eq!(code_of(&v), "QUEUED");
    }
    let (c, v) = run(w, &["step", "--ticks", "1"]);
    assert_eq!(c, 0, "step 1: {v}");
}

/// T-P2-24 / T-P3-27（docs/52 §八 + docs/72 C-1/C-3 + docs/81 C-9/C-11）：`init` 默认 sv=5（GH-F6-00）；
/// `--schema-version 3|2|1` 复现 GH-P3-00/GH-02/GH-01；`6` → ERR_SCHEMA_INVALID(exit 2)。
#[test]
fn cli_init_schema_version() {
    let w = tmp("init_default");
    let (c, v) = run(&w, &["init"]);
    assert_eq!(c, 0);
    assert_eq!(v["data"]["schema_version"], 5);
    assert_eq!(v["data"]["hash"], "0x2f582faba6d6b6014526151f5f67e7abe970db055967ee9eb2f5e5a1221597ed");
    let _ = std::fs::remove_dir_all(&w);

    let w2 = tmp("init_sv2");
    let (c, v) = run(&w2, &["init", "--schema-version", "2"]);
    assert_eq!(c, 0);
    assert_eq!(v["data"]["schema_version"], 2);
    assert_eq!(v["data"]["hash"], GH_02);
    let _ = std::fs::remove_dir_all(&w2);

    let w1 = tmp("init_sv1");
    let (c, v) = run(&w1, &["init", "--schema-version", "1"]);
    assert_eq!(c, 0);
    assert_eq!(v["data"]["schema_version"], 1);
    assert_eq!(v["data"]["hash"], GH_01);
    let _ = std::fs::remove_dir_all(&w1);

    let w3 = tmp("init_sv6_bad");
    let (c, v) = run(&w3, &["init", "--schema-version", "6"]);
    assert_eq!(c, 2, "越界版本退出码 2: {v}");
    assert_eq!(code_of(&v), "ERR_SCHEMA_INVALID");
    assert!(!w3.join(".vibeloom").exists(), "越界版本不得创建 .vibeloom");
}

/// T-P2-03（CLI）：sv=1 世界 `node add --type box` → ERR_SCHEMA_VERSION_UNSUPPORTED（exit 2）。
#[test]
fn cli_sv1_rejects_p2_node_add() {
    let w = tmp("sv1_add");
    let (c, _) = run(&w, &["init", "--schema-version", "1"]);
    assert_eq!(c, 0);
    let (c, v) = run(&w, &[
        "node", "add", "--type", "box", "--params", "x=0", "--params", "y=0", "--params", "z=0",
        "--params", "sx=10", "--params", "sy=10", "--params", "sz=10",
    ]);
    assert_eq!(c, 2, "{v}");
    assert_eq!(code_of(&v), "ERR_SCHEMA_VERSION_UNSUPPORTED");
    // v0.1 节点仍可加
    let (c, v) = run(&w, &["node", "add", "--type", "const", "--params", "value=5"]);
    assert_eq!(c, 0);
    assert_eq!(code_of(&v), "QUEUED");
    let _ = std::fs::remove_dir_all(&w);
}

/// T-P2-02（CLI）：参数缺键/越界 → ERR_PARAM_TYPE（状态零变更）。
#[test]
fn cli_param_validation_errors() {
    let w = tmp("params");
    let (c, _) = run(&w, &["init", "--schema-version", "2"]);
    assert_eq!(c, 0);
    let before = std::fs::read(w.join(".vibeloom/world.bin")).unwrap();
    let bad: Vec<Vec<&str>> = vec![
        vec!["node", "add", "--type", "box", "--params", "x=0", "--params", "y=0", "--params", "z=0",
             "--params", "sx=10", "--params", "sy=10"], // 缺 sz
        vec!["node", "add", "--type", "box", "--params", "x=0", "--params", "y=0", "--params", "z=0",
             "--params", "sx=0", "--params", "sy=10", "--params", "sz=10"], // sx=0
        vec!["node", "add", "--type", "actor", "--params", "radius=0", "--params", "height=10",
             "--params", "x=0", "--params", "y=0", "--params", "z=0"],
        vec!["node", "add", "--type", "move", "--params", "dx=0", "--params", "dy=0",
             "--params", "step_max=-1", "--params", "fall_dz=0"],
        vec!["node", "add", "--type", "goal", "--params", "x=0", "--params", "y=0", "--params", "z=0",
             "--params", "sx=1", "--params", "sy=1", "--params", "sz=1", "--params", "horizon=0"],
        vec!["node", "add", "--type", "goal", "--params", "x=0", "--params", "y=0", "--params", "z=0",
             "--params", "sx=1", "--params", "sy=1", "--params", "sz=1", "--params", "horizon=61"],
        vec!["node", "add", "--type", "box", "--params", "x=0", "--params", "y=0", "--params", "z=0",
             "--params", "sx=10", "--params", "sy=10", "--params", "sz=10", "--params", "extra=1"],
    ];
    for args in bad {
        let (c, v) = run(&w, &args);
        assert_eq!(c, 2, "{args:?} → 应 exit 2: {v}");
        assert_eq!(code_of(&v), "ERR_PARAM_TYPE", "{args:?}");
    }
    assert_eq!(std::fs::read(w.join(".vibeloom/world.bin")).unwrap(), before, "拒绝后 world.bin 不变");
    let (_, v) = run(&w, &["hash"]);
    assert_eq!(v["data"]["hash"], GH_02, "拒绝后哈希不变（无 pending 入队）");
    let _ = std::fs::remove_dir_all(&w);
}

/// docs/43 §4.1：语义查询取值与格式校验；validate 7 条 PASS / FAIL 退出码 4。
#[test]
fn cli_semantic_queries_and_validate() {
    let w = tmp("sem");
    let (c, _) = run(&w, &["init", "--schema-version", "2"]);
    assert_eq!(c, 0);
    add_p2_world(&w);
    let (_, v) = run(&w, &["link", "--from", "n3", "--to", "n4", "--input", "actor"]);
    assert_eq!(code_of(&v), "QUEUED");
    let (c, v) = run(&w, &["step", "--ticks", "1"]);
    assert_eq!(c, 0);
    assert_eq!(v["data"]["final_hash"], "0x8b4bb1f3fbb87636b6e69e91293728242fd0daefc05806b852d942709c71ea56");

    // query actor_state
    let (c, v) = run(&w, &["query", "--kind", "actor_state", "--target", "n3"]);
    assert_eq!(c, 0);
    assert_eq!(v["data"]["x"], 1000);
    assert_eq!(v["data"]["y"], 500);
    assert_eq!(v["data"]["z"], 400);
    assert_eq!(v["data"]["radius"], 200);
    assert_eq!(v["data"]["height"], 800);
    assert_eq!(v["data"]["grounded"], true);
    assert_eq!(v["data"]["support_box"], "n2");

    // query reach
    let (c, v) = run(&w, &["query", "--kind", "reach", "--target", "n3:n5"]);
    assert_eq!(c, 0);
    assert_eq!(v["data"]["reachable"], true);
    assert_eq!(v["data"]["reached_tick"], 1);
    assert_eq!(v["data"]["horizon"], 3);
    assert_eq!(v["data"]["ticks_simulated"], 1);
    assert_eq!(v["data"]["reason"], "REACHED");

    // 格式错误 → ERR_PARAM_TYPE
    let (c, v) = run(&w, &["query", "--kind", "reach", "--target", "n3"]);
    assert_eq!((c, code_of(&v)), (2, "ERR_PARAM_TYPE"));
    let (c, v) = run(&w, &["query", "--kind", "reach", "--target", "n3:"]);
    assert_eq!((c, code_of(&v)), (2, "ERR_PARAM_TYPE"));
    let (c, v) = run(&w, &["query", "--kind", "actor_state", "--target", "n3:n5"]);
    assert_eq!((c, code_of(&v)), (2, "ERR_PARAM_TYPE"));
    // 类型不符 → ERR_PARAM_TYPE；不存在 → ERR_NODE_NOT_FOUND
    let (c, v) = run(&w, &["query", "--kind", "actor_state", "--target", "n1"]);
    assert_eq!((c, code_of(&v)), (2, "ERR_PARAM_TYPE"));
    let (c, v) = run(&w, &["query", "--kind", "reach", "--target", "n3:nX"]);
    assert_eq!((c, code_of(&v)), (2, "ERR_NODE_NOT_FOUND"));

    // validate：7 条全 PASS、exit 0
    let (c, v) = run(&w, &["validate"]);
    assert_eq!(c, 0, "{v}");
    assert_eq!(code_of(&v), "VALIDATE_OK");
    assert_eq!(v["data"]["results"].as_array().unwrap().len(), 7);
    assert_eq!(v["data"]["all_passed"], true);

    // 未知规则 → ERR_SCHEMA_INVALID
    let (c, v) = run(&w, &["validate", "--rule", "nope"]);
    assert_eq!((c, code_of(&v)), (2, "ERR_SCHEMA_INVALID"));
    let _ = std::fs::remove_dir_all(&w);
}

/// docs/43 §四：`validate` FAIL → ok=false、exit 4、data.results 保留（含 detail）。
#[test]
fn cli_validate_fail_exit_code_and_detail() {
    let w = tmp("vfail");
    let (c, _) = run(&w, &["init", "--schema-version", "2"]);
    assert_eq!(c, 0);
    add_p2_world(&w);
    run(&w, &["link", "--from", "n3", "--to", "n4", "--input", "actor"]);
    run(&w, &["step", "--ticks", "1"]);
    run(&w, &["step", "--ticks", "1"]);
    // 改高度：P2 顶面 400 → 700，跨域不变量翻转
    let (_, v) = run(&w, &["node", "set-param", "--id", "n2", "--param", "z=300"]);
    assert_eq!(code_of(&v), "QUEUED");
    let (c, v) = run(&w, &["step", "--ticks", "1"]);
    assert_eq!(c, 0);
    assert_eq!(v["data"]["per_tick_hash"][0], "0x482a5bd880700dff6825d9d2399b29cda342a9155cde7b57f3a8df21568a78b5");

    let (c, v) = run(&w, &["validate"]);
    assert_eq!(c, 4, "VALIDATE_FAIL 退出码 4: {v}");
    assert_eq!(code_of(&v), "VALIDATE_FAIL");
    assert_eq!(v["ok"], false);
    assert_eq!(v["data"]["all_passed"], false);
    let rs = v["data"]["results"].as_array().unwrap();
    assert_eq!(rs.len(), 7);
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
    assert_eq!(fails, vec![
        ("reach_goal".to_string(), "not_reached:n5:HORIZON_EXCEEDED".to_string()),
        ("goal_grounded".to_string(), "goal_not_on_support:n5".to_string()),
    ]);
    // PASS 项省略 detail 键（A-43-02）
    assert!(rs.iter().filter(|r| r["result"] == "PASS").all(|r| r.get("detail").is_none()));

    // 显式规则：rollout 未达 → FAIL；--rule 也走 exit 4
    let (c, v) = run(&w, &["validate", "--rule", "reach_goal"]);
    assert_eq!(c, 4);
    assert_eq!(v["data"]["results"][0]["detail"], "not_reached:n5:HORIZON_EXCEEDED");
    let _ = std::fs::remove_dir_all(&w);
}

/// 无 P2 节点的 sv2 世界：`validate` 仍 3 条；显式 P2 规则 → FAIL(`not_applicable`)。
#[test]
fn cli_validate_without_p2_nodes() {
    let w = tmp("v3rules");
    let (c, _) = run(&w, &["init", "--schema-version", "2"]);
    assert_eq!(c, 0);
    let (_, v) = run(&w, &["node", "add", "--type", "const", "--params", "value=5"]);
    assert_eq!(code_of(&v), "QUEUED");
    let (c, v) = run(&w, &["step", "--ticks", "1"]);
    assert_eq!(c, 0, "{v}");
    let (c, v) = run(&w, &["validate"]);
    assert_eq!(c, 0);
    assert_eq!(v["data"]["results"].as_array().unwrap().len(), 3, "无 P2 节点 → 仍 3 条");
    let (c, v) = run(&w, &["validate", "--rule", "reach_goal"]);
    assert_eq!(c, 4);
    assert_eq!(v["data"]["results"][0]["result"], "FAIL");
    assert_eq!(v["data"]["results"][0]["detail"], "not_applicable");
    let (c, v) = run(&w, &["validate", "--rule", "goal_grounded"]);
    assert_eq!(c, 4);
    assert_eq!(v["data"]["results"][0]["detail"], "not_applicable");
    let _ = std::fs::remove_dir_all(&w);
}

/// T-P2-20：`verify` 双场景通过（CI 硬门禁）。
#[test]
fn cli_verify_scenarios() {
    let w = tmp("verify");
    let (c, _) = run(&w, &["init", "--schema-version", "2"]);
    assert_eq!(c, 0);
    let (c, v) = run(&w, &["verify", "--scenario", "p2-cross-domain"]);
    assert_eq!(c, 0, "{v}");
    assert_eq!(code_of(&v), "REPLAY_MATCH");
    assert_eq!(v["data"]["scenario"], "p2-cross-domain");
    assert_eq!(v["data"]["passed"], true);
    assert_eq!(v["data"]["expected"], GH_P2_03);
    assert_eq!(v["data"]["actual"], GH_P2_03);
    assert_eq!(v["data"]["per_tick_hash"].as_array().unwrap().len(), 3);

    let (c, v) = run(&w, &["verify", "--scenario", "save-step-restore"]);
    assert_eq!(c, 0, "{v}");
    assert_eq!(v["data"]["passed"], true);
    // verify 不触碰 --world
    let (_, h) = run(&w, &["hash"]);
    assert_eq!(h["data"]["hash"], GH_02, "verify 场景不得修改 --world");
    let _ = std::fs::remove_dir_all(&w);
}
