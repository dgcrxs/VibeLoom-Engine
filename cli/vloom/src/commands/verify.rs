//! verify：CI 确定性硬门禁（docs/26 §5.18, docs/28 A-VERIFY, docs/54 §六）。
//! 场景：`save-step-restore`（v0.1）、`replay`（v0.1）、`p2-cross-domain`（P2 硬门禁）、
//! `p3-timeline-video`（P3 硬门禁：时间轴与视频求值，零污染 + 黄金值 + 11 条规则）。
use crate::commands::open;
use crate::output::{fail_data, fail_error, succeed};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::Path;
use vibeloom_contract::{
    scene_json, scene_svg_text, CommandApi, Contract, FrameApi, ObserveApi, ReplayCommand,
    SemanticApi, SnapshotApi, ValidationApi, Validator, RULES_P2, RULES_P3, RULES_V01,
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

/// P3 黄金值（`GH-P3-00~04`）：由**独立 Python 参考脚本** `scripts/gen_gh_p3.py` 按
/// docs/51 §3.2 / docs/52 §七 公式与 §六 语义自算，并与 Rust 实测
/// （`vibeloom-world --test golden_p3`、`vibeloom-video --test p3_video`）逐字符核对一致后回填。
const GH_P3_00: &str = "0x316c5569c013dfe16bddf5ce78017ce0e305cdf2874441ab639eb803371c7274";
const GH_P3_01: &str = "0xe1b31edfc6f6d83e66819a2a05a89e1ab055cb9352c54c139dde8b8bd610bf9c";
const GH_P3_02: &str = "0x67df99196c1c2a70bb527e54ac5a0a3787f4df6541fa4792df523406d8bd75ae";
const GH_P3_03: &str = "0xf56d8f5487e19270903902eb0f4c6f2a21b9dc73bf52cf3af892dfceb11f58b5";
const GH_P3_04: &str = "0xc8c6d5fc55683d954508bc08a6322b2453f98580d5024b79549470f2a04fffee";

/// F4 黄金值（`GH-F4-00~02`）：由**独立 Python 参考脚本** `scripts/gen_gh_f4.py` 按
/// docs/64 §6.1/§6.4、docs/65 §三/§五 公式自算，并与 Rust 实测/CLI preview 逐字符核对
/// 一致后回填（禁预填、禁改公式凑值）。以 P3 `p3-timeline-video` H1 状态（7 节点+3 边，tick=2）为准。
const GH_F4_H1_SOURCE_HASH: &str = "0x6dd462ca0873cc625e6846ebea11579606c8d5bc8510545331b47a9b051990d2";
const GH_F4_00_SCENE_HASH: &str = "0xd8e09ca93540b3ea043e05d0a1947fad4464770df44a750767fd012180258bb3";
const GH_F4_00_JSON_SHA256: &str = "0x332d8ee502272cab9a82d79d9d0b847903caf5fffc4a598ef6948322e84cc7d9";
const GH_F4_01_FRAME_HASH: &str = "0x67df99196c1c2a70bb527e54ac5a0a3787f4df6541fa4792df523406d8bd75ae";
const GH_F4_01_SCENE_HASH: &str = "0x51212913fe80f606c8184b8b49f868cfe90c9199812cfb53e1797a6bd2f0e428";
const GH_F4_02_SVG_SHA256: &str = "0x6b7a72c8ddf324f9ddc982e16fe39b3bf9094ab63ca99ea5269fc017d7513771";

/// F5 黄金值（`GH-F5-00~04`）：由独立 Python 参考脚本 `scripts/gen_gh_f5.py` 自算，
/// 并与 Rust 契约/CLI 实测逐字符一致后回填（禁预填、禁改公式凑值）。
const GH_F5_00: &str = "0x84b0bc6394c6ca6669861541c8f219c4ecb831e93a2b2445230f2f3a4e04e6ad";
const GH_F5_01: &str = "0xbde8f18a0ea676cef9142b8fade5e7e4e0a1c722bc1f984aee42201c6111007a";
const GH_F5_02: &str = "0xe84e4466ad4b2f274644aac9894b3cd99d89b35884ed4191535988182b9dc4fc";
const GH_F5_03: &str = "0x524d186e5fa36469bebd1bb8e0b035c5f4b8747668cdac56146e74826046ea4e";
const GH_F5_04: &str = "0xbde8f18a0ea676cef9142b8fade5e7e4e0a1c722bc1f984aee42201c6111007a";

/// F6 黄金值（`GH-F6-00~05`）：由独立 Python 参考脚本 `scripts/gen_gh_f6.py` 自算，
/// 并与 Rust 契约/CLI 实测逐字符一致后回填（禁预填、禁改公式凑值）。
const GH_F6_00: &str = "0x2f582faba6d6b6014526151f5f67e7abe970db055967ee9eb2f5e5a1221597ed";
const GH_F6_01: &str = "0xdc35057734396cb913ec39154d82b33686e192b91ae35f9ae721309174ce8b6c";
const GH_F6_02: &str = "0xca1cefd7b822acdd176c14f39b199341112fbea1d73f9019b93ad44f956d354b";
const GH_F6_03: &str = "0x1957eb306c68f6e1d7fa83be53b1036880f8c2dddaf8f14c7368a97ced2e5cfb";
const GH_F6_04: &str = "0x0334079b8d38d838de5861706f9ccc9c86653482615dc425cc36954ced704b4f";
const GH_F6_05: &str = "0xcf51ba5b0c5da87b183a6b0c68b51d891d35092ab9aa53465590092c284a9b96";

pub fn run(root: &Path, seed: Option<i64>, budget: Option<u32>, scenario: &str, script: Option<&Path>, pretty: bool) -> ! {
    match scenario {
        "save-step-restore" => run_save_step_restore(root, seed, budget, pretty),
        "replay" => run_replay(root, seed, budget, script, pretty),
        "p2-cross-domain" => run_p2_cross_domain(pretty),
        "p3-timeline-video" => run_p3_timeline_video(pretty),
        "f4-readonly-preview" => run_f4_readonly_preview(pretty),
        "f5-asset-bundle" => run_f5_asset_bundle(pretty),
        "f6-scene-geometry" => run_f6_scene_geometry(pretty),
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

// ---------------------------------------------------------------------------
// `verify --scenario p3-timeline-video`（docs/51 §六 / docs/54 §六）：
// 自包含确定性场景 —— 独立临时目录 `temp_dir()/vloom_verify_p3_<pid>_timeline`，
// 不读取、不修改 `--world`；结束（无论成败）清理。全程走契约面（非 CLI 子进程）。
// 16 步断言：init → GH-P3-00；7 节点；3 边；H1；save；基线向量 B（7 项）；
// export → GH-P3-01~04；B 零污染；二次 export 字节相同；frame 0/100/200 与黄金值一致；
// frame 250 右端夹取；validate 恰 11 条全 PASS；负例 set-param(n5.t=400) → 精确 FAIL 集合；
// restore → 帧哈希复原（DH-P3-04）。
// ---------------------------------------------------------------------------

enum P3Fail {
    Hash { expected: String, actual: String },
    Validate,
    Err(VlimoError),
}

impl From<VlimoError> for P3Fail {
    fn from(e: VlimoError) -> Self {
        P3Fail::Err(e)
    }
}
impl From<std::io::Error> for P3Fail {
    fn from(_: std::io::Error) -> Self {
        P3Fail::Err(VlimoError::PersistFail)
    }
}

/// 复用既有 `expect_hash` 辅助（场景内哈希比对口径一致）。
impl From<P2Fail> for P3Fail {
    fn from(e: P2Fail) -> Self {
        match e {
            P2Fail::Hash { expected, actual } => P3Fail::Hash { expected, actual },
            P2Fail::Validate => P3Fail::Validate,
            P2Fail::Err(e) => P3Fail::Err(e),
        }
    }
}

/// 零污染基线向量（docs/51 §六 步 7，7 项）。
#[derive(Clone, Debug, PartialEq, Eq)]
struct Baseline {
    world_bin_sha: String,
    events_lines: usize,
    hash: String,
    tick: u64,
    rng_state: u64,
    pending: usize,
    eval_mode: String,
}

fn capture_baseline(root: &Path, c: &Contract) -> Baseline {
    use sha2::{Digest, Sha256};
    let bin = std::fs::read(root.join(".vibeloom").join("world.bin")).unwrap_or_default();
    let world_bin_sha = format!("{:x}", Sha256::digest(&bin));
    let events = std::fs::read_to_string(root.join(".vibeloom").join("events.log")).unwrap_or_default();
    let events_lines = events.lines().filter(|l| !l.trim().is_empty()).count();
    Baseline {
        world_bin_sha,
        events_lines,
        hash: c.world.hash().to_hex(),
        tick: c.world.tick.value(),
        rng_state: c.world.rng.state.value(),
        pending: c.world.pending_commands.len(),
        eval_mode: c.world.eval_mode.as_str().to_string(),
    }
}

fn baseline_desc(b: &Baseline) -> String {
    format!(
        "world_bin_sha={};events_lines={};hash={};tick={};rng_state={};pending={};eval_mode={}",
        b.world_bin_sha, b.events_lines, b.hash, b.tick, b.rng_state, b.pending, b.eval_mode
    )
}

fn run_p3_timeline_video(pretty: bool) -> ! {
    let tmp = std::env::temp_dir().join(format!(
        "vloom_verify_p3_{}_timeline",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&tmp);
    let outcome = p3_timeline_video(&tmp);
    // ⑯ 清理临时目录（无论成功/失败）
    let _ = std::fs::remove_dir_all(&tmp);
    match outcome {
        Ok(data) => succeed("REPLAY_MATCH", data, pretty),
        Err(P3Fail::Hash { expected, actual }) => fail_data(
            "HASH_MISMATCH",
            "p3-timeline-video hash diverged",
            json!({
                "scenario": "p3-timeline-video",
                "passed": false,
                "expected": expected,
                "actual": actual,
            }),
            6,
            pretty,
        ),
        Err(P3Fail::Validate) => fail_data(
            "VALIDATE_FAIL",
            "p3-timeline-video validate rule set / rule result mismatch",
            json!({ "scenario": "p3-timeline-video", "passed": false }),
            4,
            pretty,
        ),
        Err(P3Fail::Err(e)) => fail_error(e, pretty),
    }
}

fn p3_timeline_video(tmp: &Path) -> Result<Value, P3Fail> {
    // ① init(sv=3, seed=0) → hash == GH-P3-00；schema_version == 3
    let mut c = Contract::init_with_schema_version(tmp, 0, 3)?;
    expect_hash(c.world.hash(), GH_P3_00)?;
    if c.world.schema_version.value() != 3 {
        return Err(P3Fail::Validate);
    }

    // ② 提交 7 条 NodeAdd（序：n1→n7）→ 均 PENDING
    let adds: Vec<CommandPayload> = vec![
        CommandPayload::NodeAdd {
            kind: NodeType::Box,
            params: params_of(&[("x", 0), ("y", 0), ("z", 0), ("sx", 1000), ("sy", 1000), ("sz", 200)]),
        },
        CommandPayload::NodeAdd {
            kind: NodeType::Actor,
            params: params_of(&[("radius", 200), ("height", 800), ("x", 500), ("y", 500), ("z", 200)]),
        },
        CommandPayload::NodeAdd {
            kind: NodeType::Goal,
            params: params_of(&[
                ("x", 300), ("y", 300), ("z", 200),
                ("sx", 400), ("sy", 400), ("sz", 100), ("horizon", 3),
            ]),
        },
        CommandPayload::NodeAdd {
            kind: NodeType::Camera,
            params: params_of(&[
                ("x", 2000), ("y", 500), ("z", 1200),
                ("tx", 500), ("ty", 500), ("tz", 200),
                ("far", 4000), ("half_span", 3000),
            ]),
        },
        CommandPayload::NodeAdd {
            kind: NodeType::Keyframe,
            params: params_of(&[
                ("t", 0), ("x", 2000), ("y", 500), ("z", 1200),
                ("tx", 500), ("ty", 500), ("tz", 200),
            ]),
        },
        CommandPayload::NodeAdd {
            kind: NodeType::Keyframe,
            params: params_of(&[
                ("t", 200), ("x", 2000), ("y", 2400), ("z", 1200),
                ("tx", 500), ("ty", 2400), ("tz", 200),
            ]),
        },
        CommandPayload::NodeAdd {
            kind: NodeType::Compositor,
            params: params_of(&[("w", 640), ("h", 360), ("frames", 3), ("t0", 0), ("dt", 100)]),
        },
    ];
    for p in adds {
        submit_pending(&mut c, p)?;
    }
    if !c.world.nodes.is_empty() {
        return Err(P3Fail::Validate);
    }

    // ③ step 1（tick=1）：7 节点全部应用（无 MoveRule → 无规则步进）；记 H0
    let h0 = step_one(&mut c)?;
    if c.world.nodes.len() != 7 || c.world.tick.value() != 1 {
        return Err(P3Fail::Validate);
    }

    // ④ 提交 3 条 Link（l1/l2/l3）→ 均 PENDING（图状态零变更）
    for (to, port) in [("n5", "camera"), ("n6", "camera"), ("n7", "camera")] {
        submit_pending(
            &mut c,
            CommandPayload::Link {
                from_node: NodeId::new("n4"),
                from_port: CanonStr::new("out"),
                to_node: NodeId::new(to),
                to_port: CanonStr::new(port),
            },
        )?;
    }

    // ⑤ step 1（tick=2）：3 边应用；记 H1（H1 ≠ H0）
    let h1 = step_one(&mut c)?;
    if h1 == h0 {
        return Err(P3Fail::Hash {
            expected: format!("!= {}", h0.to_hex()),
            actual: h1.to_hex(),
        });
    }
    if c.world.edges.len() != 3 {
        return Err(P3Fail::Validate);
    }

    // ⑥ snapshot save("p3-base") → S0.hash == H1
    let s0 = c.save(&CanonStr::new("p3-base"))?;
    expect_hash(s0.hash, &h1.to_hex())?;

    // ⑦ 取基线向量 B（7 项）
    let b = capture_baseline(tmp, &c);

    // ⑧ export(n7) → frames==3、frame_hashes == GH-P3-01~03、seq_hash == GH-P3-04、source_hash == H1
    let seq = c.export_sequence(&NodeId::new("n7"))?;
    if seq.frames != 3 || seq.source_hash != h1 {
        return Err(P3Fail::Hash {
            expected: h1.to_hex(),
            actual: seq.source_hash.to_hex(),
        });
    }
    let hashes: Vec<String> = seq.frame_hashes().iter().map(|h| h.to_hex()).collect();
    let golden = vec![
        GH_P3_01.to_string(),
        GH_P3_02.to_string(),
        GH_P3_03.to_string(),
    ];
    if hashes != golden {
        return Err(P3Fail::Hash {
            expected: golden.join(","),
            actual: hashes.join(","),
        });
    }
    if seq.seq_hash.to_hex() != GH_P3_04 {
        return Err(P3Fail::Hash {
            expected: GH_P3_04.to_string(),
            actual: seq.seq_hash.to_hex(),
        });
    }
    // 逐帧可见集合（docs/51 §六 表）
    let expect_vis: [Vec<&str>; 3] = [vec!["n1"], vec!["n1"], vec![]];
    for (i, v) in expect_vis.iter().enumerate() {
        let got: Vec<&str> = seq.items[i].visible.iter().map(|n| n.as_str()).collect();
        if got != *v {
            return Err(P3Fail::Hash {
                expected: format!("visible[{}]={:?}", i, v),
                actual: format!("visible[{}]={:?}", i, got),
            });
        }
    }

    // ⑨ 比对基线 B（七项逐项相同 → 零污染硬断言）
    let b_after = capture_baseline(tmp, &c);
    if b_after != b {
        return Err(P3Fail::Hash {
            expected: baseline_desc(&b),
            actual: baseline_desc(&b_after),
        });
    }

    // ⑩ 二次独立 export（不同 --out）：两次导出字节完全相同
    let text_a = vibeloom_contract::export_json(&seq, c.world.schema_version.value())?;
    let seq2 = c.export_sequence(&NodeId::new("n7"))?;
    let text_b = vibeloom_contract::export_json(&seq2, c.world.schema_version.value())?;
    if text_a != text_b {
        return Err(P3Fail::Hash {
            expected: "两次 export_json 字节相同".to_string(),
            actual: "字节不同".to_string(),
        });
    }
    let out_a = tmp.join("export-a.json");
    let out_b = tmp.join("export-b.json");
    let bytes_a = crate::commands::frame::write_export_file(&out_a, &text_a)?;
    let bytes_b = crate::commands::frame::write_export_file(&out_b, &text_b)?;
    if bytes_a != bytes_b || std::fs::read(&out_a).ok() != std::fs::read(&out_b).ok() {
        return Err(P3Fail::Hash {
            expected: format!("bytes={bytes_a}"),
            actual: format!("bytes={bytes_b}"),
        });
    }

    // ⑪ frame(n7, at=0/100/200) → 与 §8 逐帧哈希/姿态一致；基线 B 仍不变
    let frame_expect: [(i64, [i64; 3], [i64; 3], u32, &str); 3] = [
        (0, [2000, 500, 1200], [500, 500, 200], 0, GH_P3_01),
        (100, [2000, 1450, 1200], [500, 1450, 200], 0, GH_P3_02),
        (200, [2000, 2400, 1200], [500, 2400, 200], 0, GH_P3_03),
    ];
    for (i, (t, eye, target, axis, gh)) in frame_expect.iter().enumerate() {
        let f = c.frame_at(&NodeId::new("n7"), *t)?;
        if f.frame_hash.to_hex() != *gh || f.t != *t {
            return Err(P3Fail::Hash {
                expected: gh.to_string(),
                actual: f.frame_hash.to_hex(),
            });
        }
        if f.eye != *eye || f.target != *target || f.axis != *axis {
            return Err(P3Fail::Hash {
                expected: format!("frame_hash={gh} eye/target/axis 与 docs/51 手算表一致"),
                actual: format!("eye={:?} target={:?} axis={}", f.eye, f.target, f.axis),
            });
        }
        // 单帧哈希 == 序列内对应帧哈希（FV-P3-06）
        if f.frame_hash.to_hex() != hashes[i] {
            return Err(P3Fail::Hash {
                expected: hashes[i].clone(),
                actual: f.frame_hash.to_hex(),
            });
        }
        if capture_baseline(tmp, &c) != b {
            return Err(P3Fail::Hash {
                expected: baseline_desc(&b),
                actual: baseline_desc(&capture_baseline(tmp, &c)),
            });
        }
    }

    // ⑫ frame(n7, at=250) → FRAME_OK、姿态 == n6（右端夹取）；基线 B 仍不变
    let f250 = c.frame_at(&NodeId::new("n7"), 250)?;
    if f250.eye != [2000, 2400, 1200] || f250.target != [500, 2400, 200] {
        return Err(P3Fail::Hash {
            expected: "eye=[2000,2400,1200] target=[500,2400,200] (右端夹取)".to_string(),
            actual: format!("eye={:?} target={:?}", f250.eye, f250.target),
        });
    }
    if capture_baseline(tmp, &c) != b {
        return Err(P3Fail::Hash {
            expected: baseline_desc(&b),
            actual: baseline_desc(&capture_baseline(tmp, &c)),
        });
    }

    // ⑬ validate → 恰 11 条，规则名序列 == RULES_V01 ∪ RULES_P2 ∪ RULES_P3，全 PASS
    let rs = Validator::validate(&c.world)?;
    let expected_rules: Vec<&str> = RULES_V01
        .iter()
        .chain(RULES_P2.iter())
        .chain(RULES_P3.iter())
        .copied()
        .collect();
    let names: Vec<&str> = rs.iter().map(|r| r.rule.as_str()).collect();
    if names != expected_rules || rs.iter().any(|r| r.result != ValidateResult::Pass) {
        return Err(P3Fail::Validate);
    }

    // ⑭ 负例：set-param(n5, t=400) → step 1（tick=3）→ validate FAIL 集合恰为
    //    {keyframe_monotonic: "non_monotonic:n4:n6"}，其余 10 条 PASS
    submit_pending(
        &mut c,
        CommandPayload::SetParam {
            node_id: NodeId::new("n5"),
            key: CanonStr::new("t"),
            value: LeI64::new(400),
        },
    )?;
    let _ = step_one(&mut c)?;
    if c.world.tick.value() != 3 {
        return Err(P3Fail::Validate);
    }
    let rs = Validator::validate(&c.world)?;
    if rs.len() != 11 {
        return Err(P3Fail::Validate);
    }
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
    let pass_count = rs.iter().filter(|r| r.result == ValidateResult::Pass).count();
    if fails != vec![("keyframe_monotonic".to_string(), "non_monotonic:n4:n6".to_string())]
        || pass_count != 10
    {
        return Err(P3Fail::Validate);
    }

    // ⑮ restore(S0) → hash == H1；再 export(n7) → 帧哈希/序列哈希与 §8 相同（DH-P3-04）
    let rr = c.restore(&s0.snapshot_id)?;
    expect_hash(rr.hash, &h1.to_hex())?;
    expect_hash(c.world.hash(), &h1.to_hex())?;
    let seq3 = c.export_sequence(&NodeId::new("n7"))?;
    let hashes3: Vec<String> = seq3.frame_hashes().iter().map(|h| h.to_hex()).collect();
    if hashes3 != hashes || seq3.seq_hash.to_hex() != GH_P3_04 {
        return Err(P3Fail::Hash {
            expected: format!("{GH_P3_04} / {}", hashes.join(",")),
            actual: format!("{} / {}", seq3.seq_hash.to_hex(), hashes3.join(",")),
        });
    }

    Ok(json!({
        "scenario": "p3-timeline-video",
        "passed": true,
        "expected": GH_P3_04,
        "actual": seq3.seq_hash.to_hex(),
        "frame_hashes": hashes,
        "rules": rs.len(),
    }))
}

/// 提交一条命令并要求 `PENDING`（P3 场景复用：7 NodeAdd + 3 Link + 1 SetParam）。
fn submit_pending(c: &mut Contract, payload: CommandPayload) -> Result<(), P3Fail> {
    let kind = Command::kind_of(&payload);
    let cost = Command::base_cost(kind, &payload);
    let cmd = txn::make_command(CmdId::new(""), payload, c.world.tick, cost);
    let receipt = c.submit(cmd)?;
    if receipt.status != vibeloom_world::CommandStatus::Pending {
        return Err(P3Fail::Validate);
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// `verify --scenario f4-readonly-preview`（docs/62 §8.1 / docs/65 §9.1 / docs/66 §六）：
// 自包含临时目录构造 H1 世界（不读写 --world），覆盖投影 → 五要素 → GH-F4-00~02
// → 与 frame/export 交叉一致 → 7 项基线向量零污染 → 两次投影字节一致 → 负例 → 清理。
// ---------------------------------------------------------------------------

fn sha_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    "0x".to_string() + &format!("{:x}", Sha256::digest(bytes))
}

/// 零污染基线向量 B（7 项，含 events.log 内容哈希，AC-F4-16）。
#[derive(Clone, Debug, PartialEq, Eq)]
struct BaselineF4 {
    world_bin_sha: String,
    events_sha: String,
    hash: String,
    tick: u64,
    rng_state: u64,
    pending: usize,
    eval_mode: String,
}

fn capture_baseline_f4(root: &Path, c: &Contract) -> BaselineF4 {
    let bin = std::fs::read(root.join(".vibeloom").join("world.bin")).unwrap_or_default();
    let events = std::fs::read(root.join(".vibeloom").join("events.log")).unwrap_or_default();
    BaselineF4 {
        world_bin_sha: sha_hex(&bin),
        events_sha: sha_hex(&events),
        hash: c.world.hash().to_hex(),
        tick: c.world.tick.value(),
        rng_state: c.world.rng.state.value(),
        pending: c.world.pending_commands.len(),
        eval_mode: c.world.eval_mode.as_str().to_string(),
    }
}

fn f4_fail_hash(expected: &str, actual: &str) -> P3Fail {
    P3Fail::Hash { expected: expected.to_string(), actual: actual.to_string() }
}

fn run_f4_readonly_preview(pretty: bool) -> ! {
    let tmp = std::env::temp_dir().join(format!(
        "vloom_verify_f4_{}_readonly",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&tmp);
    let outcome = f4_readonly_preview(&tmp);
    let _ = std::fs::remove_dir_all(&tmp);
    match outcome {
        Ok(data) => succeed("REPLAY_MATCH", data, pretty),
        Err(P3Fail::Hash { expected, actual }) => fail_data(
            "HASH_MISMATCH",
            "f4-readonly-preview hash diverged",
            json!({ "scenario": "f4-readonly-preview", "passed": false, "expected": expected, "actual": actual }),
            6,
            pretty,
        ),
        Err(P3Fail::Validate) => fail_data(
            "VALIDATE_FAIL",
            "f4-readonly-preview assertion failed",
            json!({ "scenario": "f4-readonly-preview", "passed": false }),
            4,
            pretty,
        ),
        Err(P3Fail::Err(e)) => fail_error(e, pretty),
    }
}

fn f4_readonly_preview(tmp: &Path) -> Result<Value, P3Fail> {
    // ① 构造与 P3 p3-timeline-video 完全一致的 H1（7 节点 + 3 边，tick=2）
    let mut c = Contract::init_with_schema_version(tmp, 0, 3)?;
    let adds: Vec<CommandPayload> = vec![
        CommandPayload::NodeAdd { kind: NodeType::Box, params: params_of(&[("x", 0), ("y", 0), ("z", 0), ("sx", 1000), ("sy", 1000), ("sz", 200)]) },
        CommandPayload::NodeAdd { kind: NodeType::Actor, params: params_of(&[("radius", 200), ("height", 800), ("x", 500), ("y", 500), ("z", 200)]) },
        CommandPayload::NodeAdd { kind: NodeType::Goal, params: params_of(&[("x", 300), ("y", 300), ("z", 200), ("sx", 400), ("sy", 400), ("sz", 100), ("horizon", 3)]) },
        CommandPayload::NodeAdd { kind: NodeType::Camera, params: params_of(&[("x", 2000), ("y", 500), ("z", 1200), ("tx", 500), ("ty", 500), ("tz", 200), ("far", 4000), ("half_span", 3000)]) },
        CommandPayload::NodeAdd { kind: NodeType::Keyframe, params: params_of(&[("t", 0), ("x", 2000), ("y", 500), ("z", 1200), ("tx", 500), ("ty", 500), ("tz", 200)]) },
        CommandPayload::NodeAdd { kind: NodeType::Keyframe, params: params_of(&[("t", 200), ("x", 2000), ("y", 2400), ("z", 1200), ("tx", 500), ("ty", 2400), ("tz", 200)]) },
        CommandPayload::NodeAdd { kind: NodeType::Compositor, params: params_of(&[("w", 640), ("h", 360), ("frames", 3), ("t0", 0), ("dt", 100)]) },
    ];
    for p in adds { submit_pending(&mut c, p)?; }
    let _ = step_one(&mut c)?;
    for (to, port) in [("n5", "camera"), ("n6", "camera"), ("n7", "camera")] {
        submit_pending(&mut c, CommandPayload::Link {
            from_node: NodeId::new("n4"), from_port: CanonStr::new("out"),
            to_node: NodeId::new(to), to_port: CanonStr::new(port),
        })?;
    }
    let h1 = step_one(&mut c)?;
    if h1.to_hex() != GH_F4_H1_SOURCE_HASH {
        return Err(f4_fail_hash(GH_F4_H1_SOURCE_HASH, &h1.to_hex()));
    }
    let _ = c.save(&CanonStr::new("f4-base"))?;
    let b = capture_baseline_f4(tmp, &c);
    let n7 = NodeId::new("n7");

    // ② GH-F4-00：at=0 五要素 + scene_hash + JSON 字节哈希 + SVG 字节哈希
    let s0 = c.project_scene(Some(&n7), Some(0))?;
    if s0.source_hash != GH_F4_H1_SOURCE_HASH || s0.scene_hash != GH_F4_00_SCENE_HASH {
        return Err(f4_fail_hash(GH_F4_00_SCENE_HASH, &s0.scene_hash));
    }
    if s0.render_items.is_empty() || s0.camera.is_none() || s0.keyframes.len() != 2
        || s0.frame_summary.is_none() || s0.units.fixed_scale != vibeloom_contract::FIXED_SCALE
    {
        return Err(P3Fail::Validate);
    }
    let j0 = scene_json(&s0)?;
    let v0 = scene_svg_text(&s0)?;
    if sha_hex(j0.as_bytes()) != GH_F4_00_JSON_SHA256 {
        return Err(f4_fail_hash(GH_F4_00_JSON_SHA256, &sha_hex(j0.as_bytes())));
    }
    if sha_hex(v0.as_bytes()) != GH_F4_02_SVG_SHA256 {
        return Err(f4_fail_hash(GH_F4_02_SVG_SHA256, &sha_hex(v0.as_bytes())));
    }
    if !(j0.ends_with('\n') && !j0.ends_with("\n\n") && j0.matches('\n').count() == 1
        && !j0.contains('.') && j0.starts_with("{\"format_version\":1,\"schema_version\":1,\"world_schema_version\":3,"))
    {
        return Err(P3Fail::Validate);
    }

    // ③ GH-F4-01：at=100 帧摘要交叉一致 frame_at/export_sequence
    let s100 = c.project_scene(Some(&n7), Some(100))?;
    if s100.scene_hash != GH_F4_01_SCENE_HASH {
        return Err(f4_fail_hash(GH_F4_01_SCENE_HASH, &s100.scene_hash));
    }
    let fs100 = s100.frame_summary.as_ref().ok_or(P3Fail::Validate)?;
    if fs100.frame_hash != GH_F4_01_FRAME_HASH || fs100.frame_hash != GH_P3_02 {
        return Err(f4_fail_hash(GH_P3_02, &fs100.frame_hash));
    }
    if fs100.seq_hash != GH_P3_04 {
        return Err(f4_fail_hash(GH_P3_04, &fs100.seq_hash));
    }
    let seq = c.export_sequence(&n7)?;
    for (t, gh) in [(0, GH_P3_01), (100, GH_P3_02), (200, GH_P3_03)] {
        let f = c.frame_at(&n7, t)?;
        let s = c.project_scene(Some(&n7), Some(t))?;
        if f.frame_hash.to_hex() != gh
            || s.frame_summary.as_ref().map(|x| x.frame_hash.as_str()) != Some(gh)
        {
            return Err(f4_fail_hash(gh, &f.frame_hash.to_hex()));
        }
    }
    if seq.seq_hash.to_hex() != GH_P3_04 {
        return Err(f4_fail_hash(GH_P3_04, &seq.seq_hash.to_hex()));
    }

    // ④ 7 项基线向量零污染 + 两次投影字节一致
    if capture_baseline_f4(tmp, &c) != b {
        return Err(P3Fail::Validate);
    }
    let s0b = c.project_scene(Some(&n7), Some(0))?;
    let j0b = scene_json(&s0b)?;
    let v0b = scene_svg_text(&s0b)?;
    if j0 != j0b || v0 != v0b || s0 != s0b {
        return Err(f4_fail_hash("两次投影字节相同", "字节不同"));
    }
    let pa = tmp.join("a.scene.json");
    let pb = tmp.join("b.scene.json");
    let sa = tmp.join("a.scene.svg");
    let sb = tmp.join("b.scene.svg");
    crate::commands::preview::write_preview_files(Some(&pa), &j0, Some(&sa), &v0)?;
    crate::commands::preview::write_preview_files(Some(&pb), &j0b, Some(&sb), &v0b)?;
    let read_file = |p: &Path| std::fs::read(p).map_err(|_| P3Fail::Validate);
    if read_file(&pa)? != read_file(&pb)? || read_file(&sa)? != read_file(&sb)? {
        return Err(f4_fail_hash("双产物两次字节相同", "字节不同"));
    }

    // ⑤ 异常负例（全只读，零副作用）
    let cases: [(Option<&NodeId>, Option<i64>, VlimoError); 4] = [
        (None, Some(0), VlimoError::ParamType),
        (Some(&n7), Some(-1), VlimoError::ParamType),
        (Some(&NodeId::new("nX")), None, VlimoError::NodeNotFound),
        (Some(&NodeId::new("n1")), None, VlimoError::ParamType),
    ];
    for (comp, at, expected) in cases {
        match c.project_scene(comp, at) {
            Err(e) if e == expected => {}
            other => return Err(f4_fail_hash(expected.code(), &format!("{other:?}"))),
        }
    }
    let bad_sv = vibeloom_world::World::new(6, 0); // C-11：负向边界 5 → 6
    if vibeloom_contract::observe_project_scene(&bad_sv, None, None) != Err(VlimoError::SchemaVersionUnsupported) {
        return Err(P3Fail::Validate);
    }
    let mut big = vibeloom_world::World::new(3, 0);
    for i in 0..4097 {
        let id = NodeId::new(&format!("b{i:05}"));
        big.nodes.insert(id.clone(), vibeloom_world::Node::new(id, NodeType::Box, params_of(&[
            ("x", 0), ("y", 0), ("z", 0), ("sx", 1), ("sy", 1), ("sz", 1),
        ])));
    }
    if vibeloom_contract::observe_project_scene(&big, None, None) != Err(VlimoError::BudgetExceeded) {
        return Err(P3Fail::Validate);
    }
    if capture_baseline_f4(tmp, &c) != b {
        return Err(P3Fail::Validate);
    }

    Ok(json!({
        "scenario": "f4-readonly-preview",
        "passed": true,
        "expected": GH_F4_00_SCENE_HASH,
        "actual": s0.scene_hash,
        "source_hash": GH_F4_H1_SOURCE_HASH,
        "scene_hash_at_100": GH_F4_01_SCENE_HASH,
        "frame_hash_at_100": GH_F4_01_FRAME_HASH,
        "json_sha256": GH_F4_00_JSON_SHA256,
        "svg_sha256": GH_F4_02_SVG_SHA256,
        "baseline": baseline_desc_f4(&b),
    }))
}

fn baseline_desc_f4(b: &BaselineF4) -> String {
    format!(
        "world_bin_sha={};events_sha={};hash={};tick={};rng_state={};pending={};eval_mode={}",
        b.world_bin_sha, b.events_sha, b.hash, b.tick, b.rng_state, b.pending, b.eval_mode
    )
}

// ---------------------------------------------------------------------------
// `verify --scenario f5-asset-bundle`（docs/72 §8.1 / docs/73 §8.5 / docs/75 §8.4）：
// 自包含临时世界（不读写 --world），覆盖三资产导入 → step → manifest → bundle
// export/verify/replay、零写断言与 16 个负例；结束清理临时目录。
// ---------------------------------------------------------------------------

const SAMPLE_GLTF: &str = concat!(
    r#"{"asset":{"version":"2.0"},"scenes":[{"nodes":[0,1]}],"nodes":[{"mesh":0},{"mesh":0}],"#,
    r#""meshes":[{"primitives":[{"attributes":{"POSITION":1}}]}],"#,
    r#""accessors":[{"componentType":5126,"count":1,"type":"SCALAR"},"#,
    r#"{"componentType":5126,"count":1,"type":"VEC3"},"#,
    r#"{"componentType":5123,"count":3,"type":"SCALAR"}],"#,
    r#""buffers":[{"byteLength":12,"uri":"data:application/octet-stream;base64,AAAAAAAAAAAAAAAA"}]}"#,
    "\n"
);

const SAMPLE_OBJ: &str = concat!(
    "# VibeLoom F5 sample OBJ\n",
    "o f5\n",
    "v 0 0 0\nv 1000 0 0\nv 1000 1000 0\n",
    "vt 0 0\nvt 1 0\n",
    "vn 0 0 1\n",
    "mtllib none.mtl\nusemtl none\n",
    "f 1/1/1 2/2/1 3/1/1\n"
);

fn f5_sample_png() -> Vec<u8> {
    fn push_chunk(out: &mut Vec<u8>, ctype: &[u8; 4], data: &[u8]) {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        out.extend_from_slice(ctype);
        out.extend_from_slice(data);
        let mut crc_input = Vec::with_capacity(4 + data.len());
        crc_input.extend_from_slice(ctype);
        crc_input.extend_from_slice(data);
        out.extend_from_slice(&vibeloom_asset::png::crc32(&crc_input).to_be_bytes());
    }
    let mut out = vec![0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];
    push_chunk(&mut out, b"IHDR", &[0, 0, 0, 1, 0, 0, 0, 1, 8, 0, 0, 0, 0]);
    push_chunk(&mut out, b"IDAT", &[0x78, 0x01, 0x01, 0x00, 0x00, 0xFF, 0xFF, 0x03, 0x00, 0x0A]);
    push_chunk(&mut out, b"IEND", &[]);
    out
}

fn f5_dir_digest(root: &Path) -> String {
    let mut entries: Vec<String> = Vec::new();
    if let Ok(rd) = std::fs::read_dir(root) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            let digest = if e.path().is_dir() {
                f5_dir_digest(&e.path())
            } else {
                sha_hex(&std::fs::read(e.path()).unwrap_or_default())
            };
            entries.push(format!("{name}:{digest}"));
        }
    }
    entries.sort();
    sha_hex(entries.join("|").as_bytes())
}

fn f5_expect_err<T>(got: Result<T, VlimoError>, expected: VlimoError) -> Result<(), P3Fail> {
    match got {
        Err(e) if e == expected => Ok(()),
        _ => Err(P3Fail::Validate),
    }
}

fn f5_import_bad(
    c: &mut Contract, samples: &Path, name: &str, bytes: &[u8], kind_hint: Option<vibeloom_asset::AssetKind>,
) -> Result<(), P3Fail> {
    use vibeloom_contract::{AssetApi, AssetImportRequest};
    let p = samples.join(name);
    std::fs::write(&p, bytes)?;
    let got = c.asset_import(&AssetImportRequest { file: p.clone(), kind_hint });
    f5_expect_err(got, VlimoError::SchemaInvalid)
}

fn run_f5_asset_bundle(pretty: bool) -> ! {
    let tmp = std::env::temp_dir().join(format!("vloom_verify_f5_{}_asset_bundle", std::process::id()));
    let samples = std::env::temp_dir().join(format!("vloom_verify_f5_{}_samples", std::process::id()));
    let neg = std::env::temp_dir().join(format!("vloom_verify_f5_{}_neg", std::process::id()));
    let v3 = std::env::temp_dir().join(format!("vloom_verify_f5_{}_v3", std::process::id()));
    let v5 = std::env::temp_dir().join(format!("vloom_verify_f5_{}_v5", std::process::id()));
    for p in [&tmp, &samples, &neg, &v3, &v5] {
        let _ = std::fs::remove_dir_all(p);
    }
    let outcome = f5_asset_bundle(&tmp, &samples, &neg, &v3, &v5);
    for p in [&tmp, &samples, &neg, &v3, &v5] {
        let _ = std::fs::remove_dir_all(p);
    }
    match outcome {
        Ok(data) => succeed("REPLAY_MATCH", data, pretty),
        Err(P3Fail::Hash { expected, actual }) => fail_data(
            "HASH_MISMATCH",
            "f5-asset-bundle hash diverged",
            json!({ "scenario": "f5-asset-bundle", "passed": false, "expected": expected, "actual": actual }),
            6,
            pretty,
        ),
        Err(P3Fail::Validate) => fail_data(
            "VALIDATE_FAIL",
            "f5-asset-bundle assertion failed",
            json!({ "scenario": "f5-asset-bundle", "passed": false }),
            4,
            pretty,
        ),
        Err(P3Fail::Err(e)) => fail_error(e, pretty),
    }
}

fn f5_asset_bundle(
    tmp: &Path, samples: &Path, neg: &Path, v3: &Path, v5: &Path,
) -> Result<Value, P3Fail> {
    use vibeloom_contract::{AssetApi, AssetImportRequest, BundleApi,
        replay_bundle_bytes, verify_bundle_bytes};
    use vibeloom_asset::{AssetKind, AssetStore};
    use crate::commands::frame::write_export_bytes;

    // ① 空 v4 世界 → GH-F5-00
    let mut c = Contract::init_with_schema_version(tmp, 0, 4)?;
    let h00 = c.world.hash().to_hex();
    if h00 != GH_F5_00 {
        return Err(f4_fail_hash(GH_F5_00, &h00));
    }

    // ② 内联冻结样例资产字节，写到 tmp 外目录
    std::fs::create_dir_all(samples)?;
    let gltf_path = samples.join("f5_sample.gltf");
    let obj_path = samples.join("f5_sample.obj");
    let png_path = samples.join("f5_sample.png");
    std::fs::write(&gltf_path, SAMPLE_GLTF.as_bytes())?;
    std::fs::write(&obj_path, SAMPLE_OBJ.as_bytes())?;
    let png_bytes = f5_sample_png();
    if png_bytes.len() != 67 {
        return Err(P3Fail::Validate);
    }
    std::fs::write(&png_path, &png_bytes)?;

    // ③ 三次 asset_import（gltf → obj → png），均 PENDING
    for p in [&gltf_path, &obj_path, &png_path] {
        let r = c.asset_import(&AssetImportRequest { file: p.clone(), kind_hint: None })?;
        if r.deduped || r.status != "PENDING" {
            return Err(P3Fail::Validate);
        }
    }
    // ⑨ 存在 pending 时 bundle export → VALIDATE_FAIL
    f5_expect_err(c.bundle_export(), VlimoError::ValidateFail)?;

    // ⑤ step 1 → GH-F5-01；账本 3 项
    let h01 = c.step(LeU32::new(1))?.final_hash.to_hex();
    if h01 != GH_F5_01 {
        return Err(f4_fail_hash(GH_F5_01, &h01));
    }
    let ledger = c.asset_ledger()?;
    if ledger.asset_count != 3 {
        return Err(P3Fail::Validate);
    }

    // ④ 去重导入 gltf（已应用后）→ deduped=true、无新命令、hash 不变
    let dedup = c.asset_import(&AssetImportRequest { file: gltf_path.clone(), kind_hint: None })?;
    if !dedup.deduped || dedup.status != "APPLIED" || dedup.asset_id != "n1"
        || dedup.cmd_id.is_some() || dedup.world_hash != GH_F5_01
    {
        return Err(P3Fail::Validate);
    }

    // ⑥ asset_ledger / asset_manifest（两次字节相同，哈希 == GH-F5-02）
    let m1 = c.asset_manifest()?;
    let m2 = c.asset_manifest()?;
    if m1.json != m2.json || m1.manifest.manifest_hash != GH_F5_02 {
        return Err(f4_fail_hash(GH_F5_02, &m1.manifest.manifest_hash));
    }
    let m_file = std::fs::read(samples.join("m.json")).unwrap_or_default();
    if m_file.is_empty() {
        // 首次落盘仅用于零写断言基线，不作为命令产物
        std::fs::write(samples.join("m.json"), vibeloom_asset::manifest_file_bytes(&m1.manifest)?)?;
    }
    let m_manifest_json = format!("{}\n", m1.json);
    if m_manifest_json.contains("render_settings") || m_manifest_json.contains("\"path\"") {
        return Err(P3Fail::Validate);
    }

    // ⑦ bundle export（两次字节相同，哈希 == GH-F5-03）
    let b1 = c.bundle_export()?;
    let b2 = c.bundle_export()?;
    if b1.json != b2.json || b1.bundle_hash != GH_F5_03 {
        return Err(f4_fail_hash(GH_F5_03, &b1.bundle_hash));
    }
    let bundle_path = samples.join("bundle.json");
    write_export_bytes(&bundle_path, b1.json.as_bytes())?;

    // ⑧ bundle_verify / ⑨ bundle_replay
    let rep = verify_bundle_bytes(b1.json.as_bytes()).map_err(|_| P3Fail::Validate)?;
    if !rep.verified || !rep.checks.all_true() || rep.bundle_hash != GH_F5_03 {
        return Err(f4_fail_hash(GH_F5_03, &rep.bundle_hash));
    }
    let r1 = replay_bundle_bytes(b1.json.as_bytes(), None).map_err(|_| P3Fail::Validate)?;
    let expect = LogicalHash::from_hex(GH_F5_01)?;
    let r2 = replay_bundle_bytes(b1.json.as_bytes(), Some(&expect)).map_err(|_| P3Fail::Validate)?;
    if r1.rebuilt_hash != GH_F5_04 || r2.rebuilt_hash != GH_F5_04
        || !r1.matched || !r2.matched || GH_F5_04 != GH_F5_01
    {
        return Err(f4_fail_hash(GH_F5_04, &r1.rebuilt_hash));
    }

    // ⑩ 零写断言（V-F5-06..09 前后的 7 项基线 + assets/ 目录 + bundle 文件 sha）
    let baseline = capture_baseline_f4(tmp, &c);
    let assets_digest = f5_dir_digest(&tmp.join(".vibeloom/assets"));
    let bundle_sha = sha_hex(b1.json.as_bytes());
    let _ = c.asset_ledger()?;
    let _ = c.asset_manifest()?;
    let _ = c.bundle_export()?;
    let _ = verify_bundle_bytes(b1.json.as_bytes());
    let _ = replay_bundle_bytes(b1.json.as_bytes(), Some(&expect));
    if capture_baseline_f4(tmp, &c) != baseline
        || f5_dir_digest(&tmp.join(".vibeloom/assets")) != assets_digest
        || sha_hex(&std::fs::read(&bundle_path)?) != bundle_sha
    {
        return Err(P3Fail::Validate);
    }
    let baseline_desc = baseline_desc_f4(&baseline);

    // ⑪ 16 个负例（全部零副作用）

    // ① glTF 外部 uri
    f5_import_bad(&mut c, samples, "bad_uri.gltf", br#"{"asset":{"version":"2.0"},"buffers":[{"uri":"external.bin"}]}"#, None)?;
    // ② asset.version = "1.0"
    f5_import_bad(&mut c, samples, "bad_ver.gltf", br#"{"asset":{"version":"1.0"}}"#, None)?;
    // ③ .glb（二进制体 + --kind gltf）
    f5_import_bad(&mut c, samples, "bad.glb", b"glTF\x02\x00\x00\x00\x00\x00\x00\x00", Some(AssetKind::Gltf))?;
    // ④ OBJ 含 0x80
    f5_import_bad(&mut c, samples, "bad.obj", b"v 0 0 0\n\x80\n", None)?;
    // ⑤ PNG CRC 篡改
    let mut bad_png = png_bytes.clone();
    let crc_pos = bad_png.len() - 32 - 4; // 篡改 IDAT chunk CRC 区域附近（IEND CRC 前一字节）
    bad_png[crc_pos] ^= 0xFF;
    f5_import_bad(&mut c, samples, "bad_crc.png", &bad_png, None)?;
    // ⑥ PNG 截断 / IEND 后尾随字节
    f5_import_bad(&mut c, samples, "trunc.png", &png_bytes[..png_bytes.len() - 1], None)?;
    let mut tail_png = png_bytes.clone();
    tail_png.push(0x00);
    f5_import_bad(&mut c, samples, "tail.png", &tail_png, None)?;
    // ⑦ 单资产 > 8 MiB
    let big_path = samples.join("big.gltf");
    let big = vec![b' '; 8_388_609usize];
    std::fs::write(&big_path, &big)?;
    f5_expect_err(c.asset_import(&AssetImportRequest { file: big_path.clone(), kind_hint: None }), VlimoError::BudgetExceeded)?;
    std::fs::remove_file(&big_path)?;
    // ⑧ PNG chunks > 4096
    let mut many = vec![0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];
    fn push_chunk(out: &mut Vec<u8>, ctype: &[u8; 4], data: &[u8]) {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        out.extend_from_slice(ctype);
        out.extend_from_slice(data);
        let mut ci = Vec::with_capacity(4 + data.len());
        ci.extend_from_slice(ctype);
        ci.extend_from_slice(data);
        out.extend_from_slice(&vibeloom_asset::png::crc32(&ci).to_be_bytes());
    }
    push_chunk(&mut many, b"IHDR", &[0, 0, 0, 1, 0, 0, 0, 1, 8, 0, 0, 0, 0]);
    for _ in 0..4095 { push_chunk(&mut many, b"tEXt", &[]); }
    push_chunk(&mut many, b"IDAT", &[0x78, 0x01, 0x01, 0x00, 0x00, 0xFF, 0xFF, 0x03, 0x00, 0x0A]);
    push_chunk(&mut many, b"IEND", &[]);
    let many_path = samples.join("many.png");
    std::fs::write(&many_path, &many)?;
    f5_expect_err(c.asset_import(&AssetImportRequest { file: many_path.clone(), kind_hint: None }), VlimoError::BudgetExceeded)?;
    std::fs::remove_file(&many_path)?;
    // ⑩ --out 落 .vibeloom/
    f5_expect_err(crate::commands::frame::guard_out_path(tmp, &tmp.join(".vibeloom/x.json")), VlimoError::ParamType)?;
    // ⑯ init --schema-version 5 → ERR_SCHEMA_INVALID 且不建目录
    f5_expect_err(Contract::init_with_schema_version(v5, 0, 6), VlimoError::SchemaInvalid)?; // C-11
    if v5.join(".vibeloom").exists() {
        return Err(P3Fail::Validate);
    }
    // ⑮ 世界 sv=3 提交 Asset → ERR_SCHEMA_VERSION_UNSUPPORTED
    let mut c3 = Contract::init_with_schema_version(v3, 0, 3)?;
    let sha3: [u8; 32] = <sha2::Sha256 as sha2::Digest>::digest(SAMPLE_GLTF.as_bytes()).into();
    let payload = CommandPayload::NodeAdd {
        kind: NodeType::Asset,
        params: vibeloom_asset::asset_params(AssetKind::Gltf, sha3, SAMPLE_GLTF.len() as i64)?,
    };
    let cmd3 = txn::make_command(CmdId::new(""), payload, c3.world.tick, 10);
    f5_expect_err(c3.submit(cmd3), VlimoError::SchemaVersionUnsupported)?;

    // ⑪⑫ blob 删除 / 篡改（在独立副本 neg 上，不污染主世界）
    let neg_store = vibeloom_world::SnapshotStore::new(neg);
    std::fs::create_dir_all(neg_store.vibeloom_dir())?;
    std::fs::copy(tmp.join(".vibeloom/world.bin"), neg_store.world_bin())?;
    std::fs::copy(tmp.join(".vibeloom/events.log"), neg_store.events_log())?;
    let neg_assets = AssetStore::from_store(&neg_store).assets_dir();
    std::fs::create_dir_all(&neg_assets)?;
    for e in std::fs::read_dir(tmp.join(".vibeloom/assets"))?.flatten() {
        std::fs::copy(e.path(), neg_assets.join(e.file_name()))?;
    }
    let c_neg = Contract::open(neg, 0, None, None)?;
    let first_blob = std::fs::read_dir(&neg_assets)?.flatten().next().ok_or(P3Fail::Validate)?.path();
    let saved_blob = std::fs::read(&first_blob)?;
    std::fs::remove_file(&first_blob)?;
    f5_expect_err(c_neg.asset_manifest(), VlimoError::RestoreFail)?;
    f5_expect_err(c_neg.bundle_export(), VlimoError::RestoreFail)?;
    std::fs::write(&first_blob, &saved_blob)?;
    let mut tampered = saved_blob.clone();
    tampered[0] ^= 0xFF;
    std::fs::write(&first_blob, &tampered)?;
    f5_expect_err(c_neg.asset_manifest(), VlimoError::HashMismatch)?;
    let locator = vibeloom_contract::asset::manifest_for(
        &c_neg.world, &AssetStore::from_store(&c_neg.store)
    ).err().and_then(|f| f.failed);
    if locator.as_deref().map(|s| s.starts_with("blob:0x")) != Some(true) {
        return Err(P3Fail::Validate);
    }
    std::fs::write(&first_blob, &saved_blob)?;

    // ⑬ 事件链断（改 events[1].chain_hash）→ HASH_MISMATCH / event_chain
    // 逐字节替换（保持 canonical 键序与长度）；末条 chain_hash 同时出现在 events[1] 与 event_chain_head
    let head: String = serde_json::from_slice::<serde_json::Value>(b1.json.as_bytes())
        .ok()
        .and_then(|v| v["event_chain_head"].as_str().map(|s| s.to_string()))
        .ok_or(P3Fail::Validate)?;
    let broken_bytes = b1.json.replace(&head, &format!("0x{}", "11".repeat(32)));
    if broken_bytes.len() != b1.json.len() {
        return Err(P3Fail::Validate);
    }
    match verify_bundle_bytes(broken_bytes.as_bytes()) {
        Err(f) if f.failed == Some("event_chain") => {}
        other => return Err(f4_fail_hash("event_chain", &format!("{other:?}"))),
    }
    // ⑭ --expect 错值 → HASH_MISMATCH (data={rebuilt_hash, expected})
    let wrong = LogicalHash::from_hex(&format!("0x{}", "22".repeat(32)))?;
    match replay_bundle_bytes(b1.json.as_bytes(), Some(&wrong)) {
        Err(f) if f.rebuilt_hash == Some(GH_F5_01.to_string())
            && f.expected == Some(wrong.to_hex()) => {}
        other => return Err(f4_fail_hash("expect mismatch", &format!("{other:?}"))),
    }

    // ⑫ 主世界基线零变化
    if capture_baseline_f4(tmp, &c) != baseline {
        return Err(P3Fail::Validate);
    }

    Ok(json!({
        "scenario": "f5-asset-bundle",
        "passed": true,
        "expected": GH_F5_03,
        "actual": b1.bundle_hash,
        "gh_f5_00": GH_F5_00,
        "gh_f5_01": GH_F5_01,
        "gh_f5_02": GH_F5_02,
        "gh_f5_03": GH_F5_03,
        "gh_f5_04": GH_F5_04,
        "manifest_hash": m1.manifest.manifest_hash,
        "rebuilt_hash": r1.rebuilt_hash,
        "baseline": baseline_desc,
    }))
}

// ---------------------------------------------------------------------------
// F6 场景图与几何（docs/82 §11.3 / docs/84 §7.5）：自包含临时世界（不读写 --world），
// 覆盖 6 节点提交→link→scene describe/mesh→派生哈希→零写断言→负例矩阵；结束清理临时目录。
// ---------------------------------------------------------------------------
fn run_f6_scene_geometry(pretty: bool) -> ! {
    let tmp = std::env::temp_dir().join(format!("vloom_verify_f6_{}_scene_geometry", std::process::id()));
    let samples = std::env::temp_dir().join(format!("vloom_verify_f6_{}_samples", std::process::id()));
    for p in [&tmp, &samples] {
        let _ = std::fs::remove_dir_all(p);
    }
    let outcome = f6_scene_geometry(&tmp, &samples);
    for p in [&tmp, &samples] {
        let _ = std::fs::remove_dir_all(p);
    }
    match outcome {
        Ok(data) => succeed("REPLAY_MATCH", data, pretty),
        Err(P3Fail::Hash { expected, actual }) => fail_data(
            "HASH_MISMATCH",
            "f6-scene-geometry hash diverged",
            json!({ "scenario": "f6-scene-geometry", "passed": false, "expected": expected, "actual": actual }),
            6,
            pretty,
        ),
        Err(P3Fail::Validate) => fail_data(
            "VALIDATE_FAIL",
            "f6-scene-geometry assertion failed",
            json!({ "scenario": "f6-scene-geometry", "passed": false }),
            4,
            pretty,
        ),
        Err(P3Fail::Err(e)) => fail_error(e, pretty),
    }
}

fn err_eq<T>(r: Result<T, VlimoError>, expected: VlimoError) -> bool {
    matches!(r, Err(e) if e == expected)
}

fn f6_scene_geometry(tmp: &Path, samples: &Path) -> Result<Value, P3Fail> {
    use crate::commands::frame::{guard_out_path, write_export_file};
    use sha2::{Digest, Sha256};
    use vibeloom_contract::{AssetApi, AssetImportRequest, SceneApi};
    use vibeloom_scene::{
        canonical_json_line, hash_mismatch_locator, project_scene_graph, MAX_SCENE_GRAPH_JSON_BYTES,
        SCENE_GRAPH_DOMAIN_SEP_LEN,
    };
    use vibeloom_asset::AssetStore;

    // ① 空 v5 世界 → GH-F6-00
    let mut c = Contract::init_with_schema_version(tmp, 0, 5)?;
    if c.world.hash().to_hex() != GH_F6_00 {
        return Err(f4_fail_hash(GH_F6_00, &c.world.hash().to_hex()));
    }

    // ② 自包含样例资产字节（内联，不读写 --world）
    std::fs::create_dir_all(samples)?;
    let gltf_path = samples.join("f6_sample.gltf");
    let png_path = samples.join("f6_sample.png");
    std::fs::write(&gltf_path, SAMPLE_GLTF.as_bytes())?;
    std::fs::write(&png_path, f5_sample_png())?;
    let gltf_sha = Sha256::digest(SAMPLE_GLTF.as_bytes());
    let png_sha = Sha256::digest(f5_sample_png());
    let h_of = |d: &[u8; 32]| -> [i64; 4] {
        let mut h = [0i64; 4];
        for i in 0..4 {
            h[i] = i64::from_be_bytes(d[8 * i..8 * i + 8].try_into().unwrap());
        }
        h
    };
    let gh = h_of(&gltf_sha.into());
    let ph = h_of(&png_sha.into());

    // ③ 2 资产导入 + 7 节点提交（均 PENDING）
    for p in [&gltf_path, &png_path] {
        let r = c.asset_import(&AssetImportRequest { file: p.clone(), kind_hint: None })?;
        if r.deduped || r.status != "PENDING" {
            return Err(P3Fail::Validate);
        }
    }
    let adds: Vec<CommandPayload> = vec![
        CommandPayload::NodeAdd { kind: NodeType::Box, params: params_of(&[("x", 0), ("y", 0), ("z", 0), ("sx", 1000), ("sy", 1000), ("sz", 1000)]) },
        CommandPayload::NodeAdd { kind: NodeType::Shape2D, params: params_of(&[("h", 500), ("kind", 0), ("w", 1000), ("x", 0), ("y", 0)]) },
        CommandPayload::NodeAdd { kind: NodeType::Extrude, params: params_of(&[("bevel", 50), ("depth", 200)]) },
        CommandPayload::NodeAdd { kind: NodeType::Mesh, params: params_of(&[
            ("av", 1), ("h0", gh[0]), ("h1", gh[1]), ("h2", gh[2]), ("h3", gh[3]),
            ("kind", 0), ("len", 396), ("src", 0),
        ]) },
        CommandPayload::NodeAdd { kind: NodeType::Transform, params: params_of(&[
            ("rx", 0), ("ry", 0), ("rz", 90000), ("sx", 1000), ("sy", 1000), ("sz", 1000),
            ("tx", 100), ("ty", 200), ("tz", 0),
        ]) },
        CommandPayload::NodeAdd { kind: NodeType::Material, params: params_of(&[
            ("a", 255), ("av", 1), ("b", 128), ("g", 0),
            ("h0", ph[0]), ("h1", ph[1]), ("h2", ph[2]), ("h3", ph[3]),
            ("kind", 2), ("len", 67), ("metallic", 500), ("r", 255), ("roughness", 750), ("tex", 1),
        ]) },
        CommandPayload::NodeAdd { kind: NodeType::UV, params: params_of(&[("ot", 0), ("ou", 0), ("us", 2000), ("ut", 2000)]) },
    ];
    for p in adds {
        submit_payload(&mut c, p)?;
    }
    // 内核要求 Link 两端已应用：先 step 1 应用 9 节点，再提交 Link，再 step 1 应用边（tick=2）
    let _ = step_one(&mut c)?;
    submit_payload(&mut c, CommandPayload::Link {
        from_node: NodeId::new("n4"), from_port: CanonStr::new("out"),
        to_node: NodeId::new("n5"), to_port: CanonStr::new("contour"),
    })?;
    let h01 = step_one(&mut c)?;
    if h01.to_hex() != GH_F6_01 {
        return Err(f4_fail_hash(GH_F6_01, &h01.to_hex()));
    }

    // ④ 只读投影与 scene_graph_hash
    let sg = c.project_scene_graph()?;
    if sg.scene_graph_hash != GH_F6_02 || sg.source_hash != GH_F6_01 {
        return Err(f4_fail_hash(GH_F6_02, &sg.scene_graph_hash));
    }
    if sg.nodes.len() != 6 || sg.derived_meshes.len() != 3 {
        return Err(P3Fail::Validate);
    }
    for k in ["shape2d", "mesh", "transform", "material", "uv", "extrude"] {
        if !sg.nodes.iter().any(|n| n.kind == k) {
            return Err(P3Fail::Validate);
        }
    }
    let j1 = c.scene_graph_json()?;
    let j2 = c.scene_graph_json()?;
    if j1 != j2 || j1 != canonical_json_line(&sg)? || !j1.ends_with('\n') || j1.matches('\n').count() != 1 {
        return Err(P3Fail::Validate);
    }
    if j1.contains("render_settings") || j1.contains(".0,") || j1.contains("NaN") || j1.contains("Infinity") {
        return Err(P3Fail::Validate);
    }
    if SCENE_GRAPH_DOMAIN_SEP_LEN != 23 || MAX_SCENE_GRAPH_JSON_BYTES != 8_388_608 {
        return Err(P3Fail::Validate);
    }
    // 预映像不含 render_hints（FZ-83-04）
    let pre = vibeloom_scene::SceneGraphPreimage::from_description(&sg);
    if serde_json::to_string(&pre).map_err(|_| P3Fail::Validate)?.contains("render_hints") {
        return Err(P3Fail::Validate);
    }

    // ⑤ 零写基线 + scene_meshes + 派生哈希 + --out 原子写
    let baseline = capture_baseline(tmp, &c);
    let meshes = c.scene_meshes(None)?;
    if meshes.mesh_count != 3 || meshes.scene_graph_hash != GH_F6_02 {
        return Err(P3Fail::Validate);
    }
    let box_hash = meshes.meshes.iter().find(|m| m.node_id == "n3").map(|m| m.derived_hash.as_str()).unwrap_or("");
    let ext_hash = meshes.meshes.iter().find(|m| m.node_id == "n5").map(|m| m.derived_hash.as_str()).unwrap_or("");
    if box_hash != GH_F6_03 {
        return Err(f4_fail_hash(GH_F6_03, box_hash));
    }
    if ext_hash != GH_F6_04 {
        return Err(f4_fail_hash(GH_F6_04, ext_hash));
    }
    let only_box = c.scene_meshes(Some(&NodeId::new("n3")))?;
    let only_ext = c.scene_meshes(Some(&NodeId::new("n5")))?;
    if only_box.mesh_count != 1 || only_box.meshes[0].derived_hash != GH_F6_03
        || only_ext.mesh_count != 1 || only_ext.meshes[0].derived_hash != GH_F6_04
    {
        return Err(P3Fail::Validate);
    }
    let out_path = samples.join("describe.scene.json");
    guard_out_path(tmp, &out_path)?;
    write_export_file(&out_path, &j1)?;
    let out_bytes = std::fs::read(&out_path)?;
    let h05 = "0x".to_string() + &Sha256::digest(&out_bytes).iter().map(|b| format!("{b:02x}")).collect::<String>();
    if h05 != GH_F6_05 {
        return Err(f4_fail_hash(GH_F6_05, &h05));
    }
    // ⑥ 只读断言：前后 7 项基线逐项不变
    if capture_baseline(tmp, &c) != baseline {
        return Err(P3Fail::Validate);
    }

    // ⑦ 负例矩阵（全部零副作用，逐项归码）
    let bad6 = samples.join("bad6");
    if Contract::init_with_schema_version(&bad6, 0, 6).is_ok() || bad6.join(".vibeloom").exists() {
        return Err(P3Fail::Validate);
    }
    let sv4 = samples.join("sv4");
    let mut c4 = Contract::init_with_schema_version(&sv4, 0, 4)?;
    let b4 = c4.world.hash();
    if submit_payload(&mut c4, CommandPayload::NodeAdd {
        kind: NodeType::Shape2D,
        params: params_of(&[("h", 500), ("kind", 0), ("w", 1000), ("x", 0), ("y", 0)]),
    }) != Err(VlimoError::SchemaVersionUnsupported) || c4.world.hash() != b4 {
        return Err(P3Fail::Validate);
    }
    // 6 类节点缺键/多键/越界/点键不连续
    for bad in [
        (NodeType::Shape2D, params_of(&[("kind", 4)])),
        (NodeType::Shape2D, params_of(&[("kind", 0), ("h", 1), ("w", 1), ("x", 0), ("y", 0), ("extra", 0)])),
        (NodeType::Shape2D, params_of(&[("kind", 2), ("n", 3), ("p0000x", 0), ("p0000y", 0), ("p0002x", 0), ("p0002y", 0)])),
        (NodeType::Mesh, params_of(&[("src", 2)])),
        (NodeType::Transform, params_of(&[("rx", 0), ("ry", 0), ("rz", 0), ("sx", 0), ("sy", 1), ("sz", 1), ("tx", 0), ("ty", 0), ("tz", 0)])),
        (NodeType::Material, params_of(&[("r", 255), ("g", 0), ("b", 0), ("a", 255), ("metallic", 0), ("roughness", 0), ("tex", 2)])),
        (NodeType::UV, params_of(&[("us", 0), ("ut", 1), ("ou", 0), ("ot", 0)])),
        (NodeType::Extrude, params_of(&[("bevel", 0)])),
    ] {
        if NodeType::validate_params(bad.0, &bad.1) != Err(VlimoError::ParamType) {
            return Err(P3Fail::Validate);
        }
    }
    if NodeType::validate_params(NodeType::Shape2D, &params_of(&[("kind", 2), ("n", 4097)])) != Err(VlimoError::BudgetExceeded) {
        return Err(P3Fail::Validate);
    }
    // Extrude.contour 缺失 / bevel>=depth / 悬空 / 成环 / blob 缺失 / 篡改 / mesh --node 负例
    let neg = samples.join("neg");
    let mut cn = Contract::init_with_schema_version(&neg, 0, 5)?;
    let no_contour = vec![
        CommandPayload::NodeAdd { kind: NodeType::Extrude, params: params_of(&[("bevel", 50), ("depth", 200)]) },
    ];
    for p in no_contour {
        submit_payload(&mut cn, p)?;
    }
    let _ = step_one(&mut cn)?;
    if !err_eq(cn.project_scene_graph(), VlimoError::ParamType) {
        return Err(P3Fail::Validate);
    }
    // Transform 自环 → ERR_CYCLE_DETECTED
    let cyc = samples.join("cyc");
    let mut cc = Contract::init_with_schema_version(&cyc, 0, 5)?;
    let trs = params_of(&[("rx", 0), ("ry", 0), ("rz", 0), ("sx", 1000), ("sy", 1000), ("sz", 1000), ("tx", 0), ("ty", 0), ("tz", 0)]);
    submit_payload(&mut cc, CommandPayload::NodeAdd { kind: NodeType::Transform, params: trs.clone() })?;
    submit_payload(&mut cc, CommandPayload::NodeAdd { kind: NodeType::Transform, params: trs })?;
    let _ = step_one(&mut cc)?;
    submit_payload(&mut cc, CommandPayload::Link {
        from_node: NodeId::new("n1"), from_port: CanonStr::new("out"),
        to_node: NodeId::new("n2"), to_port: CanonStr::new("input"),
    })?;
    if submit_payload(&mut cc, CommandPayload::Link {
        from_node: NodeId::new("n2"), from_port: CanonStr::new("out"),
        to_node: NodeId::new("n1"), to_port: CanonStr::new("input"),
    }) != Err(VlimoError::CycleDetected) {
        return Err(P3Fail::Validate);
    }
    // bevel >= depth → EVAL_ERROR
    let deg = samples.join("deg");
    let mut cd = Contract::init_with_schema_version(&deg, 0, 5)?;
    submit_payload(&mut cd, CommandPayload::NodeAdd {
        kind: NodeType::Shape2D, params: params_of(&[("h", 500), ("kind", 0), ("w", 1000), ("x", 0), ("y", 0)]),
    })?;
    submit_payload(&mut cd, CommandPayload::NodeAdd {
        kind: NodeType::Extrude, params: params_of(&[("bevel", 200), ("depth", 200)]),
    })?;
    let _ = step_one(&mut cd)?;
    submit_payload(&mut cd, CommandPayload::Link {
        from_node: NodeId::new("n1"), from_port: CanonStr::new("out"),
        to_node: NodeId::new("n2"), to_port: CanonStr::new("contour"),
    })?;
    let _ = step_one(&mut cd)?;
    if !err_eq(cd.project_scene_graph(), VlimoError::EvalError) {
        return Err(P3Fail::Validate);
    }
    // mesh --node 负例
    if !err_eq(c.scene_meshes(Some(&NodeId::new("n999"))), VlimoError::NodeNotFound)
        || !err_eq(c.scene_meshes(Some(&NodeId::new("n4"))), VlimoError::ParamType)
    {
        return Err(P3Fail::Validate);
    }
    // --out 路径守卫
    if guard_out_path(tmp, &tmp.join(".vibeloom").join("x.json")) != Err(VlimoError::ParamType)
        || guard_out_path(tmp, Path::new("")) != Err(VlimoError::ParamType)
    {
        return Err(P3Fail::Validate);
    }
    // 写失败注入（父目录不存在）→ PERSIST_FAIL 且无 .tmp 残留
    let bad_out = samples.join("missing_dir").join("out.json");
    if write_export_file(&bad_out, "{}") != Err(VlimoError::PersistFail) {
        return Err(P3Fail::Validate);
    }
    for e in std::fs::read_dir(samples.join("missing_dir")).ok().into_iter().flatten() {
        if e.ok().map(|d| d.path().to_string_lossy().contains(".tmp-")).unwrap_or(false) {
            return Err(P3Fail::Validate);
        }
    }
    // blob 缺失 → RESTORE_FAIL；blob 篡改 → HASH_MISMATCH（带 data.failed locator）
    let blob_dir = samples.join("blobneg");
    let mut cb = Contract::init_with_schema_version(&blob_dir, 0, 5)?;
    cb.asset_import(&AssetImportRequest { file: gltf_path.clone(), kind_hint: None })?;
    let _ = step_one(&mut cb)?;
    submit_payload(&mut cb, CommandPayload::NodeAdd { kind: NodeType::Mesh, params: params_of(&[
        ("av", 1), ("h0", gh[0]), ("h1", gh[1]), ("h2", gh[2]), ("h3", gh[3]),
        ("kind", 0), ("len", 396), ("src", 0),
    ]) })?;
    let _ = step_one(&mut cb)?;
    let store = AssetStore::from_store(&cb.store);
    let blob = store.blob_path(&gltf_sha.into());
    let original = std::fs::read(&blob)?;
    std::fs::remove_file(&blob)?;
    if !err_eq(project_scene_graph(&cb.world, &store), VlimoError::RestoreFail) {
        return Err(P3Fail::Validate);
    }
    std::fs::write(&blob, b"tampered")?;
    if !err_eq(project_scene_graph(&cb.world, &store), VlimoError::HashMismatch)
        || hash_mismatch_locator(&cb.world, &store).is_empty()
    {
        return Err(P3Fail::Validate);
    }
    std::fs::write(&blob, &original)?;

    Ok(json!({
        "scenario": "f6-scene-geometry",
        "passed": true,
        "expected": GH_F6_02,
        "actual": sg.scene_graph_hash,
        "gh_f6_00": GH_F6_00,
        "gh_f6_01": GH_F6_01,
        "gh_f6_02": GH_F6_02,
        "gh_f6_03": GH_F6_03,
        "gh_f6_04": GH_F6_04,
        "gh_f6_05": GH_F6_05,
        "baseline": baseline_desc(&baseline),
    }))
}
