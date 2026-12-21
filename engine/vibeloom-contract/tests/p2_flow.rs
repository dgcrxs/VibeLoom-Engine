//! P2 全流程（S-P2-01 / T-P2-14）契约级回归：逐步断言 GH-P2-01~04、
//! 7 条 PASS、改高后 FAIL 精确集合、restore 后哈希复原与重演一致（DH-01）。
use std::collections::BTreeMap;
use vibeloom_contract::{
    CommandApi, Contract, SemanticApi, SnapshotApi, ValidationApi, Validator, RULES_P2, RULES_V01,
};
use vibeloom_world::{
    txn, CanonStr, CmdId, Command, CommandPayload, LeI64, LeU32, LogicalHash, NodeId, NodeType,
    ValidateResult, VlimoError,
};

const GH_02: &str = "0x19e525c1f2bcf1df50ab4a4af40180b0609e97465215af2a38b46bda77a3b984";
const GH_P2_01: &str = "0x8d95600ec253bd7f4b4baaae3bbdf951346039b8346a0cd3f2713730e0393e06";
const GH_P2_02: &str = "0x8b4bb1f3fbb87636b6e69e91293728242fd0daefc05806b852d942709c71ea56";
const GH_P2_03: &str = "0x291427c9dbcbc20b460a6418163b687c979d8f7cab55818be11407574164d15c";
const GH_P2_04: &str = "0x482a5bd880700dff6825d9d2399b29cda342a9155cde7b57f3a8df21568a78b5";

fn params(pairs: &[(&str, i64)]) -> BTreeMap<CanonStr, LeI64> {
    pairs.iter().map(|(k, v)| (CanonStr::new(k), LeI64::new(*v))).collect()
}

fn submit(c: &mut Contract, payload: CommandPayload) -> Result<(), VlimoError> {
    let kind = Command::kind_of(&payload);
    let cost = Command::base_cost(kind, &payload);
    let cmd = txn::make_command(CmdId::new(""), payload, c.world.tick, cost);
    c.submit(cmd)?;
    Ok(())
}

fn step1(c: &mut Contract) -> LogicalHash {
    let r = c.step(LeU32::new(1)).expect("step 1 tick");
    *r.per_tick_hash.last().expect("per_tick_hash non-empty")
}

fn tmp(name: &str) -> std::path::PathBuf {
    let p = std::env::temp_dir().join(format!("vloom_p2flow_{}_{}", name, std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    p
}

#[test]
fn s_p2_01_full_flow() {
    let root = tmp("main");
    // P2 黄金值以显式 sv=2 复现（docs/52 §八：init 默认已升 3）
    let mut c = Contract::init_with_schema_version(&root, 0, 2).unwrap();
    assert_eq!(c.world.schema_version.value(), 2, "P2 场景固定 sv=2");
    assert_eq!(c.world.hash().to_hex(), GH_02);

    for p in [
        CommandPayload::NodeAdd {
            kind: NodeType::Box,
            params: params(&[("x", 0), ("y", 0), ("z", 0), ("sx", 1000), ("sy", 1000), ("sz", 200)]),
        },
        CommandPayload::NodeAdd {
            kind: NodeType::Box,
            params: params(&[("x", 1000), ("y", 0), ("z", 0), ("sx", 1000), ("sy", 1000), ("sz", 400)]),
        },
        CommandPayload::NodeAdd {
            kind: NodeType::Actor,
            params: params(&[("radius", 200), ("height", 800), ("x", 500), ("y", 500), ("z", 200)]),
        },
        CommandPayload::NodeAdd {
            kind: NodeType::MoveRule,
            params: params(&[("dx", 500), ("dy", 0), ("step_max", 300), ("fall_dz", 100)]),
        },
        CommandPayload::NodeAdd {
            kind: NodeType::Goal,
            params: params(&[
                ("x", 1200), ("y", 300), ("z", 400), ("sx", 600), ("sy", 400), ("sz", 100), ("horizon", 3),
            ]),
        },
    ] {
        submit(&mut c, p).unwrap();
    }

    // ② tick=1：5 条 add 应用，规则未绑定不移动
    assert_eq!(step1(&mut c).to_hex(), GH_P2_01);
    let st = c.actor_state(&NodeId::new("n3")).unwrap();
    assert_eq!((st.x, st.y, st.z), (500, 500, 200));
    assert!(st.grounded);
    assert_eq!(st.support_box, Some(NodeId::new("n1")));

    // ③④ link 后 tick=2：规则步进一次
    submit(&mut c, CommandPayload::Link {
        from_node: NodeId::new("n3"),
        from_port: CanonStr::new("out"),
        to_node: NodeId::new("n4"),
        to_port: CanonStr::new("actor"),
    }).unwrap();
    assert_eq!(step1(&mut c).to_hex(), GH_P2_02);
    let st = c.actor_state(&NodeId::new("n3")).unwrap();
    assert_eq!((st.x, st.y, st.z), (1000, 500, 400));
    assert_eq!(st.support_box, Some(NodeId::new("n2")));
    let rep = c.reach(&NodeId::new("n3"), &NodeId::new("n5")).unwrap();
    assert!(rep.reachable);
    assert_eq!(rep.reached_tick, Some(1));
    assert_eq!(rep.reason.as_str(), "REACHED");

    // ⑦ validate：7 条全 PASS
    let rs = Validator::validate(&c.world).unwrap();
    let expected: Vec<&str> = RULES_V01.iter().chain(RULES_P2.iter()).copied().collect();
    assert_eq!(rs.iter().map(|r| r.rule.as_str()).collect::<Vec<_>>(), expected);
    assert!(rs.iter().all(|r| r.result == ValidateResult::Pass));

    // ⑧ 快照基准
    let sr = c.save(&CanonStr::new("p2-base")).unwrap();
    assert_eq!(sr.hash.to_hex(), GH_P2_02);

    // ⑨ tick=3：落入 Goal
    assert_eq!(step1(&mut c).to_hex(), GH_P2_03);
    let rep = c.reach(&NodeId::new("n3"), &NodeId::new("n5")).unwrap();
    assert!(rep.reachable);
    assert_eq!(rep.reached_tick, Some(0));
    assert_eq!(rep.reason.as_str(), "ALREADY_IN_GOAL");

    // ⑪ 改平台高度（PENDING）：图状态零变更（pending 进哈希投影，故哈希随队列变化；v0.1 M-02 同口径）
    let h_before_queue = c.world.hash();
    submit(&mut c, CommandPayload::SetParam {
        node_id: NodeId::new("n2"),
        key: CanonStr::new("z"),
        value: LeI64::new(300),
    }).unwrap();
    assert_ne!(c.world.hash(), h_before_queue, "pending 命令进入哈希投影（docs/22 §6）");
    assert_eq!(
        c.world.nodes[&NodeId::new("n2")].params[&CanonStr::new("z")].value(), 0,
        "PENDING 未生效：已应用参数仍为原值"
    );
    assert_eq!(c.world.tick.value(), 3, "入队不推进 tick");

    // ⑫ tick=4：跨域不变量翻转
    assert_eq!(step1(&mut c).to_hex(), GH_P2_04);
    let st = c.actor_state(&NodeId::new("n3")).unwrap();
    assert_eq!((st.x, st.y, st.z), (2000, 500, 700));

    // ⑬ FAIL 精确集合
    let rs = Validator::validate(&c.world).unwrap();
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
    assert_eq!(fails, vec![
        ("reach_goal".to_string(), "not_reached:n5:HORIZON_EXCEEDED".to_string()),
        ("goal_grounded".to_string(), "goal_not_on_support:n5".to_string()),
    ]);
    assert_eq!(rs.iter().filter(|r| r.result == ValidateResult::Pass).count(), 5);

    // ⑭ rollout 报告
    let rep = c.reach(&NodeId::new("n3"), &NodeId::new("n5")).unwrap();
    assert!(!rep.reachable);
    assert_eq!(rep.reached_tick, None);
    assert_eq!(rep.reason.as_str(), "HORIZON_EXCEEDED");
    assert_eq!(rep.ticks_simulated, 3);
    assert_eq!((rep.final_x, rep.final_y, rep.final_z), (3500, 500, 400));

    // ⑮ restore → 字节级回退
    let rr = c.restore(&sr.snapshot_id).unwrap();
    assert_eq!(rr.hash.to_hex(), GH_P2_02);
    assert_eq!(c.world.hash().to_hex(), GH_P2_02);
    assert_eq!(Validator::validate(&c.world).unwrap().iter().all(|r| r.result == ValidateResult::Pass), true);

    // ⑰ tick=3 重演 → GH-P2-03（DH-01）
    assert_eq!(step1(&mut c).to_hex(), GH_P2_03);

    let _ = std::fs::remove_dir_all(&root);
}
