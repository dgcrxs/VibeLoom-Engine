//! SQ-01~04 跨域不变量判据（纯函数，任意 tick 可调、零副作用、不落事件）。
//!
//! | 规则 | 判定 | FAIL detail（按优先级） |
//! |---|---|---|
//! | `reach_goal` | 唯一 Actor + 每个 Goal rollout 可达 | `no_actor` / `actor_count=<N>` /
//!   `invalid_binding:<move_id>` / `not_reached:<goal_id>:<reason>` / `overflow` |
//! | `actor_supported` | 唯一 Actor 底面 z == 某 Box top 且 footprint 相交 | `no_actor` /
//!   `actor_count=<N>` / `unsupported:z=<z>` |
//! | `no_penetration` | 每个 Actor AABB 与任意 Box 开区间无相交 | `penetration:<box_id>` |
//! | `goal_grounded` | 每个 Goal z == 某 Box top 且中心落其 footprint | `no_goal` /
//!   `goal_not_on_support:<goal_id>` |
//!
//! `reason` 词表（`reach_goal` detail 内）：`ALREADY_IN_GOAL | REACHED | HORIZON_EXCEEDED`。
use vibeloom_geom::Aabb;
use vibeloom_world::{VlimoError, World};
use crate::reach::reach;
use crate::state;

/// 判据结果（`detail` 为词表字符串，属展示语义，非判别式枚举）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckOutcome {
    pub passed: bool,
    pub detail: Option<String>,
}

impl CheckOutcome {
    pub fn pass() -> Self {
        Self { passed: true, detail: None }
    }
    pub fn fail(detail: impl Into<String>) -> Self {
        Self { passed: false, detail: Some(detail.into()) }
    }
}

/// SQ-01 `reach_goal`。
pub fn reach_goal(world: &World) -> CheckOutcome {
    let actors = state::actor_ids(world);
    if actors.is_empty() {
        return CheckOutcome::fail("no_actor");
    }
    if actors.len() > 1 {
        return CheckOutcome::fail(format!("actor_count={}", actors.len()));
    }
    let actor = &actors[0];
    // MoveRule 按 NodeId 升序，首条绑定无效即暴露配置错误
    for mid in state::move_rule_ids(world) {
        if state::binding_actor(world, &mid).is_none() {
            return CheckOutcome::fail(format!("invalid_binding:{}", mid.as_str()));
        }
    }
    for gid in state::goal_ids(world) {
        match reach(world, actor, &gid) {
            Ok(rep) => {
                if !rep.reachable {
                    return CheckOutcome::fail(format!(
                        "not_reached:{}:{}",
                        gid.as_str(),
                        rep.reason.as_str()
                    ));
                }
            }
            Err(VlimoError::EvalError) => return CheckOutcome::fail("overflow"),
            Err(_) => return CheckOutcome::fail("overflow"),
        }
    }
    CheckOutcome::pass()
}

/// SQ-02 `actor_supported`。
pub fn actor_supported(world: &World) -> CheckOutcome {
    let actors = state::actor_ids(world);
    if actors.is_empty() {
        return CheckOutcome::fail("no_actor");
    }
    if actors.len() > 1 {
        return CheckOutcome::fail(format!("actor_count={}", actors.len()));
    }
    let node = match world.nodes.get(&actors[0]) {
        Some(n) => n,
        None => return CheckOutcome::fail("no_actor"),
    };
    let (x, y, z, radius, height) = match (
        state::param(node, "x"),
        state::param(node, "y"),
        state::param(node, "z"),
        state::param(node, "radius"),
        state::param(node, "height"),
    ) {
        (Ok(x), Ok(y), Ok(z), Ok(r), Ok(h)) => (x, y, z, r, h),
        _ => return CheckOutcome::fail("no_actor"),
    };
    let boxes = match state::collect_boxes(world) {
        Ok(b) => b,
        Err(_) => return CheckOutcome::fail("no_actor"),
    };
    let actor_aabb = Aabb::from_actor(radius as i128, height as i128, x as i128, y as i128, z as i128);
    let supported = boxes
        .iter()
        .any(|(_, b)| b.top() == z as i128 && actor_aabb.footprint_overlaps(b));
    if supported {
        CheckOutcome::pass()
    } else {
        CheckOutcome::fail(format!("unsupported:z={z}"))
    }
}

/// SQ-03 `no_penetration`（开区间；面贴合允许；0 个 Actor → PASS）。
pub fn no_penetration(world: &World) -> CheckOutcome {
    let boxes = match state::collect_boxes(world) {
        Ok(b) => b,
        Err(_) => return CheckOutcome::pass(),
    };
    for aid in state::actor_ids(world) {
        let node = match world.nodes.get(&aid) {
            Some(n) => n,
            None => continue,
        };
        let (x, y, z, radius, height) = match (
            state::param(node, "x"),
            state::param(node, "y"),
            state::param(node, "z"),
            state::param(node, "radius"),
            state::param(node, "height"),
        ) {
            (Ok(x), Ok(y), Ok(z), Ok(r), Ok(h)) => (x, y, z, r, h),
            _ => continue,
        };
        let actor_aabb =
            Aabb::from_actor(radius as i128, height as i128, x as i128, y as i128, z as i128);
        for (bid, b) in &boxes {
            if actor_aabb.overlaps_open(b) {
                return CheckOutcome::fail(format!("penetration:{}", bid.as_str()));
            }
        }
    }
    CheckOutcome::pass()
}

/// SQ-04 `goal_grounded`（Goal 底面 z == 某 Box top，且中心落该 Box footprint 左闭右开）。
pub fn goal_grounded(world: &World) -> CheckOutcome {
    let goals = state::goal_ids(world);
    if goals.is_empty() {
        return CheckOutcome::fail("no_goal");
    }
    let boxes = match state::collect_boxes(world) {
        Ok(b) => b,
        Err(_) => return CheckOutcome::fail("no_goal"),
    };
    for gid in goals {
        let Some(node) = world.nodes.get(&gid) else {
            return CheckOutcome::fail(format!("goal_not_on_support:{}", gid.as_str()));
        };
        let region = match state::goal_aabb(node) {
            Ok(r) => r,
            Err(_) => return CheckOutcome::fail(format!("goal_not_on_support:{}", gid.as_str())),
        };
        let cx = region.center_x();
        let cy = region.center_y();
        let gz = region.min[2];
        let supported = boxes
            .iter()
            .any(|(_, b)| b.top() == gz && b.contains_xy_lc(cx, cy));
        if !supported {
            return CheckOutcome::fail(format!("goal_not_on_support:{}", gid.as_str()));
        }
    }
    CheckOutcome::pass()
}
