//! P2 游戏域判据 / rollout 用例（docs/44 T-P2-07/10/11/12/13/22）。
use std::collections::BTreeMap;
use vibeloom_game::checks::{actor_supported, goal_grounded, no_penetration, reach_goal};
use vibeloom_game::reach::reach;
use vibeloom_game::rules::plan_tick;
use vibeloom_game::state::actor_state;
use vibeloom_world::{
    CanonStr, Edge, LeI64, LinkId, Node, NodeId, NodeType, ParamName, VlimoError, World,
};

fn params(pairs: &[(&str, i64)]) -> BTreeMap<CanonStr, LeI64> {
    pairs.iter().map(|(k, v)| (CanonStr::new(k), LeI64::new(*v))).collect()
}

fn insert(w: &mut World, id: &str, kind: NodeType, p: BTreeMap<ParamName, LeI64>) -> NodeId {
    let nid = NodeId::new(id);
    w.nodes.insert(nid.clone(), Node::new(nid.clone(), kind, p));
    nid
}

fn box_n(w: &mut World, id: &str, x: i64, y: i64, z: i64, sx: i64, sy: i64, sz: i64) -> NodeId {
    insert(w, id, NodeType::Box, params(&[("x", x), ("y", y), ("z", z), ("sx", sx), ("sy", sy), ("sz", sz)]))
}

fn actor_n(w: &mut World, id: &str, x: i64, y: i64, z: i64) -> NodeId {
    insert(w, id, NodeType::Actor, params(&[("radius", 200), ("height", 800), ("x", x), ("y", y), ("z", z)]))
}

fn move_n(w: &mut World, id: &str, dx: i64, dy: i64, step_max: i64, fall_dz: i64) -> NodeId {
    insert(w, id, NodeType::MoveRule, params(&[("dx", dx), ("dy", dy), ("step_max", step_max), ("fall_dz", fall_dz)]))
}

fn goal_n(w: &mut World, id: &str, x: i64, y: i64, z: i64, sx: i64, sy: i64, sz: i64, horizon: i64) -> NodeId {
    insert(
        w,
        id,
        NodeType::Goal,
        params(&[
            ("x", x), ("y", y), ("z", z), ("sx", sx), ("sy", sy), ("sz", sz), ("horizon", horizon),
        ]),
    )
}

fn link(w: &mut World, lid: &str, from: &NodeId, to: &NodeId, to_port: &str) {
    let id = LinkId::new(lid);
    w.edges.insert(
        id.clone(),
        Edge {
            link_id: id.clone(),
            from_node: from.clone(),
            from_port: CanonStr::new("out"),
            to_node: to.clone(),
            to_port: CanonStr::new(to_port),
        },
    );
    w.nodes.get_mut(to).unwrap().inputs.insert(CanonStr::new(to_port), id);
}

fn p2_base() -> (World, NodeId, NodeId, NodeId, NodeId, NodeId) {
    let mut w = World::new(2, 0);
    let n1 = box_n(&mut w, "n1", 0, 0, 0, 1000, 1000, 200);
    let n2 = box_n(&mut w, "n2", 1000, 0, 0, 1000, 1000, 400);
    let n3 = actor_n(&mut w, "n3", 500, 500, 200);
    let n4 = move_n(&mut w, "n4", 500, 0, 300, 100);
    let n5 = goal_n(&mut w, "n5", 1200, 300, 400, 600, 400, 100, 3);
    w.rebuild_derived();
    w.recompute_hash();
    (w, n1, n2, n3, n4, n5)
}

fn fail_detail(o: &vibeloom_game::CheckOutcome) -> String {
    assert!(!o.passed, "期望 FAIL 但 PASS");
    o.detail.clone().unwrap_or_default()
}

#[test]
fn actor_state_and_support_box() {
    let (w, n1, n2, n3, _, _) = p2_base();
    let st = actor_state(&w, &n3).unwrap();
    assert_eq!((st.x, st.y, st.z), (500, 500, 200));
    assert!(st.grounded);
    assert_eq!(st.support_box, Some(n1));
    // 位置不存在 / 类型不符
    assert_eq!(actor_state(&w, &NodeId::new("nX")).unwrap_err(), VlimoError::NodeNotFound);
    assert_eq!(actor_state(&w, &n2).unwrap_err(), VlimoError::ParamType);
}

/// T-P2-07：未绑定 / 绑定到非 Actor 的 MoveRule → `reach_goal` FAIL `invalid_binding:<move_id>`。
#[test]
fn t_p2_07_invalid_binding_exposed_by_reach_goal() {
    let (w, n1, _, _, n4, _) = p2_base();
    // 未绑定
    assert_eq!(fail_detail(&reach_goal(&w)), format!("invalid_binding:{}", n4.as_str()));
    assert!(plan_tick(&w).unwrap().is_empty(), "未绑定规则不移动");
    // 绑定到 Box（link 结构合法、语义无效）
    let mut w2 = w.clone();
    link(&mut w2, "l1", &n1, &n4, "actor");
    assert_eq!(fail_detail(&reach_goal(&w2)), format!("invalid_binding:{}", n4.as_str()));
    assert!(plan_tick(&w2).unwrap().is_empty(), "绑定到 Box 的规则不移动");
}

/// T-P2-13：0 个 / 2 个 Actor 的语义（规则不移动；no_penetration 不要求唯一 Actor）。
#[test]
fn t_p2_13_actor_cardinality() {
    // 0 个 Actor
    let mut w = World::new(2, 0);
    box_n(&mut w, "n1", 0, 0, 0, 1000, 1000, 200);
    w.rebuild_derived();
    assert_eq!(fail_detail(&reach_goal(&w)), "no_actor");
    assert_eq!(fail_detail(&actor_supported(&w)), "no_actor");
    assert!(no_penetration(&w).passed, "0 Actor → no_penetration PASS");
    // 2 个 Actor
    let (mut w, _, _, _, n4, _) = p2_base();
    let extra = actor_n(&mut w, "n6", 100, 100, 200);
    w.rebuild_derived();
    link(&mut w, "l1", &NodeId::new("n3"), &n4, "actor");
    assert_eq!(fail_detail(&reach_goal(&w)), "actor_count=2");
    assert_eq!(fail_detail(&actor_supported(&w)), "actor_count=2");
    assert!(plan_tick(&w).unwrap().is_empty(), "多 Actor 世界规则不移动");
    let _ = extra;
}

/// T-P2-10：`actor_supported` 悬空 → `unsupported:z=<z>`；落地 → PASS。
#[test]
fn t_p2_10_actor_supported() {
    let (mut w, _, _, n3, _, _) = p2_base();
    assert!(actor_supported(&w).passed, "z=200 == n1.top 且有支撑");
    w.nodes.get_mut(&n3).unwrap().params.insert(CanonStr::new("z"), LeI64::new(150));
    assert_eq!(fail_detail(&actor_supported(&w)), "unsupported:z=150");
    // 顶面对得上但 footprint 不相交 → 仍无支撑
    w.nodes.get_mut(&n3).unwrap().params.insert(CanonStr::new("z"), LeI64::new(200));
    w.nodes.get_mut(&n3).unwrap().params.insert(CanonStr::new("x"), LeI64::new(9000));
    assert_eq!(fail_detail(&actor_supported(&w)), "unsupported:z=200");
}

/// T-P2-11：`goal_grounded`（悬空 / 中心出 Box footprint / 无 Goal）。
#[test]
fn t_p2_11_goal_grounded() {
    let (mut w, _, _, _, _, n5) = p2_base();
    assert!(goal_grounded(&w).passed, "n5 z=400 == n2.top，中心 (1500,500) 在 n2 footprint 内");
    // 中心出界：Goal 移到 x=6000（仍 z=400）
    w.nodes.get_mut(&n5).unwrap().params.insert(CanonStr::new("x"), LeI64::new(6000));
    assert_eq!(fail_detail(&goal_grounded(&w)), "goal_not_on_support:n5");
    // 悬空：z 无对应 top
    w.nodes.get_mut(&n5).unwrap().params.insert(CanonStr::new("x"), LeI64::new(1200));
    w.nodes.get_mut(&n5).unwrap().params.insert(CanonStr::new("z"), LeI64::new(401));
    assert_eq!(fail_detail(&goal_grounded(&w)), "goal_not_on_support:n5");
    // 无 Goal → no_goal
    w.nodes.remove(&n5);
    assert_eq!(fail_detail(&goal_grounded(&w)), "no_goal");
}

/// T-P2-09：`no_penetration` 开区间（贴合 PASS、内嵌 FAIL `penetration:<box_id>`）。
#[test]
fn t_p2_09_no_penetration_boundary() {
    let (mut w, _, _, n3, _, _) = p2_base();
    assert!(no_penetration(&w).passed, "面贴合不算穿透");
    w.nodes.get_mut(&n3).unwrap().params.insert(CanonStr::new("z"), LeI64::new(199));
    assert_eq!(fail_detail(&no_penetration(&w)), "penetration:n1");
}

/// T-P2-12：`reach` 三态（ALREADY_IN_GOAL / REACHED / HORIZON_EXCEEDED）。
#[test]
fn t_p2_12_reach_three_states() {
    let (mut w, _, _, n3, n4, n5) = p2_base();
    let a = link_setup(&mut w, &n3, &n4);
    // REACHED：从 (500,500,200) 起第 2 步落入 goal（第 1 步 (1000,500,400) 尚未进区）
    let r = reach(&w, &n3, &n5).unwrap();
    assert!(r.reachable);
    assert_eq!(r.reached_tick, Some(2));
    assert_eq!(r.reason.as_str(), "REACHED");
    assert_eq!(r.ticks_simulated, 2);
    assert_eq!((r.final_x, r.final_y, r.final_z), (1500, 500, 400));
    assert_eq!(r.horizon, 3);
    // ALREADY_IN_GOAL（第 0 步已在区）
    let mut w2 = w.clone();
    w2.nodes.get_mut(&n3).unwrap().params.insert(CanonStr::new("x"), LeI64::new(1500));
    w2.nodes.get_mut(&n3).unwrap().params.insert(CanonStr::new("z"), LeI64::new(400));
    let r2 = reach(&w2, &n3, &n5).unwrap();
    assert!(r2.reachable);
    assert_eq!(r2.reached_tick, Some(0));
    assert_eq!(r2.ticks_simulated, 0);
    assert_eq!(r2.reason.as_str(), "ALREADY_IN_GOAL");
    // HORIZON_EXCEEDED（horizon=1 无法到达；规则仍生效但只跑 1 步）
    let mut w3 = w.clone();
    w3.nodes.get_mut(&n5).unwrap().params.insert(CanonStr::new("horizon"), LeI64::new(1));
    let r3 = reach(&w3, &n3, &n5).unwrap();
    assert!(!r3.reachable);
    assert_eq!(r3.reached_tick, None);
    assert_eq!(r3.reason.as_str(), "HORIZON_EXCEEDED");
    assert_eq!(r3.ticks_simulated, 1);
    assert_eq!((r3.final_x, r3.final_z), (1000, 400));
    let _ = a;
    // 类型/存在性错误
    assert_eq!(reach(&w, &n4, &n5).unwrap_err(), VlimoError::ParamType);
    assert_eq!(reach(&w, &NodeId::new("zz"), &n5).unwrap_err(), VlimoError::NodeNotFound);
}

fn link_setup(w: &mut World, actor: &NodeId, rule: &NodeId) -> LinkId {
    link(w, "l1", actor, rule, "actor");
    w.rebuild_derived();
    LinkId::new("l1")
}

/// `reach_goal` 空真（无 Goal）+ 绑定有效 PASS。
#[test]
fn reach_goal_empty_goals_is_vacuously_true() {
    let (mut w, _, _, n3, n4, n5) = p2_base();
    w.nodes.remove(&n5);
    let _ = link_setup(&mut w, &n3, &n4);
    assert!(reach_goal(&w).passed, "0 个 Goal → PASS（空真）");
    // 加上 Goal 后可达
    let (mut w2, _, _, n3, n4, _) = p2_base();
    let _ = link_setup(&mut w2, &n3, &n4);
    assert!(reach_goal(&w2).passed, "n5 可达 → PASS");
}

/// T-P2-22：多条 MoveRule 按 NodeId 升序依次叠加（前一条结果作为后一条输入）。
#[test]
fn t_p2_22_multiple_rules_applied_in_node_id_order() {
    let (mut w, _, _, n3, _, _) = p2_base();
    // n4: dx=500；n6: dx=250（升序：n4 → n6）
    let n6 = move_n(&mut w, "n6", 250, 0, 300, 0);
    w.rebuild_derived();
    link(&mut w, "l1", &n3, &NodeId::new("n4"), "actor");
    link(&mut w, "l2", &n3, &n6, "actor");
    let moves = plan_tick(&w).unwrap();
    assert_eq!(moves.len(), 1);
    // 500+500=1000（z=400）后 +250 → 1250（z 仍 400，footprint 相交 n2）
    assert_eq!((moves[0].x, moves[0].y, moves[0].z), (1250, 500, 400));
    // rollout 与之同源：两条规则叠加后第 1 tick 即 (1250,500,400)，落入 goal（x∈[1200,1800)）
    let rep = reach(&w, &n3, &NodeId::new("n5")).unwrap();
    assert_eq!((rep.final_x, rep.final_y, rep.final_z), (1250, 500, 400));
    assert!(rep.reachable, "两条规则叠加后 1 tick 落入 goal");
    assert_eq!(rep.reached_tick, Some(1));
    assert_eq!(rep.reason.as_str(), "REACHED");
    // 一次 step 后与 rollout 第 1 步一致
    let mut w2 = w.clone();
    vibeloom_world::apply_actor_moves(&mut w2, &moves).unwrap();
    let st = actor_state(&w2, &n3).unwrap();
    assert_eq!((st.x, st.y, st.z), (1250, 500, 400));
}
