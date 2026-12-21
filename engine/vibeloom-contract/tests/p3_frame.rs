//! P3 契约面集成门禁：`FrameApi` 只读性、`RULES_P3` 条件扩展（3 → 7 → 11）、
//! `not_applicable`、导出 JSON 键序与字节确定性（docs/55 T-P3-19~24）。
use std::path::{Path, PathBuf};
use vibeloom_contract::{
    export_json, CommandApi, Contract, FrameApi, SnapshotApi, ValidationApi, Validator, RULES_P2,
    RULES_P3, RULES_V01,
};
use vibeloom_world::{
    txn, CanonStr, CmdId, Command, CommandPayload, LeI64, LeU32, LogicalHash, NodeId, NodeType,
    ValidateResult, VlimoError,
};

fn tmp(name: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("vloom_p3c_{}_{}", name, std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    p
}

fn params(pairs: &[(&str, i64)]) -> std::collections::BTreeMap<CanonStr, LeI64> {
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

/// 场景图（docs/51 §六）：n1 Box / n2 Actor / n3 Goal / n4 Camera / n5,n6 Keyframe / n7 Compositor。
fn scene_contract(root: &Path) -> Contract {
    let mut c = Contract::init_with_schema_version(root, 0, 3).unwrap();
    let adds = vec![
        CommandPayload::NodeAdd {
            kind: NodeType::Box,
            params: params(&[("x", 0), ("y", 0), ("z", 0), ("sx", 1000), ("sy", 1000), ("sz", 200)]),
        },
        CommandPayload::NodeAdd {
            kind: NodeType::Actor,
            params: params(&[("radius", 200), ("height", 800), ("x", 500), ("y", 500), ("z", 200)]),
        },
        CommandPayload::NodeAdd {
            kind: NodeType::Goal,
            params: params(&[
                ("x", 300), ("y", 300), ("z", 200),
                ("sx", 400), ("sy", 400), ("sz", 100), ("horizon", 3),
            ]),
        },
        CommandPayload::NodeAdd {
            kind: NodeType::Camera,
            params: params(&[
                ("x", 2000), ("y", 500), ("z", 1200),
                ("tx", 500), ("ty", 500), ("tz", 200),
                ("far", 4000), ("half_span", 3000),
            ]),
        },
        CommandPayload::NodeAdd {
            kind: NodeType::Keyframe,
            params: params(&[
                ("t", 0), ("x", 2000), ("y", 500), ("z", 1200),
                ("tx", 500), ("ty", 500), ("tz", 200),
            ]),
        },
        CommandPayload::NodeAdd {
            kind: NodeType::Keyframe,
            params: params(&[
                ("t", 200), ("x", 2000), ("y", 2400), ("z", 1200),
                ("tx", 500), ("ty", 2400), ("tz", 200),
            ]),
        },
        CommandPayload::NodeAdd {
            kind: NodeType::Compositor,
            params: params(&[("w", 640), ("h", 360), ("frames", 3), ("t0", 0), ("dt", 100)]),
        },
    ];
    for p in adds {
        submit(&mut c, p).unwrap();
    }
    step1(&mut c);
    for to in ["n5", "n6", "n7"] {
        submit(
            &mut c,
            CommandPayload::Link {
                from_node: NodeId::new("n4"),
                from_port: CanonStr::new("out"),
                to_node: NodeId::new(to),
                to_port: CanonStr::new("camera"),
            },
        )
        .unwrap();
    }
    step1(&mut c);
    c
}

/// T-P3-20（IF-P3 规则集）：纯 v0.1 世界 3 条；含 P2 → 7 条；含 P2+P3 → 11 条；P3-only → 7 条。
#[test]
fn t_p3_20_rule_set_conditional_expansion() {
    // ① 纯参数化世界（sv=3，无 P2/P3 节点）→ 恰 3 条
    let r1 = tmp("rules_v01");
    let mut c = Contract::init_with_schema_version(&r1, 0, 3).unwrap();
    submit(
        &mut c,
        CommandPayload::NodeAdd {
            kind: NodeType::Const,
            params: params(&[("value", 5)]),
        },
    )
    .unwrap();
    step1(&mut c);
    let rs = Validator::validate(&c.world).unwrap();
    assert_eq!(rs.len(), 3, "无 P2/P3 节点 → 3 条");
    assert_eq!(
        rs.iter().map(|r| r.rule.as_str()).collect::<Vec<_>>(),
        RULES_V01.to_vec()
    );
    let _ = std::fs::remove_dir_all(&r1);

    // ② 含 P2、无 P3 → 7 条（回归不变）
    let r2 = tmp("rules_p2");
    let mut c = Contract::init_with_schema_version(&r2, 0, 3).unwrap();
    submit(
        &mut c,
        CommandPayload::NodeAdd {
            kind: NodeType::Box,
            params: params(&[("x", 0), ("y", 0), ("z", 0), ("sx", 1000), ("sy", 1000), ("sz", 200)]),
        },
    )
    .unwrap();
    step1(&mut c);
    let rs = Validator::validate(&c.world).unwrap();
    let expect: Vec<&str> = RULES_V01.iter().chain(RULES_P2.iter()).copied().collect();
    assert_eq!(rs.iter().map(|r| r.rule.as_str()).collect::<Vec<_>>(), expect);
    assert_eq!(rs.len(), 7);
    let _ = std::fs::remove_dir_all(&r2);

    // ③ 含 P2 + P3 → 11 条（全 PASS）
    let r3 = tmp("rules_p3_all");
    let c = scene_contract(&r3);
    let rs = Validator::validate(&c.world).unwrap();
    let expect: Vec<&str> = RULES_V01
        .iter()
        .chain(RULES_P2.iter())
        .chain(RULES_P3.iter())
        .copied()
        .collect();
    assert_eq!(rs.iter().map(|r| r.rule.as_str()).collect::<Vec<_>>(), expect);
    assert_eq!(rs.len(), 11);
    assert!(rs.iter().all(|r| r.result == ValidateResult::Pass), "{rs:?}");
    let _ = std::fs::remove_dir_all(&r3);

    // ④ 仅含 P3 节点（无 P2）→ 3 + 4 = 7 条
    let r4 = tmp("rules_p3_only");
    let mut c = Contract::init_with_schema_version(&r4, 0, 3).unwrap();
    submit(
        &mut c,
        CommandPayload::NodeAdd {
            kind: NodeType::Camera,
            params: params(&[
                ("x", 0), ("y", 0), ("z", 0), ("tx", 1), ("ty", 0), ("tz", 0),
                ("far", 100), ("half_span", 10),
            ]),
        },
    )
    .unwrap();
    step1(&mut c);
    let rs = Validator::validate(&c.world).unwrap();
    let expect: Vec<&str> = RULES_V01.iter().chain(RULES_P3.iter()).copied().collect();
    assert_eq!(rs.iter().map(|r| r.rule.as_str()).collect::<Vec<_>>(), expect);
    assert_eq!(rs.len(), 7);
    assert!(rs.iter().all(|r| r.result == ValidateResult::Pass));
    let _ = std::fs::remove_dir_all(&r4);
}

/// T-P3-19：无 P3 节点世界显式 `--rule camera_clear` → FAIL("not_applicable")（不 Err）。
#[test]
fn t_p3_19_not_applicable_for_p3_rules() {
    let root = tmp("na");
    let mut c = Contract::init_with_schema_version(&root, 0, 3).unwrap();
    submit(
        &mut c,
        CommandPayload::NodeAdd {
            kind: NodeType::Const,
            params: params(&[("value", 5)]),
        },
    )
    .unwrap();
    step1(&mut c);
    for rule in RULES_P3 {
        let one = Validator::validate_rule(&c.world, &CanonStr::new(rule)).unwrap();
        assert_eq!(one.result, ValidateResult::Fail, "{rule}");
        assert_eq!(one.detail.as_ref().map(|d| d.as_str()), Some("not_applicable"), "{rule}");
    }
    // 未知规则名仍 ERR_SCHEMA_INVALID
    assert_eq!(
        Validator::validate_rule(&c.world, &CanonStr::new("not_a_rule")),
        Err(VlimoError::SchemaInvalid)
    );
    let _ = std::fs::remove_dir_all(&root);
}

/// T-P3-21（FV-P3-10 零污染，契约面）：`frame_at` / `export_sequence` 前后基线向量逐项不变。
#[test]
fn t_p3_21_frame_and_export_zero_pollution() {
    let root = tmp("nopollute");
    let c = scene_contract(&root);
    let before_bin = std::fs::read(root.join(".vibeloom/world.bin")).unwrap();
    let before_events = std::fs::read_to_string(root.join(".vibeloom/events.log")).unwrap_or_default();
    let before_hash = c.world.hash();
    let before_tick = c.world.tick;
    let before_rng = c.world.rng.state;
    let before_pending = c.world.pending_commands.len();
    let before_mode = c.world.eval_mode;
    let before_proj = postcard::to_allocvec(&c.world.logical_state_projection()).unwrap();

    for t in [0i64, 100, 200, 250] {
        let _ = c.frame_at(&NodeId::new("n7"), t).unwrap();
    }
    let seq = c.export_sequence(&NodeId::new("n7")).unwrap();
    assert_eq!(seq.frames, 3);

    assert_eq!(std::fs::read(root.join(".vibeloom/world.bin")).unwrap(), before_bin, "world.bin 字节不变");
    assert_eq!(
        std::fs::read_to_string(root.join(".vibeloom/events.log")).unwrap_or_default(),
        before_events,
        "events.log 字节不变（不写事件）"
    );
    assert_eq!(c.world.hash(), before_hash);
    assert_eq!(c.world.tick, before_tick);
    assert_eq!(c.world.rng.state, before_rng);
    assert_eq!(c.world.pending_commands.len(), before_pending);
    assert_eq!(c.world.eval_mode, before_mode);
    assert_eq!(
        postcard::to_allocvec(&c.world.logical_state_projection()).unwrap(),
        before_proj
    );
    let _ = std::fs::remove_dir_all(&root);
}

/// T-P3-22/23（FV-P3-05/06）：`frame_at` 与 `export_sequence` 交叉一致；导出 JSON 键序固定、
/// 紧凑单行 + 末尾恰一个 LF、两次调用字节相同、不含路径/时间戳。
#[test]
fn t_p3_22_23_export_determinism_and_key_order() {
    let root = tmp("export");
    let c = scene_contract(&root);
    let seq = c.export_sequence(&NodeId::new("n7")).unwrap();
    // 交叉一致：单帧采样哈希 == 序列内对应帧哈希
    for (i, t) in [0i64, 100, 200].iter().enumerate() {
        let f = c.frame_at(&NodeId::new("n7"), *t).unwrap();
        assert_eq!(f.frame_hash, seq.items[i].frame_hash);
        assert_eq!(f, seq.items[i]);
    }
    let a = export_json(&seq, c.world.schema_version.value()).unwrap();
    let b = export_json(&c.export_sequence(&NodeId::new("n7")).unwrap(), 3).unwrap();
    assert_eq!(a, b, "两次导出字节完全相同");
    assert!(a.ends_with('\n') && !a.ends_with("\n\n"), "末尾恰一个 LF");
    assert_eq!(a.matches('\n').count(), 1, "紧凑单行");
    assert!(!a.contains("  "), "紧凑无多余空格");
    assert!(!a.contains(&root.display().to_string()), "不含文件路径");
    // 键序 = 声明序（固定，A-52-05）：直接检查前缀与 item 键序
    let prefix = concat!(
        r#"{"format_version":1,"kind":"vloom.frame_sequence","schema_version":3,"#,
        r#""compositor":"n7","camera":"n4","width":640,"height":360,"#,
        r#""frames":3,"t0":0,"dt":100,"source_hash":"0x"#
    );
    assert!(a.starts_with(prefix), "头部键序必须为声明序: {}", &a[..120.min(a.len())]);
    assert!(a.contains(r#""items":[{"index":0,"t":0,"eye":[2000,500,1200],"target":[500,500,200],"axis":0,"visible":["n1"],"frame_hash":"0x"#));
    assert!(a.contains(r#"{"index":2,"t":200,"eye":[2000,2400,1200],"target":[500,2400,200],"axis":0,"visible":[],"frame_hash":"0x"#));
    // 帧哈希黄金值（独立 Python 脚本复算一致）
    assert!(a.contains("0xe1b31edfc6f6d83e66819a2a05a89e1ab055cb9352c54c139dde8b8bd610bf9c"));
    assert!(a.contains("0xc8c6d5fc55683d954508bc08a6322b2453f98580d5024b79549470f2a04fffee"));
    let _ = std::fs::remove_dir_all(&root);
}

/// IV-P3-05（DH-01 时间轴域）：save → export → restore → export，帧哈希与序列哈希完全复原。
#[test]
fn t_p3_save_restore_keeps_frame_hashes() {
    let root = tmp("restore");
    let mut c = scene_contract(&root);
    let h1 = c.world.hash();
    let seq_a = c.export_sequence(&NodeId::new("n7")).unwrap();
    let sr = c.save(&CanonStr::new("p3-base")).unwrap();
    assert_eq!(sr.hash, h1);
    // 改状态（改变关键帧时刻）→ 帧哈希变化
    submit(
        &mut c,
        CommandPayload::SetParam {
            node_id: NodeId::new("n5"),
            key: CanonStr::new("t"),
            value: LeI64::new(400),
        },
    )
    .unwrap();
    step1(&mut c);
    let seq_b = c.export_sequence(&NodeId::new("n7")).unwrap();
    assert_ne!(seq_b.seq_hash, seq_a.seq_hash, "状态变化 → 帧/序列哈希必变");
    // restore → 完全复原
    let rr = c.restore(&sr.snapshot_id).unwrap();
    assert_eq!(rr.hash, h1);
    let seq_c = c.export_sequence(&NodeId::new("n7")).unwrap();
    assert_eq!(seq_c.seq_hash, seq_a.seq_hash);
    assert_eq!(seq_c.frame_hashes(), seq_a.frame_hashes());
    let _ = std::fs::remove_dir_all(&root);
}

/// FV-P3-08/09：绑定无效 → `frame`/`export` → ERR_PARAM_TYPE；不变量暴露 `invalid_binding`。
#[test]
fn t_p3_invalid_binding_errors_and_rule() {
    let root = tmp("badbind");
    let mut c = Contract::init_with_schema_version(&root, 0, 3).unwrap();
    submit(
        &mut c,
        CommandPayload::NodeAdd {
            kind: NodeType::Box,
            params: params(&[("x", 0), ("y", 0), ("z", 0), ("sx", 10), ("sy", 10), ("sz", 10)]),
        },
    )
    .unwrap();
    submit(
        &mut c,
        CommandPayload::NodeAdd {
            kind: NodeType::Compositor,
            params: params(&[("w", 8), ("h", 8), ("frames", 1), ("t0", 0), ("dt", 1)]),
        },
    )
    .unwrap();
    step1(&mut c);
    // 未绑相机 → ERR_PARAM_TYPE
    assert_eq!(
        c.frame_at(&NodeId::new("n2"), 0).unwrap_err(),
        VlimoError::ParamType
    );
    assert_eq!(
        c.export_sequence(&NodeId::new("n2")).unwrap_err(),
        VlimoError::ParamType
    );
    // 绑到非 Camera（Box n1）→ 结构性 link 接受，但绑定无效
    submit(
        &mut c,
        CommandPayload::Link {
            from_node: NodeId::new("n1"),
            from_port: CanonStr::new("out"),
            to_node: NodeId::new("n2"),
            to_port: CanonStr::new("camera"),
        },
    )
    .unwrap();
    step1(&mut c);
    assert_eq!(
        c.frame_at(&NodeId::new("n2"), 0).unwrap_err(),
        VlimoError::ParamType
    );
    let one = Validator::validate_rule(&c.world, &CanonStr::new("view_target_framed")).unwrap();
    assert_eq!(one.result, ValidateResult::Fail);
    assert_eq!(one.detail.as_ref().map(|d| d.as_str()), Some("invalid_binding:n2"));
    let _ = std::fs::remove_dir_all(&root);
}

/// FV-P3-01：`node add` 三类 P3 节点 → QUEUED；step 后 `node list` 可见且 `kind` 名正确。
#[test]
fn t_p3_01_p3_node_add_and_list() {
    use vibeloom_contract::QueryApi;
    let root = tmp("addp3");
    let mut c = Contract::init_with_schema_version(&root, 0, 3).unwrap();
    for p in [
        CommandPayload::NodeAdd {
            kind: NodeType::Camera,
            params: params(&[
                ("x", 1), ("y", 2), ("z", 3), ("tx", 4), ("ty", 5), ("tz", 6),
                ("far", 7), ("half_span", 8),
            ]),
        },
        CommandPayload::NodeAdd {
            kind: NodeType::Keyframe,
            params: params(&[
                ("t", 0), ("x", 1), ("y", 2), ("z", 3), ("tx", 4), ("ty", 5), ("tz", 6),
            ]),
        },
        CommandPayload::NodeAdd {
            kind: NodeType::Compositor,
            params: params(&[("w", 640), ("h", 360), ("frames", 3), ("t0", 0), ("dt", 100)]),
        },
    ] {
        submit(&mut c, p).unwrap();
    }
    assert_eq!(c.world.nodes.len(), 0, "PENDING 未应用");
    step1(&mut c);
    let names: Vec<&str> = c
        .node_list(None)
        .iter()
        .map(|n| n.kind.code_name())
        .collect();
    assert_eq!(names, vec!["camera", "keyframe", "compositor"]);
    assert_eq!(
        c.node_list(Some(NodeType::Compositor)).len(),
        1,
        "node list --type compositor"
    );
    let _ = std::fs::remove_dir_all(&root);
}
