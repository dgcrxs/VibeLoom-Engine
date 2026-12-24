//! P3 枚举 / 参数 / schema_version v3 门禁用例（docs/55 T-P3-01~07）。
use std::collections::BTreeMap;
use vibeloom_world::{
    check_schema_version, txn, CanonStr, CommandPayload, LeI64, LeU32, Node, NodeId, NodeType,
    SnapshotId, SnapshotStore, VlimoError, World, SCHEMA_VERSION_SUPPORTED,
};

fn params(pairs: &[(&str, i64)]) -> BTreeMap<CanonStr, LeI64> {
    pairs.iter().map(|(k, v)| (CanonStr::new(k), LeI64::new(*v))).collect()
}

fn camera_params() -> BTreeMap<CanonStr, LeI64> {
    params(&[
        ("x", 2000), ("y", 500), ("z", 1200),
        ("tx", 500), ("ty", 500), ("tz", 200),
        ("far", 4000), ("half_span", 3000),
    ])
}

fn keyframe_params() -> BTreeMap<CanonStr, LeI64> {
    params(&[
        ("t", 0), ("x", 2000), ("y", 500), ("z", 1200),
        ("tx", 500), ("ty", 500), ("tz", 200),
    ])
}

fn compositor_params() -> BTreeMap<CanonStr, LeI64> {
    params(&[("w", 640), ("h", 360), ("frames", 3), ("t0", 0), ("dt", 100)])
}

/// T-P3-01：判别式只追加（9/10/11），0..8 与 `VlimoError` 表不变（disc 16 占位不复用）。
#[test]
fn t_p3_01_discriminants_appended_only() {
    assert_eq!(NodeType::Const as u32, 0);
    assert_eq!(NodeType::Add as u32, 1);
    assert_eq!(NodeType::Sub as u32, 2);
    assert_eq!(NodeType::Mul as u32, 3);
    assert_eq!(NodeType::Neg as u32, 4);
    assert_eq!(NodeType::Box as u32, 5);
    assert_eq!(NodeType::Actor as u32, 6);
    assert_eq!(NodeType::MoveRule as u32, 7);
    assert_eq!(NodeType::Goal as u32, 8);
    assert_eq!(NodeType::Camera as u32, 9);
    assert_eq!(NodeType::Keyframe as u32, 10);
    assert_eq!(NodeType::Compositor as u32, 11);
    // is_p2 保持 5..8（R-P3-07：严禁纳入 9..11）
    for k in [NodeType::Box, NodeType::Actor, NodeType::MoveRule, NodeType::Goal] {
        assert!(k.is_p2());
        assert!(!k.is_p3());
        assert_eq!(k.min_schema_version(), 2);
    }
    for k in [NodeType::Const, NodeType::Add, NodeType::Neg] {
        assert!(!k.is_p2());
        assert!(!k.is_p3());
        assert_eq!(k.min_schema_version(), 1);
    }
    for k in [NodeType::Camera, NodeType::Keyframe, NodeType::Compositor] {
        assert!(k.is_p3());
        assert!(!k.is_p2(), "is_p2 不得纳入 9..11");
        assert_eq!(k.min_schema_version(), 3);
    }
    // VlimoError 表零变化（最大 disc 仍 17）
    assert_eq!(VlimoError::SchemaInvalid as u32, 0);
    assert_eq!(VlimoError::NonDeterministicClockRead as u32, 15);
    assert_eq!(VlimoError::SchemaVersionUnsupported as u32, 17);
    assert_eq!(VlimoError::SchemaVersionUnsupported.code(), "ERR_SCHEMA_VERSION_UNSUPPORTED");
    assert_eq!(VlimoError::SchemaVersionUnsupported.exit_code(), 2);
}

/// T-P3-02：`code_name` / `from_code_name`（不缩写、大小写不敏感、未命中 → `ERR_NODE_TYPE_UNKNOWN`）。
#[test]
fn t_p3_02_code_names() {
    assert_eq!(NodeType::Camera.code_name(), "camera");
    assert_eq!(NodeType::Keyframe.code_name(), "keyframe");
    assert_eq!(NodeType::Compositor.code_name(), "compositor");
    assert_eq!(NodeType::MoveRule.code_name(), "move");
    for (s, k) in [
        ("camera", NodeType::Camera),
        ("CAMERA", NodeType::Camera),
        ("KeyFrame", NodeType::Keyframe),
        ("Compositor", NodeType::Compositor),
        ("move", NodeType::MoveRule),
    ] {
        assert_eq!(NodeType::from_code_name(s).unwrap(), k, "{s}");
    }
    assert_eq!(NodeType::from_code_name("cam"), Err(VlimoError::NodeTypeUnknown));
    assert_eq!(NodeType::from_code_name("compose"), Err(VlimoError::NodeTypeUnknown));
    // 输入端口表（IV-P3-06）
    assert_eq!(NodeType::Camera.input_ports(), &[] as &[&str]);
    assert_eq!(NodeType::Keyframe.input_ports(), &["camera"]);
    assert_eq!(NodeType::Compositor.input_ports(), &["camera"]);
    // 参数个数上限 8（P2 为 7）
    assert_eq!(NodeType::Camera.param_names().len(), 8);
    assert_eq!(NodeType::Keyframe.param_names().len(), 7);
    assert_eq!(NodeType::Compositor.param_names().len(), 5);
}

/// T-P3-03（FV-P3-02）：参数键集合闭合 + 单键约束（缺/多/越界一律 `ERR_PARAM_TYPE`）。
#[test]
fn t_p3_03_param_closure() {
    assert!(NodeType::validate_params(NodeType::Camera, &camera_params()).is_ok());
    assert!(NodeType::validate_params(NodeType::Keyframe, &keyframe_params()).is_ok());
    assert!(NodeType::validate_params(NodeType::Compositor, &compositor_params()).is_ok());

    let bad: Vec<(NodeType, BTreeMap<CanonStr, LeI64>, &str)> = vec![
        (NodeType::Camera, params(&[("x", 0), ("y", 0), ("z", 0), ("tx", 0), ("ty", 0), ("tz", 0), ("far", 0), ("half_span", 1)]), "far=0"),
        (NodeType::Camera, params(&[("x", 0), ("y", 0), ("z", 0), ("tx", 0), ("ty", 0), ("tz", 0), ("far", -1), ("half_span", 1)]), "far=-1"),
        (NodeType::Camera, params(&[("x", 0), ("y", 0), ("z", 0), ("tx", 0), ("ty", 0), ("tz", 0), ("far", 1), ("half_span", 0)]), "half_span=0"),
        (NodeType::Keyframe, params(&[("t", -1), ("x", 0), ("y", 0), ("z", 0), ("tx", 0), ("ty", 0), ("tz", 0)]), "t=-1"),
        (NodeType::Compositor, params(&[("w", 0), ("h", 1), ("frames", 1), ("t0", 0), ("dt", 1)]), "w=0"),
        (NodeType::Compositor, params(&[("w", 4097), ("h", 1), ("frames", 1), ("t0", 0), ("dt", 1)]), "w=4097"),
        (NodeType::Compositor, params(&[("w", 1), ("h", 0), ("frames", 1), ("t0", 0), ("dt", 1)]), "h=0"),
        (NodeType::Compositor, params(&[("w", 1), ("h", 1), ("frames", 0), ("t0", 0), ("dt", 1)]), "frames=0"),
        (NodeType::Compositor, params(&[("w", 1), ("h", 1), ("frames", 121), ("t0", 0), ("dt", 1)]), "frames=121"),
        (NodeType::Compositor, params(&[("w", 1), ("h", 1), ("frames", 1), ("t0", 0), ("dt", 0)]), "dt=0"),
        (NodeType::Compositor, params(&[("w", 1), ("h", 1), ("frames", 1), ("t0", 0), ("dt", 60001)]), "dt=60001"),
        (NodeType::Compositor, params(&[("w", 1), ("h", 1), ("frames", 1), ("t0", -1), ("dt", 1)]), "t0=-1"),
        (NodeType::Compositor, params(&[("w", 1), ("h", 1), ("frames", 1), ("t0", 3_600_001), ("dt", 1)]), "t0=3600001"),
        // 缺键 / 多键
        (NodeType::Camera, params(&[("x", 0), ("y", 0), ("z", 0), ("tx", 0), ("ty", 0), ("tz", 0), ("far", 1)]), "缺 half_span"),
        (NodeType::Keyframe, params(&[("t", 0), ("x", 0), ("y", 0), ("z", 0), ("tx", 0), ("ty", 0), ("tz", 0), ("extra", 1)]), "多键"),
        (NodeType::Compositor, params(&[("w", 1), ("h", 1), ("frames", 1), ("t0", 0), ("dt", 1), ("extra", 1)]), "多键"),
    ];
    for (kind, p, label) in bad {
        assert_eq!(NodeType::validate_params(kind, &p), Err(VlimoError::ParamType), "{label}");
    }
    // 边界值合法
    assert!(NodeType::validate_params(
        NodeType::Compositor,
        &params(&[("w", 4096), ("h", 4096), ("frames", 120), ("t0", 3_600_000), ("dt", 60_000)])
    ).is_ok());
    assert!(NodeType::validate_params(
        NodeType::Keyframe,
        &params(&[("t", 0), ("x", i64::MIN), ("y", i64::MAX), ("z", 0), ("tx", 0), ("ty", 0), ("tz", 0)])
    ).is_ok());
}

/// T-P3-04（FV-P3-03）：`set-param` 逐键越界 → `ERR_PARAM_TYPE`（逐键校验完备，无中间非法态）。
#[test]
fn t_p3_04_set_param_single_key() {
    let mut w = World::new(3, 0);
    for (_id, kind, p) in [
        ("n1", NodeType::Camera, camera_params()),
        ("n2", NodeType::Keyframe, keyframe_params()),
        ("n3", NodeType::Compositor, compositor_params()),
    ] {
        txn::apply_command(&mut w, &CommandPayload::NodeAdd { kind, params: p }).unwrap();
    }
    w.pending_commands.clear();
    w.recompute_hash();
    assert_eq!(w.nodes.len(), 3);
    // NodeAdd 由 World 顺序分配 id：n1=Camera, n2=Keyframe, n3=Compositor
    assert_eq!(w.nodes[&NodeId::new("n1")].kind, NodeType::Camera);
    let set = |node: &str, key: &str, v: i64| CommandPayload::SetParam {
        node_id: NodeId::new(node),
        key: CanonStr::new(key),
        value: LeI64::new(v),
    };
    for (node, key, v) in [
        ("n1", "far", 0), ("n1", "half_span", 0),
        ("n2", "t", -1),
        ("n3", "w", 0), ("n3", "w", 4097), ("n3", "h", 0),
        ("n3", "frames", 0), ("n3", "frames", 121),
        ("n3", "dt", 0), ("n3", "dt", 60_001),
        ("n3", "t0", -1), ("n3", "t0", 3_600_001),
        ("n3", "nope", 1),
    ] {
        let before = w.hash();
        assert_eq!(
            txn::validate_command(&w, &set(node, key, v)),
            Err(VlimoError::ParamType),
            "{node}.{key}={v}"
        );
        assert_eq!(w.hash(), before);
    }
    // 合法单键可改
    assert!(txn::validate_command(&w, &set("n2", "t", 400)).is_ok());
    txn::apply_command(&mut w, &set("n2", "t", 400)).unwrap();
    assert_eq!(
        w.nodes[&NodeId::new("n2")].params[&CanonStr::new("t")].value(),
        400
    );
}

/// T-P3-05（RF-P3-07）：sv=1/2 加 P3 节点 → `ERR_SCHEMA_VERSION_UNSUPPORTED`；sv=3 成功。
#[test]
fn t_p3_05_version_admission() {
    for sv in [1u32, 2] {
        let w = World::new(sv, 0);
        for (kind, p) in [
            (NodeType::Camera, camera_params()),
            (NodeType::Keyframe, keyframe_params()),
            (NodeType::Compositor, compositor_params()),
        ] {
            assert_eq!(
                txn::validate_command(&w, &CommandPayload::NodeAdd { kind, params: p }),
                Err(VlimoError::SchemaVersionUnsupported),
                "sv={sv} 应拒 {kind:?}"
            );
        }
    }
    // sv=1 仍拒 P2 节点；sv=2 允许 P2
    let w1 = World::new(1, 0);
    assert_eq!(
        txn::validate_command(&w1, &CommandPayload::NodeAdd {
            kind: NodeType::Box,
            params: params(&[("x", 0), ("y", 0), ("z", 0), ("sx", 1), ("sy", 1), ("sz", 1)]),
        }),
        Err(VlimoError::SchemaVersionUnsupported)
    );
    // sv=3 允许 P2 与 P3（A-52-02 单调版本阶）
    let w3 = World::new(3, 0);
    assert!(txn::validate_command(&w3, &CommandPayload::NodeAdd {
        kind: NodeType::Box,
        params: params(&[("x", 0), ("y", 0), ("z", 0), ("sx", 1), ("sy", 1), ("sz", 1)]),
    }).is_ok());
    assert!(txn::validate_command(&w3, &CommandPayload::NodeAdd {
        kind: NodeType::Camera,
        params: camera_params(),
    }).is_ok());
    // sv=1 允许 v0.1 节点
    assert!(txn::validate_command(&w1, &CommandPayload::NodeAdd {
        kind: NodeType::Const,
        params: params(&[("value", 1)]),
    }).is_ok());
}

/// T-P3-06：加载三档校验（`sv ∉ {1,2,3}` / sv=1 含 P2 或 P3 / sv=2 含 P3）。
#[test]
fn t_p3_06_load_schema_tiers() {
    assert_eq!(SCHEMA_VERSION_SUPPORTED, [1, 2, 3, 4, 5]);
    assert!(check_schema_version(3, [NodeType::Const, NodeType::Box, NodeType::Camera].into_iter()).is_ok());
    assert!(check_schema_version(2, [NodeType::Box, NodeType::Goal].into_iter()).is_ok());
    assert!(check_schema_version(1, [NodeType::Const].into_iter()).is_ok());
    assert_eq!(
        check_schema_version(1, [NodeType::Box].into_iter()),
        Err(VlimoError::SchemaVersionUnsupported)
    );
    assert_eq!(
        check_schema_version(1, [NodeType::Camera].into_iter()),
        Err(VlimoError::SchemaVersionUnsupported)
    );
    assert_eq!(
        check_schema_version(2, [NodeType::Keyframe].into_iter()),
        Err(VlimoError::SchemaVersionUnsupported)
    );
    for bad in [0u32, 6, 99] {
        assert_eq!(
            check_schema_version(bad, [NodeType::Const].into_iter()),
            Err(VlimoError::SchemaVersionUnsupported),
            "sv={bad}"
        );
    }
    // from_payload 同样设卡（sv=2 payload 含 P3 节点 → 拒）
    let mut w = World::new(3, 0);
    w.nodes.insert(
        NodeId::new("n7"),
        Node::new(NodeId::new("n7"), NodeType::Compositor, compositor_params()),
    );
    w.recompute_hash();
    let mut payload = w.to_payload(SnapshotId::new("s1-x"));
    payload.schema_version = LeU32::new(2);
    assert_eq!(
        World::from_payload(&payload).err(),
        Some(VlimoError::SchemaVersionUnsupported)
    );
    payload.schema_version = LeU32::new(3);
    assert!(World::from_payload(&payload).is_ok());
}

/// T-P3-07：跨版本 restore 拒绝且原 World 字节不变。
#[test]
fn t_p3_07_cross_version_restore_rejected() {
    let dir = std::env::temp_dir().join(format!("vloom_p3_restore_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let store = SnapshotStore::new(&dir);
    // sv=2 世界保存快照
    let w2 = World::new(2, 0);
    let (sid, _) = store.save(&w2, "p2").unwrap();
    // sv=3 世界尝试 restore → 版本不等 → 拒绝，原 World 字节不变
    let mut w3 = World::new(3, 0);
    w3.nodes.insert(
        NodeId::new("n1"),
        Node::new(NodeId::new("n1"), NodeType::Camera, camera_params()),
    );
    w3.recompute_hash();
    let before = postcard::to_allocvec(&w3.to_payload(SnapshotId::new("x"))).unwrap();
    assert_eq!(store.restore(&mut w3, &sid), Err(VlimoError::SchemaVersionUnsupported));
    let after = postcard::to_allocvec(&w3.to_payload(SnapshotId::new("x"))).unwrap();
    assert_eq!(before, after, "跨版本 restore 失败后原 World 字节不变");
    assert_eq!(w3.nodes.len(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}
