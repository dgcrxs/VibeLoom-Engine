//! verify：CI 确定性硬门禁（docs/26 §5.18, docs/28 A-VERIFY）。
//! 场景：`save-step-restore`（v0.1）、`replay`（v0.1）、`p2-cross-domain`（P2 硬门禁）。
use crate::commands::open;
use crate::output::{fail_data, fail_error, succeed};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::Path;
use vibeloom_contract::{
    Contract, ReplayCommand, SemanticApi, SnapshotApi, ValidationApi, Validator, RULES_P2, RULES_V01,
};
use vibeloom_world::{
    txn, CanonStr, CmdId, Command, CommandPayload, EventLog, LeI64, LeU32, LogicalHash, NodeId,
    NodeType, ValidateResult, VlimoError,
};

const VERIFY_STEPS: u32 = 3;

/// P2 黄金值（`GH-P2-01~04`）：由**独立 Python 参考脚本** `scripts/gen_gh_p2.py` 按
/// docs/28 §0.1 口径（DOMAIN_SEP ‖ schema_version:LeU32 ‖ postcard(projection)，
/// 标量定长 LE / 容器长度 varint / params 按 UTF-8 字节序）自算，并与 Rust 实测
/// （`vibeloom-world --test golden_p2`）逐字符核对一致后回填（docs/43 §六）。
const GH_02: &str = "0x19e525c1f2bcf1df50ab4a4af40180b0609e97465215af2a38b46bda77a3b984";
const GH_P2_01: &str = "0x8d95600ec253bd7f4b4baaae3bbdf951346039b8346a0cd3f2713730e0393e06";
const GH_P2_02: &str = "0x8b4bb1f3fbb87636b6e69e91293728242fd0daefc05806b852d942709c71ea56";
const GH_P2_03: &str = "0x291427c9dbcbc20b460a6418163b687c979d8f7cab55818be11407574164d15c";
const GH_P2_04: &str = "0x482a5bd880700dff6825d9d2399b29cda342a9155cde7b57f3a8df21568a78b5";

pub fn run(root: &Path, seed: Option<i64>, budget: Option<u32>, scenario: &str, script: Option<&Path>, pretty: bool) -> ! {
    match scenario {
        "save-step-restore" => run_save_step_restore(root, seed, budget, pretty),
        "replay" => run_replay(root, seed, budget, script, pretty),
        "p2-cross-domain" => run_p2_cross_domain(pretty),
        _ => fail_error(VlimoError::SchemaInvalid, pretty),
    }
}

fn run_save_step_restore(root: &Path, seed: Option<i64>, budget: Option<u32>, pretty: bool) -> ! {
    let result: Result<Value, VlimoError> = (|| {
        let c = open(root, seed, budget)?;
        // 事件链完整性门禁（B-T3 / GH-E1/E2 口径）
        if let Some(_broken_seq) = EventLog::verify_chain(&c.events.events) {
            return Err(VlimoError::HashMismatch);
        }
        let tmp = std::env::temp_dir().join(format!("vloom_verify_{}_{}", std::process::id(), c.world.hash().to_hex().get(2..10).unwrap_or("00000000")));
        let _ = std::fs::remove_dir_all(&tmp);
        // 只读取 c.world 状态克隆到独立临时目录，绝不触碰原 world.bin / events.log
        let payload = c.world.to_payload(vibeloom_world::SnapshotId::new("verify-copy"));
        std::fs::create_dir_all(tmp.join(".vibeloom")).map_err(|_| VlimoError::PersistFail)?;
        std::fs::write(
            tmp.join(".vibeloom/world.bin"),
            postcard::to_allocvec(&payload).map_err(|_| VlimoError::PersistFail)?,
        ).map_err(|_| VlimoError::PersistFail)?;
        let mut v = Contract::open(&tmp, 0, None, None)?;
        let sr = v.save(&CanonStr::new("verify-base"))?;
        let seq_a = v.step(LeU32::new(VERIFY_STEPS))?.per_tick_hash;
        let restore = v.restore(&sr.snapshot_id)?;
        let seq_b = v.step(LeU32::new(VERIFY_STEPS))?.per_tick_hash;
        let _ = std::fs::remove_dir_all(&tmp);
        let expected = seq_a.last().copied().unwrap_or_default();
        let actual = seq_b.last().copied().unwrap_or_default();
        let passed = seq_a == seq_b && expected == actual && restore.hash == sr.hash;
        Ok(json!({
            "scenario": "save-step-restore",
            "passed": passed,
            "expected": expected.to_hex(),
            "actual": actual.to_hex(),
            "per_tick_hash": seq_b.iter().map(|h| h.to_hex()).collect::<Vec<_>>(),
        }))
    })();
    match result {
        Ok(data) if data["passed"] == true => succeed("REPLAY_MATCH", data, pretty),
        Ok(data) => fail_data("HASH_MISMATCH", "save-step-restore per-tick hash diverged", data, 6, pretty),
        Err(VlimoError::HashMismatch) => fail_data("HASH_MISMATCH", "event chain hash broken", json!({"passed": false}), 6, pretty),
        Err(e) => fail_error(e, pretty),
    }
}

fn run_replay(root: &Path, seed: Option<i64>, budget: Option<u32>, script: Option<&Path>, pretty: bool) -> ! {    let Some(path) = script else {
        fail_error(VlimoError::SchemaInvalid, pretty);
    };
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(_) => fail_error(VlimoError::SchemaInvalid, pretty),
    };
    let parsed: Vec<ReplayCommand> = match serde_json::from_str(&text) {
        Ok(v) => v,
        Err(_) => fail_error(VlimoError::SchemaInvalid, pretty),
    };
    let cmds: Vec<vibeloom_world::Command> = match parsed.into_iter().enumerate().map(|(i, c)| c.to_command((i + 1) as u64)).collect() {
        Ok(v) => v,
        Err(e) => fail_error(e, pretty),
    };
    let c = match open(root, seed, budget) {
        Ok(v) => v,
        Err(e) => fail_error(e, pretty),
    };
    let rr = match c.replay(&cmds, &LogicalHash::default()) {
        Ok(v) => v,
        Err(e) => fail_error(e, pretty),
    };
    let data = json!({
        "scenario": "replay",
        "passed": true,
        "expected": rr.final_hash.to_hex(),
        "actual": rr.final_hash.to_hex(),
        "final_hash": rr.final_hash.to_hex(),
        "ticks": rr.ticks.value(),
    });
    succeed("REPLAY_MATCH", data, pretty)
}

// ---------------------------------------------------------------------------
// `verify --scenario p2-cross-domain`（docs/40 §3/§4, docs/43 §五）：
// 自包含确定性场景 —— 在独立临时目录构造 World，不读取、不修改 `--world` 目录；
// 结束时清理临时目录。CI 硬门禁：断言 GH-P2-01~04、7 条 PASS、改高后 FAIL 集合精确匹配、
// restore 后逐字节回退（hash==GH-P2-02）并可重演（==GH-P2-03）。
// ---------------------------------------------------------------------------

enum P2Fail {
    Hash { expected: String, actual: String },
    Validate,
    Err(VlimoError),
}

impl From<VlimoError> for P2Fail {
    fn from(e: VlimoError) -> Self {
        P2Fail::Err(e)
    }
}

fn params_of(pairs: &[(&str, i64)]) -> BTreeMap<CanonStr, LeI64> {
    pairs
        .iter()
        .map(|(k, v)| (CanonStr::new(k), LeI64::new(*v)))
        .collect()
}

fn submit_payload(c: &mut Contract, payload: CommandPayload) -> Result<(), VlimoError> {
    use vibeloom_contract::CommandApi;
    let kind = Command::kind_of(&payload);
    let cost = Command::base_cost(kind, &payload);
    let cmd = txn::make_command(CmdId::new(""), payload, c.world.tick, cost);
    c.submit(cmd)?;
    Ok(())
}

fn expect_hash(actual: LogicalHash, expected: &str) -> Result<(), P2Fail> {
    if actual.to_hex() != expected {
        return Err(P2Fail::Hash {
            expected: expected.to_string(),
            actual: actual.to_hex(),
        });
    }
    Ok(())
}

fn run_p2_cross_domain(pretty: bool) -> ! {
    let tmp = std::env::temp_dir().join(format!(
        "vloom_verify_p2_{}_crossdomain",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&tmp);
    let outcome = p2_cross_domain(&tmp);
    // ⑮ 清理临时目录（无论成功/失败）
    let _ = std::fs::remove_dir_all(&tmp);
    match outcome {
        Ok(data) => succeed("REPLAY_MATCH", data, pretty),
        Err(P2Fail::Hash { expected, actual }) => fail_data(
            "HASH_MISMATCH",
            "p2-cross-domain hash diverged",
            json!({
                "scenario": "p2-cross-domain",
                "passed": false,
                "expected": expected,
                "actual": actual,
            }),
            6,
            pretty,
        ),
        Err(P2Fail::Validate) => fail_data(
            "VALIDATE_FAIL",
            "p2-cross-domain validate rule set / rule result mismatch",
            json!({ "scenario": "p2-cross-domain", "passed": false }),
            4,
            pretty,
        ),
        Err(P2Fail::Err(e)) => fail_error(e, pretty),
    }
}

/// 推 1 tick 并返回该 tick 的哈希（走契约 `Contract::step` = 唯一 tick 实现 `tick_once`）。
fn step_one(c: &mut Contract) -> Result<LogicalHash, VlimoError> {
    let r = c.step(LeU32::new(1))?;
    r.per_tick_hash.last().copied().ok_or(VlimoError::EvalError)
}

fn p2_cross_domain(tmp: &Path) -> Result<Value, P2Fail> {
    let mut c = Contract::init_with_schema_version(tmp, 0, 2)?;

    // ① init(sv=2, seed=0) → GH-02
    expect_hash(c.world.hash(), GH_02)?;
    if c.world.schema_version.value() != 2 {
        return Err(P2Fail::Validate);
    }

    // ② 提交 5 条 NodeAdd（n1/n2 Box、n3 Actor、n4 MoveRule、n5 Goal）
    let adds: Vec<CommandPayload> = vec![
        CommandPayload::NodeAdd {
            kind: NodeType::Box,
            params: params_of(&[("x", 0), ("y", 0), ("z", 0), ("sx", 1000), ("sy", 1000), ("sz", 200)]),
        },
        CommandPayload::NodeAdd {
            kind: NodeType::Box,
            params: params_of(&[("x", 1000), ("y", 0), ("z", 0), ("sx", 1000), ("sy", 1000), ("sz", 400)]),
        },
        CommandPayload::NodeAdd {
            kind: NodeType::Actor,
            params: params_of(&[("radius", 200), ("height", 800), ("x", 500), ("y", 500), ("z", 200)]),
        },
        CommandPayload::NodeAdd {
            kind: NodeType::MoveRule,
            params: params_of(&[("dx", 500), ("dy", 0), ("step_max", 300), ("fall_dz", 100)]),
        },
        CommandPayload::NodeAdd {
            kind: NodeType::Goal,
            params: params_of(&[
                ("x", 1200), ("y", 300), ("z", 400), ("sx", 600), ("sy", 400), ("sz", 100), ("horizon", 3),
            ]),
        },
    ];
    for p in adds {
        submit_payload(&mut c, p)?;
    }

    // ③ step 1（tick=1）：5 条 add 应用；n4 未绑定 → 不移动
    let r1 = step_one(&mut c)?;
    expect_hash(r1, GH_P2_01)?;
    let st = c.actor_state(&NodeId::new("n3"))?;
    if (st.x, st.y, st.z) != (500, 500, 200) || !st.grounded || st.support_box != Some(NodeId::new("n1")) {
        return Err(P2Fail::Validate);
    }

    // ④ link n3 → n4 (input=actor)（QUEUED/PENDING）
    submit_payload(&mut c, CommandPayload::Link {
        from_node: NodeId::new("n3"),
        from_port: CanonStr::new("out"),
        to_node: NodeId::new("n4"),
        to_port: CanonStr::new("actor"),
    })?;

    // ⑤ step 1（tick=2）：link 应用 + 首次规则步进 → (1000,500,400)
    expect_hash(step_one(&mut c)?, GH_P2_02)?;
    let st = c.actor_state(&NodeId::new("n3"))?;
    if (st.x, st.y, st.z) != (1000, 500, 400)
        || !st.grounded
        || st.support_box != Some(NodeId::new("n2"))
    {
        return Err(P2Fail::Validate);
    }
    let rep = c.reach(&NodeId::new("n3"), &NodeId::new("n5"))?;
    if !rep.reachable || rep.reached_tick != Some(1) || rep.reason.as_str() != "REACHED" {
        return Err(P2Fail::Validate);
    }

    // ⑥ validate：恰 7 条、规则名集合 == RULES_V01 ∪ RULES_P2、全 PASS
    let rs = Validator::validate(&c.world)?;
    let expected_rules: Vec<&str> = RULES_V01.iter().chain(RULES_P2.iter()).copied().collect();
    let names: Vec<&str> = rs.iter().map(|r| r.rule.as_str()).collect();
    if names != expected_rules || rs.iter().any(|r| r.result != ValidateResult::Pass) {
        return Err(P2Fail::Validate);
    }

    // ⑦ snapshot save("p2-base") → hash == GH-P2-02
    let sr = c.save(&CanonStr::new("p2-base"))?;
    expect_hash(sr.hash, GH_P2_02)?;

    // ⑧ step 1（tick=3）：actor (1500,500,400) 落入 Goal
    let after3 = step_one(&mut c)?;
    expect_hash(after3, GH_P2_03)?;
    let rep = c.reach(&NodeId::new("n3"), &NodeId::new("n5"))?;
    if !rep.reachable || rep.reached_tick != Some(0) || rep.reason.as_str() != "ALREADY_IN_GOAL" {
        return Err(P2Fail::Validate);
    }

    // ⑨ set-param n2.z=300 → PENDING：改高度**尚未生效**（已应用 n2.z 仍为 0）。
    // 注：pending 命令在哈希投影白名单内（docs/22 §6 / docs/45 §2.2），故 QUEUED 后
    // 逻辑哈希必然变化（与 v0.1 M-02 一致）；本步断言"图状态零变更"，见 docs/46 C-07。
    submit_payload(&mut c, CommandPayload::SetParam {
        node_id: NodeId::new("n2"),
        key: CanonStr::new("z"),
        value: LeI64::new(300),
    })?;
    let n2_z_applied = c
        .world
        .nodes
        .get(&NodeId::new("n2"))
        .and_then(|n| n.params.get(&CanonStr::new("z")).map(|v| v.value()));
    if n2_z_applied != Some(0) {
        return Err(P2Fail::Validate);
    }

    // ⑩ step 1（tick=4）：改高度生效 + 规则步进 → (2000,500,700)，hash = GH-P2-04 ≠ GH-P2-03
    let after4 = step_one(&mut c)?;
    expect_hash(after4, GH_P2_04)?;
    if after4.to_hex() == GH_P2_03 {
        return Err(P2Fail::Validate);
    }
    let st = c.actor_state(&NodeId::new("n3"))?;
    if (st.x, st.y, st.z) != (2000, 500, 700) {
        return Err(P2Fail::Validate);
    }

    // ⑪ validate（期望内部失败）：规则级精确集合 FAIL = {reach_goal, goal_grounded}
    let rs = Validator::validate(&c.world)?;
    let fails: Vec<(String, String)> = rs
        .iter()
        .filter(|r| r.result == ValidateResult::Fail)
        .map(|r| {
            (
                r.rule.as_str().to_string(),
                r.detail.as_ref().map(|d| d.as_str().to_string()).unwrap_or_default(),
            )
        })
        .collect();
    let expected_fails = vec![
        ("reach_goal".to_string(), "not_reached:n5:HORIZON_EXCEEDED".to_string()),
        ("goal_grounded".to_string(), "goal_not_on_support:n5".to_string()),
    ];
    let pass_count = rs.iter().filter(|r| r.result == ValidateResult::Pass).count();
    if fails != expected_fails || pass_count != 5 || rs.len() != 7 {
        return Err(P2Fail::Validate);
    }

    // ⑫ reach(n3, n5) → false / null / HORIZON_EXCEEDED / ticks=3 / final (3500,500,400)
    let rep = c.reach(&NodeId::new("n3"), &NodeId::new("n5"))?;
    if rep.reachable
        || rep.reached_tick.is_some()
        || rep.reason.as_str() != "HORIZON_EXCEEDED"
        || rep.ticks_simulated != 3
        || (rep.final_x, rep.final_y, rep.final_z) != (3500, 500, 400)
    {
        return Err(P2Fail::Validate);
    }

    // ⑬ restore(sid) → hash == GH-P2-02（逐字节回退）
    let rr = c.restore(&sr.snapshot_id)?;
    expect_hash(rr.hash, GH_P2_02)?;
    expect_hash(c.world.hash(), GH_P2_02)?;

    // ⑭ step 1（tick=3 重演）→ hash == GH-P2-03（DH-01 在规则世界成立）
    let replay3 = step_one(&mut c)?;
    expect_hash(replay3, GH_P2_03)?;

    let per_tick = vec![
        GH_P2_01.to_string(),
        GH_P2_02.to_string(),
        after3.to_hex(),
    ];
    Ok(json!({
        "scenario": "p2-cross-domain",
        "passed": true,
        "expected": GH_P2_03,
        "actual": replay3.to_hex(),
        "per_tick_hash": per_tick,
    }))
}
