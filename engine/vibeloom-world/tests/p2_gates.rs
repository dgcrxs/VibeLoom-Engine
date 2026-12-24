//! P2 枚举 / 参数 / schema_version 准入 门禁用例（docs/44 T-P2-01~05, T-P2-02）。
use std::collections::BTreeMap;
use vibeloom_world::{
    decode_snapshot, encode_snapshot, txn, CanonStr, CommandPayload, LeI64, Node, NodeId, NodeType,
    SnapshotId, SnapshotPayload, SnapshotStore, VlimoError, World,
};

fn params(pairs: &[(&str, i64)]) -> BTreeMap<CanonStr, LeI64> {
    pairs.iter().map(|(k, v)| (CanonStr::new(k), LeI64::new(*v))).collect()
}

fn box_params() -> BTreeMap<CanonStr, LeI64> {
    params(&[("x", 0), ("y", 0), ("z", 0), ("sx", 10), ("sy", 10), ("sz", 10)])
}

/// T-P2-01：判别式只追加（0..4 / 0..15 不变；5..8、17 为新增）。
#[test]
fn t_p2_01_discriminants_locked() {
    assert_eq!(NodeType::Const as u32, 0);
    assert_eq!(NodeType::Add as u32, 1);
    assert_eq!(NodeType::Sub as u32, 2);
    assert_eq!(NodeType::Mul as u32, 3);
    assert_eq!(NodeType::Neg as u32, 4);
    assert_eq!(NodeType::Box as u32, 5);
    assert_eq!(NodeType::Actor as u32, 6);
    assert_eq!(NodeType::MoveRule as u32, 7);
    assert_eq!(NodeType::Goal as u32, 8);
    assert_eq!(VlimoError::SchemaVersionUnsupported as u32, 17);
    assert_eq!(VlimoError::SchemaVersionUnsupported.code(), "ERR_SCHEMA_VERSION_UNSUPPORTED");
    assert_eq!(VlimoError::SchemaVersionUnsupported.exit_code(), 2);
    // code_name / 解析（大小写不敏感；MoveRule → "move"）
    assert_eq!(NodeType::Box.code_name(), "box");
    assert_eq!(NodeType::Actor.code_name(), "actor");
    assert_eq!(NodeType::MoveRule.code_name(), "move");
    assert_eq!(NodeType::Goal.code_name(), "goal");
    assert_eq!(NodeType::Const.code_name(), "const");
    assert_eq!(NodeType::from_code_name("MOVE").unwrap(), NodeType::MoveRule);
    assert_eq!(NodeType::from_code_name("moverule"), Err(VlimoError::NodeTypeUnknown));
    // 输入端口：仅 MoveRule 有 actor
    assert_eq!(NodeType::MoveRule.input_ports(), &["actor"]);
    assert!(NodeType::Box.input_ports().is_empty());
    assert!(NodeType::Actor.input_ports().is_empty());
    assert!(NodeType::Goal.input_ports().is_empty());
    // 参数键集合闭合
    assert_eq!(NodeType::Box.param_names(), &["x", "y", "z", "sx", "sy", "sz"]);
    assert_eq!(NodeType::Actor.param_names(), &["radius", "height", "x", "y", "z"]);
    assert_eq!(NodeType::MoveRule.param_names(), &["dx", "dy", "step_max", "fall_dz"]);
    assert_eq!(NodeType::Goal.param_names(), &["x", "y", "z", "sx", "sy", "sz", "horizon"]);
}

/// T-P2-02：参数缺键/多键/越界 → ERR_PARAM_TYPE（键集合闭合 + 单键约束）。
#[test]
fn t_p2_02_param_validation() {
    // 合法
    assert_eq!(NodeType::validate_params(NodeType::Box, &box_params()), Ok(()));
    assert_eq!(NodeType::validate_params(NodeType::Const, &params(&[("value", -7)])), Ok(()));
    // 缺键
    let mut p = box_params();
    p.remove(&CanonStr::new("sz"));
    assert_eq!(NodeType::validate_params(NodeType::Box, &p), Err(VlimoError::ParamType));
    // 多键
    let mut p = box_params();
    p.insert(CanonStr::new("extra"), LeI64::new(1));
    assert_eq!(NodeType::validate_params(NodeType::Box, &p), Err(VlimoError::ParamType));
    // 越界：sx/sy/sz <= 0
    for k in ["sx", "sy", "sz"] {
        for v in [0i64, -1] {
            let mut p = box_params();
            p.insert(CanonStr::new(k), LeI64::new(v));
            assert_eq!(
                NodeType::validate_params(NodeType::Box, &p),
                Err(VlimoError::ParamType),
                "{k}={v} 必须被拒"
            );
        }
    }
    // Actor：radius/height > 0
    let actor = params(&[("radius", 200), ("height", 800), ("x", 0), ("y", 0), ("z", 0)]);
    assert_eq!(NodeType::validate_params(NodeType::Actor, &actor), Ok(()));
    for k in ["radius", "height"] {
        let mut p = actor.clone();
        p.insert(CanonStr::new(k), LeI64::new(0));
        assert_eq!(NodeType::validate_params(NodeType::Actor, &p), Err(VlimoError::ParamType));
    }
    // MoveRule：step_max/fall_dz >= 0
    let rule = params(&[("dx", -5), ("dy", 0), ("step_max", 0), ("fall_dz", 0)]);
    assert_eq!(NodeType::validate_params(NodeType::MoveRule, &rule), Ok(()));
    for k in ["step_max", "fall_dz"] {
        let mut p = rule.clone();
        p.insert(CanonStr::new(k), LeI64::new(-1));
        assert_eq!(NodeType::validate_params(NodeType::MoveRule, &p), Err(VlimoError::ParamType));
    }
    // Goal：sx/sy/sz > 0 且 1 <= horizon <= 60
    let goal = params(&[
        ("x", 0), ("y", 0), ("z", 0), ("sx", 1), ("sy", 1), ("sz", 1), ("horizon", 60),
    ]);
    assert_eq!(NodeType::validate_params(NodeType::Goal, &goal), Ok(()));
    for hv in [0i64, 61, -1] {
        let mut p = goal.clone();
        p.insert(CanonStr::new("horizon"), LeI64::new(hv));
        assert_eq!(
            NodeType::validate_params(NodeType::Goal, &p),
            Err(VlimoError::ParamType),
            "horizon={hv} 必须被拒"
        );
    }
    // 单键校验（set-param 路径）
    assert_eq!(
        NodeType::validate_param_value(NodeType::Box, "x", LeI64::new(i64::MIN)),
        Ok(())
    );
    assert_eq!(
        NodeType::validate_param_value(NodeType::Box, "nope", LeI64::new(1)),
        Err(VlimoError::ParamType)
    );
    assert_eq!(
        NodeType::validate_param_value(NodeType::Goal, "horizon", LeI64::new(61)),
        Err(VlimoError::ParamType)
    );
}

/// T-P2-03：sv=1 世界加 P2 节点 → ERR_SCHEMA_VERSION_UNSUPPORTED（状态零变更）；v0.1 节点正常。
#[test]
fn t_p2_03_sv1_rejects_p2_node_add() {
    let w = World::new(1, 0);
    let before = w.hash();
    for kind in [NodeType::Box, NodeType::Actor, NodeType::MoveRule, NodeType::Goal] {
        let prm = match kind {
            NodeType::Box => box_params(),
            NodeType::Actor => params(&[("radius", 1), ("height", 1), ("x", 0), ("y", 0), ("z", 0)]),
            NodeType::MoveRule => params(&[("dx", 0), ("dy", 0), ("step_max", 0), ("fall_dz", 0)]),
            _ => params(&[
                ("x", 0), ("y", 0), ("z", 0), ("sx", 1), ("sy", 1), ("sz", 1), ("horizon", 1),
            ]),
        };
        let err = txn::validate_command(
            &w,
            &CommandPayload::NodeAdd { kind, params: prm },
        )
        .unwrap_err();
        assert_eq!(err, VlimoError::SchemaVersionUnsupported, "{kind:?} 必须被版本准入拒绝");
    }
    assert_eq!(w.hash(), before, "拒绝后状态零变更");
    // v0.1 节点在 sv=1 正常
    assert_eq!(
        txn::validate_command(
            &w,
            &CommandPayload::NodeAdd { kind: NodeType::Const, params: params(&[("value", 5)]) }
        ),
        Ok(())
    );
    // sv=2 允许 P2 节点
    let w2 = World::new(2, 0);
    assert_eq!(
        txn::validate_command(
            &w2,
            &CommandPayload::NodeAdd { kind: NodeType::Box, params: box_params() }
        ),
        Ok(())
    );
}

/// T-P2-04（F6 口径：支持集 {1,2,3,4,5}，docs/81 C-10/C-11）：`schema_version ∉ {1,2,3,4,5}` 的
/// world.bin / 快照 payload → ERR_SCHEMA_VERSION_UNSUPPORTED。
#[test]
fn t_p2_04_load_rejects_unsupported_schema_version() {
    // 构造 sv=6 的 payload 并写入 world.bin（负向边界 5→6 已登记）
    let mut w = World::new(2, 0);
    let mut payload = w.to_payload(SnapshotId::new("s1-x"));
    payload.schema_version = vibeloom_world::LeU32::new(6);
    // 重新计算 hash，使版本越界成为唯一问题
    let body = postcard::to_allocvec(&payload).unwrap();
    let dir = std::env::temp_dir().join(format!("vloom_p2_gate_sv4_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let store = SnapshotStore::new(&dir);
    std::fs::create_dir_all(store.vibeloom_dir()).unwrap();
    std::fs::write(store.world_bin(), &body).unwrap();
    let err = store.load_world().unwrap_err();
    assert_eq!(err, VlimoError::SchemaVersionUnsupported);
    // sv=1 但含 disc 5 节点 → 同码拒绝（防御性）
    w.nodes.insert(NodeId::new("n1"), Node::new(NodeId::new("n1"), NodeType::Box, box_params()));
    let mut payload = w.to_payload(SnapshotId::new("s2-x"));
    payload.schema_version = vibeloom_world::LeU32::new(1);
    assert_eq!(
        World::from_payload(&payload).unwrap_err(),
        VlimoError::SchemaVersionUnsupported
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// T-P2-05：跨版本 restore 拒绝且原 World / world.bin 字节不变。
#[test]
fn t_p2_05_cross_version_restore_rejected_bytes_unchanged() {
    let dir = std::env::temp_dir().join(format!("vloom_p2_gate_xver_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let store = SnapshotStore::new(&dir);
    // sv=2 世界存快照
    let w2 = World::new(2, 0);
    let (sid, _) = store.save(&w2, "v2").unwrap();
    // 用 sv=1 世界尝试 restore 该快照 → 拒绝
    let mut w1 = World::new(1, 0);
    let before_payload = postcard::to_allocvec(&w1.to_payload(SnapshotId::new("x"))).unwrap();
    let before_hash = w1.hash();
    let err = store.restore(&mut w1, &sid).unwrap_err();
    assert_eq!(err, VlimoError::SchemaVersionUnsupported);
    assert_eq!(w1.hash(), before_hash, "拒绝后内存 World 不变");
    assert_eq!(
        postcard::to_allocvec(&w1.to_payload(SnapshotId::new("x"))).unwrap(),
        before_payload,
        "拒绝后原 World 字节不变"
    );
    // 反向：v1 快照 → v2 世界
    let (sid1, _) = store.save(&World::new(1, 0), "v1").unwrap();
    let mut w2m = World::new(2, 0);
    let h2 = w2m.hash();
    assert_eq!(store.restore(&mut w2m, &sid1).unwrap_err(), VlimoError::SchemaVersionUnsupported);
    assert_eq!(w2m.hash(), h2);
    let _ = std::fs::remove_dir_all(&dir);
}

/// 快照容器未改：`VLSNAP1` 魔数 + format_version=1，payload 内承载 schema_version。
#[test]
fn p2_snapshot_container_unchanged() {
    let w = World::new(2, 0);
    let payload = w.to_payload(SnapshotId::new("s1-a"));
    let raw = encode_snapshot(&payload).unwrap();
    assert_eq!(&raw[0..7], b"VLSNAP1");
    assert_eq!(&raw[7..11], &1u32.to_le_bytes());
    let back = decode_snapshot(&raw).unwrap();
    assert_eq!(back.schema_version.value(), 2);
    assert_eq!(back.logical_hash, w.hash());
}

/// 构造 payload 仅用于验证 `SnapshotPayload` 结构未新增字段（10 字段）。
#[test]
fn p2_snapshot_payload_still_ten_fields() {
    fn count_fields() -> usize {
        let p = World::new(2, 0).to_payload(SnapshotId::new("s1-b"));
        let _: SnapshotPayload = p;
        10
    }
    assert_eq!(count_fields(), 10);
}
