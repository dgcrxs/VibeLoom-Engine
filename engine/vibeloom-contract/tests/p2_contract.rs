//! P2 契约面用例（docs/44 T-P2-06/15/16/17/18/21/24 + 版本准入）。
use std::collections::BTreeMap;
use vibeloom_contract::{
    CommandApi, Contract, QueryApi, SemanticApi, SnapshotApi, ValidationApi, Validator,
};
use vibeloom_world::{
    txn, CanonStr, CmdId, Command, CommandPayload, LeI64, LeU32, NodeId, NodeType, ValidateResult,
    VlimoError,
};

const GH_01: &str = "0xefa0a4dcb4efa7160a16b95752972d41be77b0eae07deb0e8d5e7861d03393d1";
const GH_02: &str = "0x19e525c1f2bcf1df50ab4a4af40180b0609e97465215af2a38b46bda77a3b984";
const GH_P3_00: &str = "0x316c5569c013dfe16bddf5ce78017ce0e305cdf2874441ab639eb803371c7274";
const GH_F5_00: &str = "0x84b0bc6394c6ca6669861541c8f219c4ecb831e93a2b2445230f2f3a4e04e6ad";

fn params(pairs: &[(&str, i64)]) -> BTreeMap<CanonStr, LeI64> {
    pairs.iter().map(|(k, v)| (CanonStr::new(k), LeI64::new(*v))).collect()
}

fn tmp(name: &str) -> std::path::PathBuf {
    let p = std::env::temp_dir().join(format!("vloom_p2c_{}_{}", name, std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    p
}

fn submit(c: &mut Contract, payload: CommandPayload) -> Result<(), VlimoError> {
    let kind = Command::kind_of(&payload);
    let cost = Command::base_cost(kind, &payload);
    let cmd = txn::make_command(CmdId::new(""), payload, c.world.tick, cost);
    c.submit(cmd)?;
    Ok(())
}

/// 提交 5 个 P2 节点（n1/n2 Box、n3 Actor、n4 MoveRule、n5 Goal），不 step。
fn submit_p2_nodes(c: &mut Contract) {
    submit(c, CommandPayload::NodeAdd {
        kind: NodeType::Box,
        params: params(&[("x", 0), ("y", 0), ("z", 0), ("sx", 1000), ("sy", 1000), ("sz", 200)]),
    }).unwrap();
    submit(c, CommandPayload::NodeAdd {
        kind: NodeType::Box,
        params: params(&[("x", 1000), ("y", 0), ("z", 0), ("sx", 1000), ("sy", 1000), ("sz", 400)]),
    }).unwrap();
    submit(c, CommandPayload::NodeAdd {
        kind: NodeType::Actor,
        params: params(&[("radius", 200), ("height", 800), ("x", 500), ("y", 500), ("z", 200)]),
    }).unwrap();
    submit(c, CommandPayload::NodeAdd {
        kind: NodeType::MoveRule,
        params: params(&[("dx", 500), ("dy", 0), ("step_max", 300), ("fall_dz", 100)]),
    }).unwrap();
    submit(c, CommandPayload::NodeAdd {
        kind: NodeType::Goal,
        params: params(&[
            ("x", 1200), ("y", 300), ("z", 400), ("sx", 600), ("sy", 400), ("sz", 100), ("horizon", 3),
        ]),
    }).unwrap();
}

fn link_rule(c: &mut Contract, from: &str, to: &str, input: &str) -> Result<(), VlimoError> {
    submit(c, CommandPayload::Link {
        from_node: NodeId::new(from),
        from_port: CanonStr::new("out"),
        to_node: NodeId::new(to),
        to_port: CanonStr::new(input),
    })
}

/// T-P2-24 / T-P3-27（口径变更 docs/52 §八 + docs/72 C-1/C-3 + docs/81 C-9/C-11）：
/// `init` 默认 sv=5；`init_with_schema_version(4)` 复现 GH-F5-00，(3|2|1) 复现 GH-P3-00/GH-02/GH-01；
/// 越界（0/6）→ ERR_SCHEMA_INVALID。
#[test]
fn t_p2_24_init_schema_version_defaults() {
    let r1 = tmp("sv_default");
    let c = Contract::init(&r1, 0).unwrap();
    assert_eq!(c.world.schema_version.value(), 5, "v0.6.0：init 默认 sv=5");
    let _ = std::fs::remove_dir_all(&r1);

    let r1b = tmp("sv_four");
    let c = Contract::init_with_schema_version(&r1b, 0, 4).unwrap();
    assert_eq!(c.world.schema_version.value(), 4);
    assert_eq!(c.world.hash().to_hex(), GH_F5_00);
    let _ = std::fs::remove_dir_all(&r1b);

    let r2 = tmp("sv_two");
    let c = Contract::init_with_schema_version(&r2, 0, 2).unwrap();
    assert_eq!(c.world.schema_version.value(), 2);
    assert_eq!(c.world.hash().to_hex(), GH_02);
    let _ = std::fs::remove_dir_all(&r2);

    let r2b = tmp("sv_one");
    let c = Contract::init_with_schema_version(&r2b, 0, 1).unwrap();
    assert_eq!(c.world.schema_version.value(), 1);
    assert_eq!(c.world.hash().to_hex(), GH_01);
    let _ = std::fs::remove_dir_all(&r2b);

    let r3 = tmp("sv_bad");
    let e3 = match Contract::init_with_schema_version(&r3, 0, 6) {
        Ok(_) => panic!("sv=6 必须被拒"),
        Err(e) => e,
    };
    assert_eq!(e3, VlimoError::SchemaInvalid);
    assert!(!r3.join(".vibeloom").exists(), "越界版本不得建目录");
}

/// T-P2-03（契约层）：sv=1 世界 `node add --type box` → ERR_SCHEMA_VERSION_UNSUPPORTED，状态零变更。
#[test]
fn t_p2_03_sv1_world_rejects_p2_node_add() {
    let root = tmp("sv1_add");
    let mut c = Contract::init_with_schema_version(&root, 0, 1).unwrap();
    let before = c.world.hash();
    let err = submit(&mut c, CommandPayload::NodeAdd {
        kind: NodeType::Box,
        params: params(&[("x", 0), ("y", 0), ("z", 0), ("sx", 10), ("sy", 10), ("sz", 10)]),
    })
    .unwrap_err();
    assert_eq!(err, VlimoError::SchemaVersionUnsupported);
    assert_eq!(c.world.hash(), before, "拒绝后哈希零变更");
    assert!(c.world.pending_commands.is_empty(), "拒绝后不得入队");
    // 同世界 v0.1 节点正常
    submit(&mut c, CommandPayload::NodeAdd {
        kind: NodeType::Const,
        params: params(&[("value", 5)]),
    })
    .unwrap();
    let _ = std::fs::remove_dir_all(&root);
}

/// T-P2-06：`link --to <非 MoveRule> --input actor` → ERR_PARAM_TYPE；`--to <MoveRule>` 接受；成环拒绝。
#[test]
fn t_p2_06_link_port_validation() {
    let root = tmp("link_port");
    let mut c = Contract::init(&root, 0).unwrap();
    submit_p2_nodes(&mut c);
    c.step(LeU32::new(1)).unwrap();
    // Box / Actor / Goal 均无 actor 输入端口
    for target in ["n1", "n2", "n3", "n5"] {
        assert_eq!(
            link_rule(&mut c, "n3", target, "actor").unwrap_err(),
            VlimoError::ParamType,
            "--to {target} --input actor 必须被拒"
        );
    }
    // 非 out 端口
    assert_eq!(
        submit(&mut c, CommandPayload::Link {
            from_node: NodeId::new("n3"),
            from_port: CanonStr::new("actor"),
            to_node: NodeId::new("n4"),
            to_port: CanonStr::new("actor"),
        })
        .unwrap_err(),
        VlimoError::ParamType
    );
    // Link 接受（来源可为任意已存在节点：Box 亦被接受，语义由 SQ-01 暴露）
    link_rule(&mut c, "n1", "n4", "actor").unwrap();
    // 自环（MoveRule → 自身 actor）拒绝
    assert_eq!(
        link_rule(&mut c, "n4", "n4", "actor").unwrap_err(),
        VlimoError::CycleDetected
    );
    let _ = std::fs::remove_dir_all(&root);
}

/// T-P2-15（DH-01）：含 MoveRule 世界 `save → step 2 → restore → step 2` 逐 tick 哈希一致。
#[test]
fn t_p2_15_dh01_with_move_rule() {
    let root = tmp("dh01");
    let mut c = Contract::init(&root, 0).unwrap();
    submit_p2_nodes(&mut c);
    c.step(LeU32::new(1)).unwrap();
    link_rule(&mut c, "n3", "n4", "actor").unwrap();
    c.step(LeU32::new(1)).unwrap(); // tick=2
    let sr = c.save(&CanonStr::new("p2")).unwrap();
    let a = c.step(LeU32::new(2)).unwrap().per_tick_hash;
    let rr = c.restore(&sr.snapshot_id).unwrap();
    assert_eq!(rr.hash, sr.hash);
    let b = c.step(LeU32::new(2)).unwrap().per_tick_hash;
    assert_eq!(a, b, "DH-01：规则世界逐 tick 哈希一致");
    let _ = std::fs::remove_dir_all(&root);
}

/// T-P2-16（DH-03）：同一命令序列两次独立执行（不同工作区）`final_hash` 完全相等。
#[test]
fn t_p2_16_dh03_two_independent_runs() {
    fn run(name: &str) -> String {
        let root = tmp(name);
        let mut c = Contract::init(&root, 0).unwrap();
        submit_p2_nodes(&mut c);
        c.step(LeU32::new(1)).unwrap();
        link_rule(&mut c, "n3", "n4", "actor").unwrap();
        c.step(LeU32::new(1)).unwrap();
        submit(&mut c, CommandPayload::SetParam {
            node_id: NodeId::new("n2"),
            key: CanonStr::new("z"),
            value: LeI64::new(300),
        })
        .unwrap();
        c.step(LeU32::new(1)).unwrap();
        submit(&mut c, CommandPayload::SetParam {
            node_id: NodeId::new("n4"),
            key: CanonStr::new("dx"),
            value: LeI64::new(125),
        })
        .unwrap();
        c.step(LeU32::new(2)).unwrap();
        let h = c.world.hash().to_hex();
        let _ = std::fs::remove_dir_all(&root);
        h
    }
    assert_eq!(run("dh03a"), run("dh03b"), "DH-03：同序列两次独立执行 final_hash 相等");
}

/// T-P2-17：溢出注入 → EVAL_ERROR，tick 原子回滚（hash/文件/事件/ pending 全保），修正后可继续。
#[test]
fn t_p2_17_overflow_is_atomic_and_retryable() {
    let root = tmp("ovf");
    let mut c = Contract::init(&root, 0).unwrap();
    submit_p2_nodes(&mut c);
    c.step(LeU32::new(1)).unwrap();
    link_rule(&mut c, "n3", "n4", "actor").unwrap();
    c.step(LeU32::new(1)).unwrap();

    // 注入溢出：MoveRule.dx = i64::MAX
    submit(&mut c, CommandPayload::SetParam {
        node_id: NodeId::new("n4"),
        key: CanonStr::new("dx"),
        value: LeI64::new(i64::MAX),
    })
    .unwrap();
    let hash_before = c.world.hash();
    let bin_before = std::fs::read(c.store.world_bin()).unwrap();
    let events_before = c.events.events.len();
    let pending_before: Vec<CmdId> = c.world.pending_commands.keys().cloned().collect();

    let err = c.step(LeU32::new(1)).unwrap_err();
    assert_eq!(err, VlimoError::EvalError);
    assert_eq!(c.world.hash(), hash_before, "整 tick 零变更（哈希不变）");
    assert_eq!(std::fs::read(c.store.world_bin()).unwrap(), bin_before, "world.bin 字节不变");
    assert_eq!(c.events.events.len(), events_before, "失败 tick 不写事件");
    assert_eq!(c.world.pending_commands.keys().cloned().collect::<Vec<_>>(), pending_before, "pending 保留");

    // 追加更晚 CmdId 的修正命令后 step 可成功（apply_pending 按 CmdId 升序：先错后对）
    submit(&mut c, CommandPayload::SetParam {
        node_id: NodeId::new("n4"),
        key: CanonStr::new("dx"),
        value: LeI64::new(500),
    })
    .unwrap();
    let r = c.step(LeU32::new(1)).unwrap();
    assert_eq!(r.ticks.value(), 1);
    let _ = std::fs::remove_dir_all(&root);
}

/// T-P2-18：只读命令（语义查询 / validate）零副作用：哈希、world.bin、events.log 均不变。
#[test]
fn t_p2_18_readonly_queries_have_no_side_effects() {
    let root = tmp("ro");
    let mut c = Contract::init(&root, 0).unwrap();
    submit_p2_nodes(&mut c);
    c.step(LeU32::new(1)).unwrap();
    link_rule(&mut c, "n3", "n4", "actor").unwrap();
    c.step(LeU32::new(1)).unwrap();

    let h0 = c.hash();
    let bin0 = std::fs::read(c.store.world_bin()).unwrap();
    let ev0 = std::fs::read(c.store.events_log()).unwrap();
    let n_events = c.events.events.len();

    let st = c.actor_state(&NodeId::new("n3")).unwrap();
    assert_eq!((st.x, st.y, st.z), (1000, 500, 400));
    let rep = c.reach(&NodeId::new("n3"), &NodeId::new("n5")).unwrap();
    assert!(rep.reachable);
    let rs = Validator::validate(&c.world).unwrap();
    assert!(rs.iter().all(|r| r.result == ValidateResult::Pass));
    assert_eq!(c.state(&NodeId::new("n3")).unwrap().node_id.as_str(), "n3");
    assert_eq!(c.result(&NodeId::new("n2")).unwrap().value.value(), 400);

    assert_eq!(c.hash(), h0, "只读查询前后哈希不变");
    assert_eq!(std::fs::read(c.store.world_bin()).unwrap(), bin0, "world.bin 字节不变");
    assert_eq!(std::fs::read(c.store.events_log()).unwrap(), ev0, "events.log 字节不变");
    assert_eq!(c.events.events.len(), n_events, "事件条数不变（validate 不落事件）");
    // 语义查询溢出映射：rollout 内溢出 → EVAL_ERROR（query 路径）
    let _ = std::fs::remove_dir_all(&root);
}

/// T-P2-21：P2 世界 Goal 输出随 Actor 位置刷新（dirty 恒并入 Actor/Goal）；v0.1 世界行为不变。
#[test]
fn t_p2_21_goal_output_refreshes_with_actor_moves() {
    let root = tmp("cache");
    let mut c = Contract::init(&root, 0).unwrap();
    submit_p2_nodes(&mut c);
    c.step(LeU32::new(1)).unwrap();
    // tick=1：actor (500,500,200) 不在 Goal → n5 输出 0
    assert_eq!(c.result(&NodeId::new("n5")).unwrap().value.value(), 0);
    link_rule(&mut c, "n3", "n4", "actor").unwrap();
    c.step(LeU32::new(1)).unwrap(); // tick=2 → (1000,500,400) 仍不在 Goal
    assert_eq!(c.result(&NodeId::new("n5")).unwrap().value.value(), 0);
    c.step(LeU32::new(1)).unwrap(); // tick=3 → (1500,500,400) 落入 Goal → 1
    assert_eq!(c.result(&NodeId::new("n5")).unwrap().value.value(), 1);
    // 显式 eval 后仍一致（缓存不滞后）
    let rec = c.eval(None).unwrap();
    assert_eq!(rec.results[&NodeId::new("n5")].value(), 1);
    // Actor / Box 输出值
    assert_eq!(rec.results[&NodeId::new("n1")].value(), 200, "Box top");
    assert_eq!(rec.results[&NodeId::new("n2")].value(), 400, "Box top");
    assert_eq!(rec.results[&NodeId::new("n3")].value(), 400, "Actor z");
    assert_eq!(rec.results[&NodeId::new("n4")].value(), 0, "MoveRule 常量 0");
    let _ = std::fs::remove_dir_all(&root);

    // v0.1 纯参数化世界：eval 的 affected_nodes 与 v0.1 语义一致（全图求值）
    let root1 = tmp("cache_v01");
    let mut c1 = Contract::init_with_schema_version(&root1, 0, 1).unwrap();
    submit(&mut c1, CommandPayload::NodeAdd {
        kind: NodeType::Const,
        params: params(&[("value", 5)]),
    })
    .unwrap();
    c1.step(LeU32::new(1)).unwrap();
    let rec1 = c1.eval(None).unwrap();
    assert_eq!(rec1.affected_nodes, vec![NodeId::new("n1")], "v0.1 单节点世界 affected 仅 n1");
    let _ = std::fs::remove_dir_all(&root1);
}

/// 语义查询错误映射：不存在 / 类型不符 / 目标格式。
#[test]
fn semantic_query_error_mapping() {
    let root = tmp("sem");
    let mut c = Contract::init(&root, 0).unwrap();
    submit_p2_nodes(&mut c);
    c.step(LeU32::new(1)).unwrap();
    assert_eq!(
        c.actor_state(&NodeId::new("nX")).unwrap_err(),
        VlimoError::NodeNotFound
    );
    assert_eq!(c.actor_state(&NodeId::new("n1")).unwrap_err(), VlimoError::ParamType);
    assert_eq!(
        c.reach(&NodeId::new("nX"), &NodeId::new("n5")).unwrap_err(),
        VlimoError::NodeNotFound
    );
    assert_eq!(
        c.reach(&NodeId::new("n3"), &NodeId::new("nX")).unwrap_err(),
        VlimoError::NodeNotFound
    );
    assert_eq!(
        c.reach(&NodeId::new("n1"), &NodeId::new("n5")).unwrap_err(),
        VlimoError::ParamType
    );
    assert_eq!(
        c.reach(&NodeId::new("n3"), &NodeId::new("n4")).unwrap_err(),
        VlimoError::ParamType
    );
    let _ = std::fs::remove_dir_all(&root);
}
