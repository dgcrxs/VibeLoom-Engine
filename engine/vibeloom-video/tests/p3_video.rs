//! P3 帧求值 / 时间轴 / 视野锥 / 不变量单测（docs/55 T-P3-01~25 的 video 侧）。
//!
//! 黄金值 `GH-P3-01~04` 由独立 Python 参考脚本 `scripts/gen_gh_p3.py` 自算后与本文件
//! 实测逐字符核对一致才回填（docs/55 §六，**禁止预填**）。
use std::collections::BTreeMap;
use vibeloom_video::checks::{camera_clear, camera_track_clear, keyframe_monotonic, view_target_framed};
use vibeloom_video::frame::{export_sequence, frame_at, Frame, FRAME_DOMAIN_SEP, SEQ_DOMAIN_SEP};
use vibeloom_video::frustum::{axis_of, box_center, in_view, in_view_point};
use vibeloom_video::time::{interp_coord, pose_at};
use vibeloom_world::{
    CanonStr, Edge, EvalMode, LeI64, LeU32, LeU64, LinkId, Node, NodeId, NodeType, VlimoError, World,
};

fn params(pairs: &[(&str, i64)]) -> BTreeMap<CanonStr, LeI64> {
    pairs.iter().map(|(k, v)| (CanonStr::new(k), LeI64::new(*v))).collect()
}

fn node(id: &str, kind: NodeType, pairs: &[(&str, i64)], camera_link: Option<&str>) -> Node {
    let mut n = Node::new(NodeId::new(id), kind, params(pairs));
    if let Some(lid) = camera_link {
        n.inputs.insert(CanonStr::new("camera"), LinkId::new(lid));
    }
    n
}

fn edge(lid: &str, from: &str, to: &str, port: &str) -> Edge {
    Edge {
        link_id: LinkId::new(lid),
        from_node: NodeId::new(from),
        from_port: CanonStr::new("out"),
        to_node: NodeId::new(to),
        to_port: CanonStr::new(port),
    }
}

fn build(nodes: Vec<Node>, edges: Vec<Edge>, tick: u64) -> World {
    let mut w = World::new(3, 0);
    for n in nodes {
        w.nodes.insert(n.node_id.clone(), n);
    }
    for e in edges {
        w.edges.insert(e.link_id.clone(), e);
    }
    w.tick = LeU64::new(tick);
    w.rebuild_derived();
    w.recompute_hash();
    w
}

fn camera_node(id: &str, eye: [i64; 3], target: [i64; 3], far: i64, half_span: i64) -> Node {
    node(
        id,
        NodeType::Camera,
        &[
            ("x", eye[0]), ("y", eye[1]), ("z", eye[2]),
            ("tx", target[0]), ("ty", target[1]), ("tz", target[2]),
            ("far", far), ("half_span", half_span),
        ],
        None,
    )
}

fn keyframe_node(
    id: &str,
    t: i64,
    eye: [i64; 3],
    target: [i64; 3],
    camera_link: Option<&str>,
) -> Node {
    node(
        id,
        NodeType::Keyframe,
        &[
            ("t", t),
            ("x", eye[0]), ("y", eye[1]), ("z", eye[2]),
            ("tx", target[0]), ("ty", target[1]), ("tz", target[2]),
        ],
        camera_link,
    )
}

fn compositor_node(
    id: &str,
    w: i64,
    h: i64,
    frames: i64,
    t0: i64,
    dt: i64,
    camera_link: Option<&str>,
) -> Node {
    node(
        id,
        NodeType::Compositor,
        &[("w", w), ("h", h), ("frames", frames), ("t0", t0), ("dt", dt)],
        camera_link,
    )
}

fn box_node(id: &str, x: i64, y: i64, z: i64, sx: i64, sy: i64, sz: i64) -> Node {
    node(
        id,
        NodeType::Box,
        &[("x", x), ("y", y), ("z", z), ("sx", sx), ("sy", sy), ("sz", sz)],
        None,
    )
}

/// P3 黄金值（`GH-P3-01~04`）：由 `scripts/gen_gh_p3.py` 独立自算后与本文件实测一致回填。
const GH_P3_01: &str = "0xe1b31edfc6f6d83e66819a2a05a89e1ab055cb9352c54c139dde8b8bd610bf9c";
const GH_P3_02: &str = "0x67df99196c1c2a70bb527e54ac5a0a3787f4df6541fa4792df523406d8bd75ae";
const GH_P3_03: &str = "0xf56d8f5487e19270903902eb0f4c6f2a21b9dc73bf52cf3af892dfceb11f58b5";
const GH_P3_04: &str = "0xc8c6d5fc55683d954508bc08a6322b2453f98580d5024b79549470f2a04fffee";

/// 场景 H1（docs/51 §六 / docs/55 §六）：7 节点 + 3 边、tick=2、sv=3、rng=0、eval_mode=Edit。
fn scene_world() -> World {
    let nodes = vec![
        box_node("n1", 0, 0, 0, 1000, 1000, 200),
        node(
            "n2",
            NodeType::Actor,
            &[("radius", 200), ("height", 800), ("x", 500), ("y", 500), ("z", 200)],
            None,
        ),
        node(
            "n3",
            NodeType::Goal,
            &[
                ("x", 300), ("y", 300), ("z", 200),
                ("sx", 400), ("sy", 400), ("sz", 100), ("horizon", 3),
            ],
            None,
        ),
        camera_node("n4", [2000, 500, 1200], [500, 500, 200], 4000, 3000),
        keyframe_node("n5", 0, [2000, 500, 1200], [500, 500, 200], Some("l1")),
        keyframe_node("n6", 200, [2000, 2400, 1200], [500, 2400, 200], Some("l2")),
        compositor_node("n7", 640, 360, 3, 0, 100, Some("l3")),
    ];
    let edges = vec![
        edge("l1", "n4", "n5", "camera"),
        edge("l2", "n4", "n6", "camera"),
        edge("l3", "n4", "n7", "camera"),
    ];
    build(nodes, edges, 2)
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// T-P3-22 子断言：域分隔串**字面量** 17B / 15B（A-52-01，无长度前缀）。
#[test]
fn t_p3_22_domain_sep_literals() {
    assert_eq!(FRAME_DOMAIN_SEP.len(), 17);
    assert_eq!(SEQ_DOMAIN_SEP.len(), 15);
    assert_eq!(hex(FRAME_DOMAIN_SEP), "564942454c4f4f4d5f4652414d455f5631");
    assert_eq!(hex(SEQ_DOMAIN_SEP), "564942454c4f4f4d5f5345515f5631");
}

/// T-P3-02/IV-P3-01：三类节点输出值（`Camera→axis`、`Keyframe→t`、`Compositor→frames`）。
#[test]
fn t_p3_02_eval_outputs() {
    let cam = cam_params([2000, 500, 1200], [500, 500, 200], 4000, 3000);
    assert_eq!(vibeloom_video::eval::camera_output(&cam).unwrap(), 0);
    // |Δy| 最大 → axis=1
    let cam_y = cam_params([0, 0, 0], [0, -100, 50], 10, 10);
    assert_eq!(vibeloom_video::eval::camera_output(&cam_y).unwrap(), 1);
    // |Δz| 最大 → axis=2
    let cam_z = cam_params([0, 0, 0], [10, 5, 50], 10, 10);
    assert_eq!(vibeloom_video::eval::camera_output(&cam_z).unwrap(), 2);
    // 退化 → EVAL_ERROR
    let deg = cam_params([1, 2, 3], [1, 2, 3], 10, 10);
    assert_eq!(vibeloom_video::eval::camera_output(&deg), Err(VlimoError::EvalError));

    let kf = params(&[("t", 250), ("x", 0), ("y", 0), ("z", 0), ("tx", 1), ("ty", 0), ("tz", 0)]);
    assert_eq!(vibeloom_video::eval::keyframe_output(&kf).unwrap(), 250);
    let comp = params(&[("w", 640), ("h", 360), ("frames", 3), ("t0", 0), ("dt", 100)]);
    assert_eq!(vibeloom_video::eval::compositor_output(&comp).unwrap(), 3);
}

fn cam_params(eye: [i64; 3], target: [i64; 3], far: i64, half_span: i64) -> BTreeMap<CanonStr, LeI64> {
    params(&[
        ("x", eye[0]), ("y", eye[1]), ("z", eye[2]),
        ("tx", target[0]), ("ty", target[1]), ("tz", target[2]),
        ("far", far), ("half_span", half_span),
    ])
}

/// T-P3-09：姿态夹取（`t < t_0` → `K[0]`；`t > t_{m-1}` → `K[m-1]`；`m=0` → base pose）。
#[test]
fn t_p3_09_pose_clamping() {
    let w = scene_world();
    let cam = NodeId::new("n4");
    // t < t_0（t_0 = 0）→ 左端夹取（K[0] = n5）
    assert_eq!(pose_at(&w, &cam, 0).unwrap(), ([2000, 500, 1200], [500, 500, 200]));
    // t > t_last（t_last = 200）→ 右端夹取（K[m-1] = n6）
    assert_eq!(pose_at(&w, &cam, 250).unwrap(), ([2000, 2400, 1200], [500, 2400, 200]));
    assert_eq!(pose_at(&w, &cam, 10_000_000).unwrap(), ([2000, 2400, 1200], [500, 2400, 200]));
    // 无关键帧 → base pose
    let w2 = build(vec![camera_node("c1", [7, 8, 9], [1, 2, 3], 100, 10)], vec![], 0);
    assert_eq!(pose_at(&w2, &NodeId::new("c1"), 50).unwrap(), ([7, 8, 9], [1, 2, 3]));
}

/// T-P3-10（FV-P3-17）：整除口径 `div_euclid`（向 −∞）——负数跨零两条锁定值。
#[test]
fn t_p3_10_interp_euclid_negative() {
    assert_eq!(interp_coord(-7, 7, 0, 3, 1).unwrap(), -3);
    assert_eq!(interp_coord(7, -7, 0, 3, 1).unwrap(), 2);
    // 逐坐标独立取整：仅 x 跨零，其余坐标保持自身插值
    let nodes = vec![
        camera_node("c1", [0, 0, 0], [1, 0, 0], 100, 10),
        keyframe_node("k1", 0, [-7, 100, 1000], [1, 100, 1000], Some("l1")),
        keyframe_node("k2", 3, [7, 100, 1000], [1, 100, 1000], Some("l2")),
    ];
    let edges = vec![edge("l1", "c1", "k1", "camera"), edge("l2", "c1", "k2", "camera")];
    let w = build(nodes, edges, 0);
    let (eye, target) = pose_at(&w, &NodeId::new("c1"), 1).unwrap();
    assert_eq!(eye[0], -3, "x 跨零向下取整");
    assert_eq!(eye[1], 100, "常量坐标不受其它坐标取整影响");
    assert_eq!(eye[2], 1000);
    assert_eq!(target, [1, 100, 1000]);
}

/// T-P3-11：`t == t_k` 恰得该关键帧姿态（夹取与插值边界一致）。
#[test]
fn t_p3_11_boundary_equals_keyframe() {
    let w = scene_world();
    let cam = NodeId::new("n4");
    assert_eq!(pose_at(&w, &cam, 200).unwrap(), ([2000, 2400, 1200], [500, 2400, 200]));
    // 中间时刻（t=100）为线性插值：y = 500 + div_euclid(1900*100, 200) = 1450
    assert_eq!(pose_at(&w, &cam, 100).unwrap(), ([2000, 1450, 1200], [500, 1450, 200]));
}

/// T-P3-12：主轴选择与平局（`|Δx| == |Δy| > |Δz|` → x）；退化 → `EVAL_ERROR`。
#[test]
fn t_p3_12_axis_tie_and_degenerate() {
    assert_eq!(axis_of([0, 0, 0], [5, 5, 1]).unwrap(), 0);
    assert_eq!(axis_of([0, 0, 0], [5, 5, 5]).unwrap(), 0);
    assert_eq!(axis_of([0, 0, 0], [0, 5, 5]).unwrap(), 1);
    assert_eq!(axis_of([0, 0, 0], [1, 2, -3]).unwrap(), 2);
    assert_eq!(axis_of([3, 3, 3], [3, 3, 3]), Err(VlimoError::EvalError));
}

/// T-P3-13：视野锥判据边界（`d == far` 可见、`d == far+1` 不可见、`|off|·far == half_span·d` 可见、`d<0` 不可见）。
#[test]
fn t_p3_13_frustum_boundary() {
    let eye = [0, 0, 0];
    let target = [1, 0, 0]; // axis=x, s=+1
    // d == far → 可见
    assert!(in_view(eye, target, 100, 100, [100, 0, 0]).unwrap());
    // d == far + 1 → 不可见
    assert!(!in_view(eye, target, 100, 100, [101, 0, 0]).unwrap());
    // d < 0（背后）→ 不可见
    assert!(!in_view(eye, target, 100, 100, [-1, 0, 0]).unwrap());
    // |off| * far == half_span * d → 可见（闭端）：off=10, far=10, half_span=10, d=10 → 100 == 100
    assert!(in_view(eye, target, 10, 10, [10, 10, 0]).unwrap());
    // 超 1 单位 → 不可见
    assert!(!in_view(eye, target, 10, 10, [10, 11, 0]).unwrap());
    // 退化姿态 → EVAL_ERROR
    assert_eq!(in_view(eye, eye, 10, 10, [1, 0, 0]), Err(VlimoError::EvalError));
}

/// T-P3-14：`visible` 按 `NodeId` **字节序**（`n1 < n10 < n2`）；Box 中心用 `x+(sx>>1)`。
#[test]
fn t_p3_14_visible_order_and_center() {
    assert_eq!(box_center(0, 0, 0, 1000, 1000, 200), [500, 500, 100]);
    assert_eq!(box_center(0, 0, 0, 601, 401, 101), [300, 200, 50]);
    // 三个 Box 都在视野内 → 输出字节序：n1, n10, n2
    let nodes = vec![
        box_node("n2", 50, 0, 0, 10, 10, 10),
        box_node("n1", 50, 0, 0, 10, 10, 10),
        box_node("n10", 50, 0, 0, 10, 10, 10),
        camera_node("c1", [0, 0, 0], [1, 0, 0], 4000, 4000),
        compositor_node("cmp", 8, 8, 1, 0, 1, Some("l3")),
    ];
    let edges = vec![edge("l3", "c1", "cmp", "camera")];
    let w = build(nodes, edges, 0);
    let f = frame_at(&w, &NodeId::new("cmp"), 0).unwrap();
    let names: Vec<&str> = f.visible.iter().map(|n| n.as_str()).collect();
    assert_eq!(names, vec!["n1", "n10", "n2"]);
    // 空集
    let w2 = build(
        vec![
            box_node("n1", 5000, 0, 0, 10, 10, 10),
            camera_node("c1", [0, 0, 0], [1, 0, 0], 100, 10),
            compositor_node("cmp", 8, 8, 1, 0, 1, Some("l3")),
        ],
        vec![edge("l3", "c1", "cmp", "camera")],
        0,
    );
    assert!(frame_at(&w2, &NodeId::new("cmp"), 0).unwrap().visible.is_empty());
    // center 溢出安全：i64 极端坐标下仍为 i128 计算
    let big = box_center(i64::MAX, i64::MIN, 0, i64::MAX, 1, 1);
    assert_eq!(big[0], i64::MAX as i128 + (i64::MAX as i128 >> 1));
    assert_eq!(big[1], i64::MIN as i128);
}

/// T-P3-08：绑定有效性（有效/未绑/边缺失/源非 Camera）。
#[test]
fn t_p3_08_binding_validity() {
    let w = scene_world();
    assert_eq!(
        vibeloom_video::camera_binding_of(&w, &NodeId::new("n5")),
        Some(NodeId::new("n4"))
    );
    // 未绑
    let w2 = build(
        vec![
            camera_node("c1", [0, 0, 0], [1, 0, 0], 10, 10),
            keyframe_node("k1", 0, [0, 0, 0], [1, 0, 0], None),
        ],
        vec![],
        0,
    );
    assert_eq!(vibeloom_video::camera_binding_of(&w2, &NodeId::new("k1")), None);
    // 源非 Camera（Box 绑到 keyframe.camera）
    let w3 = build(
        vec![
            box_node("n1", 0, 0, 0, 10, 10, 10),
            keyframe_node("k1", 0, [0, 0, 0], [1, 0, 0], Some("l1")),
        ],
        vec![edge("l1", "n1", "k1", "camera")],
        0,
    );
    assert_eq!(vibeloom_video::camera_binding_of(&w3, &NodeId::new("k1")), None);
    // 边缺失（inputs 有 lid 但 edges 无对应边）
    let mut w4 = build(
        vec![
            camera_node("c1", [0, 0, 0], [1, 0, 0], 10, 10),
            keyframe_node("k1", 0, [0, 0, 0], [1, 0, 0], Some("l1")),
        ],
        vec![],
        0,
    );
    assert_eq!(vibeloom_video::camera_binding_of(&w4, &NodeId::new("k1")), None);
    // 拓扑恢复后有效
    w4.edges.insert(LinkId::new("l1"), edge("l1", "c1", "k1", "camera"));
    assert_eq!(
        vibeloom_video::camera_binding_of(&w4, &NodeId::new("k1")),
        Some(NodeId::new("c1"))
    );
    // 不变量暴露：invalid_binding:<kf>
    let mono = keyframe_monotonic(&w3);
    assert!(!mono.passed);
    assert_eq!(mono.detail.as_deref(), Some("invalid_binding:k1"));
}

/// T-P3-15：`camera_clear` 开区间口径（面/棱/角贴合 PASS，体内 FAIL；退化 → degenerate_pose）。
#[test]
fn t_p3_15_camera_clear_open_interval() {
    // 体内眼点 → eye_inside
    let base_box = || box_node("n1", 0, 0, 0, 1000, 1000, 1000);
    let w = build(
        vec![base_box(), camera_node("c1", [500, 500, 500], [2000, 500, 500], 100, 10)],
        vec![],
        0,
    );
    let o = camera_clear(&w);
    assert_eq!(o.detail.as_deref(), Some("eye_inside:c1:n1"));
    // 注视点在体内 → target_inside
    let w = build(
        vec![base_box(), camera_node("c1", [2000, 500, 500], [500, 500, 500], 100, 10)],
        vec![],
        0,
    );
    assert_eq!(camera_clear(&w).detail.as_deref(), Some("target_inside:c1:n1"));
    // 面贴合（z == min）→ PASS
    let w = build(
        vec![base_box(), camera_node("c1", [500, 500, 0], [2000, 500, 0], 100, 10)],
        vec![],
        0,
    );
    assert!(camera_clear(&w).passed);
    // 角贴合（x==min && y==min && z==min）→ PASS（开区间）
    let w = build(
        vec![base_box(), camera_node("c1", [0, 0, 0], [2000, 0, 0], 100, 10)],
        vec![],
        0,
    );
    assert!(camera_clear(&w).passed);
    // 退化 → degenerate_pose:<cam>
    let w = build(
        vec![base_box(), camera_node("c9", [500, 500, 500], [500, 500, 500], 100, 10)],
        vec![],
        0,
    );
    assert_eq!(camera_clear(&w).detail.as_deref(), Some("degenerate_pose:c9"));
    // 0 Camera → PASS（空真）
    let w = build(vec![base_box()], vec![], 0);
    assert!(camera_clear(&w).passed);
}

/// T-P3-16：`camera_track_clear` 采样集合 = 关键帧时刻 ∪ 绑定合成器全部帧时刻（去重升序）。
#[test]
fn t_p3_16_camera_track_clear_sampling() {
    // base pose 在体外（PASS camera_clear），某关键帧眼点落入箱内 → camera_track_clear FAIL
    let nodes = vec![
        box_node("n1", 0, 0, 0, 1000, 1000, 1000),
        camera_node("c1", [5000, 500, 500], [6000, 500, 500], 100, 10),
        keyframe_node("k1", 0, [5000, 500, 500], [6000, 500, 500], Some("l1")),
        keyframe_node("k2", 100, [500, 500, 500], [501, 500, 500], Some("l2")),
        compositor_node("cmp", 8, 8, 2, 50, 25, Some("l3")),
    ];
    let edges = vec![
        edge("l1", "c1", "k1", "camera"),
        edge("l2", "c1", "k2", "camera"),
        edge("l3", "c1", "cmp", "camera"),
    ];
    let w = build(nodes, edges, 0);
    assert!(camera_clear(&w).passed, "base pose 在体外 → SQ-05 PASS");
    let o = camera_track_clear(&w);
    assert!(!o.passed);
    assert_eq!(o.detail.as_deref(), Some("eye_inside:100:n1"));
    // 采样集合含合成器帧时刻（t0=50, dt=25, frames=2 → 50/75）：把 k2 移开、让 t=75 命中体内
    let nodes2 = vec![
        box_node("n1", 0, 0, 0, 1000, 1000, 1000),
        camera_node("c1", [5000, 500, 500], [6000, 500, 500], 100, 10),
        keyframe_node("k1", 0, [5000, 500, 500], [6000, 500, 500], Some("l1")),
        keyframe_node("k2", 100, [5000, 500, 500], [6000, 500, 500], Some("l2")),
        compositor_node("cmp", 8, 8, 2, 50, 25, Some("l3")),
    ];
    let w2 = build(
        nodes2,
        vec![
            edge("l1", "c1", "k1", "camera"),
            edge("l2", "c1", "k2", "camera"),
            edge("l3", "c1", "cmp", "camera"),
        ],
        0,
    );
    assert!(camera_track_clear(&w2).passed, "采样时刻 0/50/75/100 均在体外");
    // 0 Keyframe → PASS（空真）
    let w3 = build(
        vec![
            box_node("n1", 0, 0, 0, 1000, 1000, 1000),
            camera_node("c1", [500, 500, 500], [6000, 500, 500], 100, 10),
        ],
        vec![],
        0,
    );
    assert!(camera_track_clear(&w3).passed);
}

/// T-P3-17：`keyframe_monotonic` 重复 `t` / 逆序 / `NodeId` 字节序（`n10 < n2`）。
#[test]
fn t_p3_17_keyframe_monotonic() {
    // 场景负例：n5.t = 400 > n6.t = 200 → 指向 n6
    let mut w = scene_world();
    let n5 = w.nodes.get_mut(&NodeId::new("n5")).unwrap();
    n5.params.insert(CanonStr::new("t"), LeI64::new(400));
    w.recompute_hash();
    let o = keyframe_monotonic(&w);
    assert!(!o.passed);
    assert_eq!(o.detail.as_deref(), Some("non_monotonic:n4:n6"));
    // 重复 t → non_monotonic（指向第二个）
    let mut w = scene_world();
    let n6 = w.nodes.get_mut(&NodeId::new("n6")).unwrap();
    n6.params.insert(CanonStr::new("t"), LeI64::new(0));
    w.recompute_hash();
    assert_eq!(keyframe_monotonic(&w).detail.as_deref(), Some("non_monotonic:n4:n6"));
    // 字节序：n10 在 n2 之前（"n10" < "n2"）→ t 必须按 n10 → n2 递增
    let nodes = vec![
        camera_node("c1", [0, 0, 0], [1, 0, 0], 10, 10),
        keyframe_node("n2", 5, [0, 0, 0], [1, 0, 0], Some("l1")),
        keyframe_node("n10", 9, [0, 0, 0], [1, 0, 0], Some("l2")),
    ];
    let edges = vec![edge("l1", "c1", "n2", "camera"), edge("l2", "c1", "n10", "camera")];
    let w = build(nodes, edges, 0);
    // n10(9) 在 n2(5) 前 → 9 → 5 非递增 → FAIL 指向 n2
    assert_eq!(keyframe_monotonic(&w).detail.as_deref(), Some("non_monotonic:c1:n2"));
}

/// T-P3-18：`view_target_framed`（`invalid_binding` / `target_out_of_view` / `degenerate_pose`）。
#[test]
fn t_p3_18_view_target_framed() {
    // 未绑相机 → invalid_binding:<comp>
    let w = build(
        vec![compositor_node("cmp", 8, 8, 2, 0, 100, None)],
        vec![],
        0,
    );
    assert_eq!(view_target_framed(&w).detail.as_deref(), Some("invalid_binding:cmp"));
    // far=100，注视点深度 1500 → target_out_of_view:<comp>:0
    let w = build(
        vec![
            camera_node("c1", [0, 0, 0], [1500, 0, 0], 100, 10),
            compositor_node("cmp", 8, 8, 2, 0, 100, Some("l1")),
        ],
        vec![edge("l1", "c1", "cmp", "camera")],
        0,
    );
    let o = view_target_framed(&w);
    assert_eq!(o.detail.as_deref(), Some("target_out_of_view:cmp:0"));
    let _ = in_view_point([0, 0, 0], [1500, 0, 0], 100, 10, [1500, 0, 0]).unwrap();
    // 退化姿态（keyframe 眼点==注视点）→ degenerate_pose:<comp>:<i>
    let w = build(
        vec![
            camera_node("c1", [0, 0, 0], [1, 0, 0], 100, 10),
            keyframe_node("k1", 0, [5, 5, 5], [5, 5, 5], Some("l2")),
            compositor_node("cmp", 8, 8, 1, 0, 100, Some("l1")),
        ],
        vec![
            edge("l1", "c1", "cmp", "camera"),
            edge("l2", "c1", "k1", "camera"),
        ],
        0,
    );
    assert_eq!(view_target_framed(&w).detail.as_deref(), Some("degenerate_pose:cmp:0"));
    // 0 Compositor → PASS（空真）
    let w = build(vec![camera_node("c1", [0, 0, 0], [1, 0, 0], 100, 10)], vec![], 0);
    assert!(view_target_framed(&w).passed);
}

/// T-P3-22（核心）：场景 H1 的 3 帧哈希与序列哈希 = `GH-P3-01~04`（与 Python 独立自算一致）。
#[test]
fn t_p3_22_scene_golden_frame_and_seq_hashes() {
    let w = scene_world();
    assert_eq!(
        w.hash().to_hex(),
        "0x6dd462ca0873cc625e6846ebea11579606c8d5bc8510545331b47a9b051990d2",
        "H1 世界哈希（与 gen_gh_p3.py 一致）"
    );
    let seq = export_sequence(&w, &NodeId::new("n7")).unwrap();
    assert_eq!(seq.frames, 3);
    let hashes: Vec<String> = seq.frame_hashes().iter().map(|h| h.to_hex()).collect();
    assert_eq!(hashes, vec![GH_P3_01, GH_P3_02, GH_P3_03]);
    assert_eq!(seq.seq_hash.to_hex(), GH_P3_04);
    assert_eq!(seq.source_hash.to_hex(), w.hash().to_hex());
    // 逐帧期望（docs/51 §六 手算表）
    let expect: [(i64, [i64; 3], [i64; 3], u32, Vec<&str>); 3] = [
        (0, [2000, 500, 1200], [500, 500, 200], 0, vec!["n1"]),
        (100, [2000, 1450, 1200], [500, 1450, 200], 0, vec!["n1"]),
        (200, [2000, 2400, 1200], [500, 2400, 200], 0, vec![]),
    ];
    for (i, (t, eye, target, axis, vis)) in expect.iter().enumerate() {
        let f = &seq.items[i];
        assert_eq!((f.t, f.eye, f.target, f.axis), (*t, *eye, *target, *axis), "帧 {i}");
        assert_eq!(
            f.visible.iter().map(|n| n.as_str()).collect::<Vec<_>>(),
            *vis,
            "帧 {i} visible"
        );
        assert_eq!(f.compositor.as_str(), "n7");
        assert_eq!(f.camera.as_str(), "n4");
        assert_eq!((f.width, f.height), (640, 360));
    }
}

/// T-P3-22 / FV-P3-06：单帧采样 == 序列内对应帧；两次独立采样相同；`at=250` 右端夹取。
#[test]
fn t_p3_22_frame_vs_export_and_clamp() {
    let w = scene_world();
    let seq = export_sequence(&w, &NodeId::new("n7")).unwrap();
    for (i, t) in [0i64, 100, 200].iter().enumerate() {
        let f1 = frame_at(&w, &NodeId::new("n7"), *t).unwrap();
        let f2 = frame_at(&w, &NodeId::new("n7"), *t).unwrap();
        assert_eq!(f1, f2);
        assert_eq!(f1.frame_hash, seq.items[i].frame_hash);
        assert_eq!(f1, seq.items[i]);
    }
    // 非帧时刻：右端夹取到 n6 姿态
    let f250 = frame_at(&w, &NodeId::new("n7"), 250).unwrap();
    assert_eq!(f250.eye, [2000, 2400, 1200]);
    assert_eq!(f250.target, [500, 2400, 200]);
    assert!(f250.visible.is_empty());
    // --at < 0 → ERR_PARAM_TYPE
    assert_eq!(frame_at(&w, &NodeId::new("n7"), -1).unwrap_err(), VlimoError::ParamType);
    // 非 Compositor → ERR_PARAM_TYPE；不存在 → ERR_NODE_NOT_FOUND
    assert_eq!(frame_at(&w, &NodeId::new("n1"), 0).unwrap_err(), VlimoError::ParamType);
    assert_eq!(frame_at(&w, &NodeId::new("nX"), 0).unwrap_err(), VlimoError::NodeNotFound);
    // 未绑定相机的 Compositor → ERR_PARAM_TYPE
    let w2 = build(vec![compositor_node("cmp", 8, 8, 1, 0, 1, None)], vec![], 0);
    assert_eq!(frame_at(&w2, &NodeId::new("cmp"), 0).unwrap_err(), VlimoError::ParamType);
}

/// R-55-02 / R-55-03：`FrameProjection` 字节序与宽度锁定（`axis: LeU32`、`[LeI64;3]` 无长度前缀）。
#[test]
fn t_p3_23_projection_bytes_locked() {
    let w = scene_world();
    let f: Frame = frame_at(&w, &NodeId::new("n7"), 0).unwrap();
    let bytes = postcard::to_allocvec(&f.projection()).unwrap();
    assert_eq!(bytes.len(), 127);
    assert_eq!(
        hex(&bytes),
        "020000006e37000000000000000080020000000000006801000000000000020000006e34d007000000000000f401000000000000b004000000000000f401000000000000f401000000000000c8000000000000000000000001020000006e316dd462ca0873cc625e6846ebea11579606c8d5bc8510545331b47a9b051990d2"
    );
    // 投影不含 frame_hash 字段（10 字段结构体）
    let empty_vis = frame_at(&w, &NodeId::new("n7"), 200).unwrap();
    assert_eq!(postcard::to_allocvec(&empty_vis.projection()).unwrap().len(), 121);
    // app 层不变：帧哈希公式（独立域）与参数一致性
    assert_eq!(
        frame_at(&w, &NodeId::new("n7"), 0).unwrap().frame_hash.to_hex(),
        GH_P3_01
    );
}

/// T-P3-21（video 侧）：`frame_at` / `export_sequence` 不改变任何 World 状态。
#[test]
fn t_p3_21_frame_eval_is_read_only() {
    let w = scene_world();
    let before_hash = w.hash();
    let before_proj = postcard::to_allocvec(&w.logical_state_projection()).unwrap();
    let before_tick = w.tick;
    let before_rng = w.rng.state;
    let before_mode = w.eval_mode;
    let before_pending = w.pending_commands.len();
    let before_nodes = w.nodes.len();
    let _ = frame_at(&w, &NodeId::new("n7"), 100).unwrap();
    let _ = export_sequence(&w, &NodeId::new("n7")).unwrap();
    assert_eq!(w.hash(), before_hash);
    assert_eq!(postcard::to_allocvec(&w.logical_state_projection()).unwrap(), before_proj);
    assert_eq!(w.tick, before_tick);
    assert_eq!(w.rng.state, before_rng);
    assert_eq!(w.eval_mode, before_mode);
    assert_eq!(w.eval_mode, EvalMode::Edit, "eval_mode 不得被帧求值改写");
    assert_eq!(w.pending_commands.len(), before_pending);
    assert_eq!(w.nodes.len(), before_nodes);
    assert_eq!(w.schema_version, LeU32::new(3));
}

/// T-P3-25：视野锥 i128 溢出 → `EVAL_ERROR`（状态零变更）。
#[test]
fn t_p3_25_frustum_overflow_is_eval_error() {
    let nodes = vec![
        // 眼点 y = i64::MIN，Box 中心 y ≈ 1.5×2^63 → off ≈ 2.3e19；× far(i64::MAX) 溢出 i128
        box_node("n1", 0, i64::MAX, 0, 2, i64::MAX, 1),
        camera_node("c1", [0, i64::MIN, 0], [1, i64::MIN, 0], i64::MAX, i64::MAX),
        compositor_node("cmp", 8, 8, 1, 0, 1, Some("l1")),
    ];
    let w = build(nodes, vec![edge("l1", "c1", "cmp", "camera")], 0);
    let before = postcard::to_allocvec(&w.logical_state_projection()).unwrap();
    let err = frame_at(&w, &NodeId::new("cmp"), 0).unwrap_err();
    assert_eq!(err, VlimoError::EvalError);
    assert_eq!(err.exit_code(), 1);
    assert_eq!(postcard::to_allocvec(&w.logical_state_projection()).unwrap(), before);
    // 直接调 in_view_point 同样 EVAL_ERROR
    let center = box_center(0, i64::MAX, 0, 2, i64::MAX, 1);
    assert_eq!(center, [1, i64::MAX as i128 + (i64::MAX as i128 >> 1), 0]);
    assert_eq!(
        in_view_point([0, i64::MIN, 0], [1, i64::MIN, 0], i64::MAX, i64::MAX, center),
        Err(VlimoError::EvalError)
    );
}
