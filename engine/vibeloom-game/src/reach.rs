//! 可达性 rollout（SQ-Q2 / SQ-01 共用）：**纯函数**，不应用 pending、不推进 tick、
//! 不写事件、不耗预算、不改 World（docs/41 §4.4）。
//!
//! 与 SIM 同源：
//! - 移动只调用 `rules::step_actor_once`（唯一移动规则实现）；
//! - 仅当世界 Actor 数 == 1 时规则步进生效（0 个或 ≥2 个 Actor → 不移动）；
//! - 多条 `MoveRule` 按 `NodeId` 升序依次施加，前一条结果作为后一条输入。
//!
//! 第 0 步先判 Goal 是否含当前 Actor 底面中心（`ALREADY_IN_GOAL`），随后最多 `horizon` tick。
use serde::{Deserialize, Serialize};
use vibeloom_world::{CanonStr, NodeId, NodeType, VlimoError, World};
use crate::rules::{step_actor_once, valid_rules};
use crate::state::{self, HORIZON_MAX, HORIZON_MIN};

pub const REASON_ALREADY_IN_GOAL: &str = "ALREADY_IN_GOAL";
pub const REASON_REACHED: &str = "REACHED";
pub const REASON_HORIZON_EXCEEDED: &str = "HORIZON_EXCEEDED";

/// SQ-Q2 返回：可达性报告（纯瞬态，不入 World/快照/哈希）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReachReport {
    pub reachable: bool,
    /// `ALREADY_IN_GOAL` → Some(0)；`REACHED` → Some(t)；未达 → None
    pub reached_tick: Option<u32>,
    pub horizon: u32,
    pub ticks_simulated: u32,
    pub final_x: i64,
    pub final_y: i64,
    pub final_z: i64,
    pub reason: CanonStr,
}

/// 从当前状态做纯函数 rollout（不写状态、不落盘、不消耗预算）。
pub fn reach(world: &World, actor: &NodeId, goal: &NodeId) -> Result<ReachReport, VlimoError> {
    let actor_node = world.nodes.get(actor).ok_or(VlimoError::NodeNotFound)?;
    if actor_node.kind != NodeType::Actor {
        return Err(VlimoError::ParamType);
    }
    let goal_node = world.nodes.get(goal).ok_or(VlimoError::NodeNotFound)?;
    if goal_node.kind != NodeType::Goal {
        return Err(VlimoError::ParamType);
    }
    let horizon_i = state::param(goal_node, "horizon")?;
    if !(HORIZON_MIN..=HORIZON_MAX).contains(&horizon_i) {
        return Err(VlimoError::ParamType);
    }
    let horizon = horizon_i as u32;

    let radius = state::param(actor_node, "radius")?;
    let height = state::param(actor_node, "height")?;
    let mut x = state::param(actor_node, "x")?;
    let mut y = state::param(actor_node, "y")?;
    let mut z = state::param(actor_node, "z")?;

    let region = state::goal_aabb(goal_node)?;
    let boxes = state::box_list(world)?;
    let unique_actor = state::actor_ids(world).len() == 1;
    let rules = if unique_actor { valid_rules(world, actor)? } else { Vec::new() };

    // 第 0 步：当前是否已在目标区
    if region.contains_point_lc(x as i128, y as i128, z as i128) {
        return Ok(ReachReport {
            reachable: true,
            reached_tick: Some(0),
            horizon,
            ticks_simulated: 0,
            final_x: x,
            final_y: y,
            final_z: z,
            reason: CanonStr::new(REASON_ALREADY_IN_GOAL),
        });
    }

    for t in 1..=horizon {
        for rule in &rules {
            let out = step_actor_once(&boxes, x, y, z, radius, height, rule)?;
            x = out.x;
            y = out.y;
            z = out.z;
        }
        if region.contains_point_lc(x as i128, y as i128, z as i128) {
            return Ok(ReachReport {
                reachable: true,
                reached_tick: Some(t),
                horizon,
                ticks_simulated: t,
                final_x: x,
                final_y: y,
                final_z: z,
                reason: CanonStr::new(REASON_REACHED),
            });
        }
    }

    Ok(ReachReport {
        reachable: false,
        reached_tick: None,
        horizon,
        ticks_simulated: horizon,
        final_x: x,
        final_y: y,
        final_z: z,
        reason: CanonStr::new(REASON_HORIZON_EXCEEDED),
    })
}
