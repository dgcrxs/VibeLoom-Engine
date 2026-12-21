//! 移动规则核心（唯一实现）：纯整数 AABB 步进。
//!
//! 口径（docs/40 §2.2 / docs/42 §3.3，写死不得调换）：
//! 1. `x' = x + dx`，`y' = y + dy`（checked，且必须可表示 i64，否则 `EVAL_ERROR`）。
//! 2. 上台阶：候选 footprint 相交的 Box 中，取 `z < top <= z + step_max` 的最大 `top` 为 `z_up`。
//! 3. 穿透：候选 `(x', y', z_up)` 的 Actor AABB 与所有 Box **开区间**相交 → **阻挡**
//!    （x,y,z 全保持原值，不滑移、不落地）。
//! 4. 否则接受 `x',y'`，`z = z_up`；落地修正：`support` = footprint 相交且 `top <= z_up` 的最大 `top`；
//!    有支撑 → `z = max(support, z_up - fall_dz)`；无支撑 → `z = max(Z_FLOOR, z_up - fall_dz)`。
//!
//! SIM（`plan_tick`）与 rollout（`reach`）**共用** `step_actor_once`（docs/41 §4.4），
//! 保证"查询 = 不变量 = 模拟"三者同源。
use vibeloom_geom::{step_up_allowed, Aabb};
use vibeloom_world::{ActorMove, NodeId, VlimoError, World};
use crate::state::{self, RuleParams, Z_FLOOR};

/// 单条规则对单 Actor 施压一次的结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MoveOutcome {
    pub x: i64,
    pub y: i64,
    pub z: i64,
    /// true = 被阻挡（值等于输入，未位移）。
    pub blocked: bool,
}

/// 唯一移动规则实现（纯函数，无状态、无副作用）。
pub fn step_actor_once(
    boxes: &[Aabb],
    x: i64,
    y: i64,
    z: i64,
    radius: i64,
    height: i64,
    rule: &RuleParams,
) -> Result<MoveOutcome, VlimoError> {
    let xi = x as i128;
    let yi = y as i128;
    let zi = z as i128;
    let r = radius as i128;
    let h = height as i128;
    let step = rule.step_max as i128;
    let fall = rule.fall_dz as i128;

    // 1. 候选坐标（i128 checked；结果须可表示 i64）
    let xc = xi.checked_add(rule.dx as i128).ok_or(VlimoError::EvalError)?;
    let yc = yi.checked_add(rule.dy as i128).ok_or(VlimoError::EvalError)?;
    let x_out = i64::try_from(xc).map_err(|_| VlimoError::EvalError)?;
    let y_out = i64::try_from(yc).map_err(|_| VlimoError::EvalError)?;

    // 2. 上台阶（闭右端）：候选 footprint 相交的 Box 中取最大 top ∈ (z, z+step_max]
    let cand_footprint = Aabb::from_actor(r, h, xc, yc, zi);
    let mut z_up = zi;
    for b in boxes {
        if cand_footprint.footprint_overlaps(b) {
            let top = b.top();
            if step_up_allowed(zi, top, step) && top > z_up {
                z_up = top;
            }
        }
    }

    // 3. 穿透（开区间；面贴合不算）→ 阻挡：位置全保持原值
    let cand = Aabb::from_actor(r, h, xc, yc, z_up);
    if boxes.iter().any(|b| cand.overlaps_open(b)) {
        return Ok(MoveOutcome { x, y, z, blocked: true });
    }

    // 4. 接受 (x',y',z_up) + 落地修正
    let mut support: Option<i128> = None;
    for b in boxes {
        if cand_footprint.footprint_overlaps(b) {
            let top = b.top();
            if top <= z_up {
                support = Some(match support {
                    Some(s) => {
                        if s > top {
                            s
                        } else {
                            top
                        }
                    }
                    None => top,
                });
            }
        }
    }
    let dropped = z_up.checked_sub(fall).ok_or(VlimoError::EvalError)?;
    let z_new = match support {
        Some(s) => {
            if s > dropped {
                s
            } else {
                dropped
            }
        }
        None => {
            let floor = Z_FLOOR as i128;
            if dropped > floor {
                dropped
            } else {
                floor
            }
        }
    };
    let z_out = i64::try_from(z_new).map_err(|_| VlimoError::EvalError)?;

    Ok(MoveOutcome {
        x: x_out,
        y: y_out,
        z: z_out,
        blocked: false,
    })
}

/// SIM tick 的规则步进计划（纯函数：不写 World）。
///
/// - 仅当世界 **Actor 数 == 1** 时生效（0 个或 ≥2 个 → 返回空，语义与 rollout 一致）。
/// - 有效绑定的 `MoveRule` 按 `NodeId` 升序依次施压一次，前一条结果作为后一条输入。
/// - 绑定无效的规则被跳过（不报错；由 SQ-01 `invalid_binding:<nid>` 暴露）。
/// - 任一条 `Err` → 整 tick 失败（`EVAL_ERROR`，由调用方回滚）。
pub fn plan_tick(world: &World) -> Result<Vec<ActorMove>, VlimoError> {
    let actors = state::actor_ids(world);
    if actors.len() != 1 {
        return Ok(Vec::new());
    }
    let actor_id = actors[0].clone();
    let boxes = state::box_list(world)?;
    let rules = valid_rules(world, &actor_id)?;
    if rules.is_empty() {
        return Ok(Vec::new());
    }
    let node = world.nodes.get(&actor_id).ok_or(VlimoError::NodeNotFound)?;
    let radius = state::param(node, "radius")?;
    let height = state::param(node, "height")?;
    let mut x = state::param(node, "x")?;
    let mut y = state::param(node, "y")?;
    let mut z = state::param(node, "z")?;
    for rule in &rules {
        let out = step_actor_once(&boxes, x, y, z, radius, height, rule)?;
        x = out.x;
        y = out.y;
        z = out.z;
    }
    Ok(vec![ActorMove { node_id: actor_id, x, y, z }])
}

/// 该 Actor 的有效规则（按 MoveRule 的 `NodeId` 升序）：绑定必须指向 `actor_id`。
pub fn valid_rules(world: &World, actor_id: &NodeId) -> Result<Vec<RuleParams>, VlimoError> {
    let mut out = Vec::new();
    for mid in state::move_rule_ids(world) {
        if state::binding_actor(world, &mid).as_ref() != Some(actor_id) {
            continue;
        }
        let node = world.nodes.get(&mid).ok_or(VlimoError::NodeNotFound)?;
        out.push(state::rule_params(node)?);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use vibeloom_geom::Aabb;

    fn r(dx: i64, dy: i64, step_max: i64, fall_dz: i64) -> RuleParams {
        RuleParams { dx, dy, step_max, fall_dz }
    }

    /// docs/40 §4.4：tick=2 步进 — (500,500,200) → (1000,500,400)（上台阶到 P2 顶面 400）。
    #[test]
    fn step_up_then_ground_on_p2() {
        let boxes = vec![
            Aabb::from_box(0, 0, 0, 1000, 1000, 200),
            Aabb::from_box(1000, 0, 0, 1000, 1000, 400),
        ];
        let out = step_actor_once(&boxes, 500, 500, 200, 200, 800, &r(500, 0, 300, 100)).unwrap();
        assert_eq!((out.x, out.y, out.z), (1000, 500, 400));
        assert!(!out.blocked);
    }

    /// docs/40 §4.4：tick=3 — 无更高顶面 → 保持 z=400；tick=4（P2 顶面 700）→ (2000,500,700)。
    #[test]
    fn step_flat_then_step_up_to_700() {
        let boxes = vec![
            Aabb::from_box(0, 0, 0, 1000, 1000, 200),
            Aabb::from_box(1000, 0, 0, 1000, 1000, 400),
        ];
        let out = step_actor_once(&boxes, 1000, 500, 400, 200, 800, &r(500, 0, 300, 100)).unwrap();
        assert_eq!((out.x, out.y, out.z), (1500, 500, 400));

        let boxes2 = vec![
            Aabb::from_box(0, 0, 0, 1000, 1000, 200),
            Aabb::from_box(1000, 0, 300, 1000, 1000, 400),
        ];
        let out2 = step_actor_once(&boxes2, 1500, 500, 400, 200, 800, &r(500, 0, 300, 100)).unwrap();
        assert_eq!((out2.x, out2.y, out2.z), (2000, 500, 700), "top-z==step_max 闭区间恰好命中");
    }

    /// T-P2-08：top - z == step_max 可上；== step_max + 1 不可上（阻挡，位置不变）。
    #[test]
    fn step_max_boundary_closed_and_blocked() {
        // step_max=300, box top=500, z=200 → 恰好可上
        let boxes_ok = vec![Aabb::from_box(100, 0, 0, 1000, 1000, 500)];
        let out = step_actor_once(&boxes_ok, 0, 300, 200, 100, 800, &r(100, 0, 300, 50)).unwrap();
        assert_eq!((out.x, out.y, out.z), (100, 300, 500), "top-z==step_max 可上");
        // z=199 → top-z=301 == step_max+1 → 不可上 → 以 z_up=199 撞墙 → 阻挡且位置不变
        let out2 = step_actor_once(&boxes_ok, 0, 300, 199, 100, 800, &r(100, 0, 300, 50)).unwrap();
        assert!(out2.blocked);
        assert_eq!((out2.x, out2.y, out2.z), (0, 300, 199), "阻挡：位置完全不变");
    }

    /// T-P2-09：Actor 在 Box 顶面贴合（z == top）不穿透；z = top-1 且 footprint 相交 → 穿透。
    #[test]
    fn penetration_boundary_open_interval() {
        let boxes = vec![Aabb::from_box(0, 0, 0, 1000, 1000, 200)];
        // z=200 == top，贴合不穿透 → 移动被接受；仍被 Box 顶面支撑 → z 保持 200
        let out = step_actor_once(&boxes, 300, 500, 200, 100, 800, &r(100, 0, 0, 100)).unwrap();
        assert!(!out.blocked);
        assert_eq!((out.x, out.z), (400, 200));
        // z=199 落在 Box 内部（footprint 相交）→ 穿透 → 阻挡
        let blocked = step_actor_once(&boxes, 300, 500, 199, 100, 800, &r(100, 0, 0, 100)).unwrap();
        assert!(blocked.blocked);
        assert_eq!((blocked.x, blocked.y, blocked.z), (300, 500, 199));
    }

    /// T-P2-23：无支撑持续下坠，z 停在 Z_FLOOR；有支撑时不得穿入支撑面。
    #[test]
    fn fall_clamps_to_floor_and_support() {
        let mut z = 100i64;
        let rule = r(0, 0, 0, 100_000_000);
        for _ in 0..20 {
            let out = step_actor_once(&[], 0, 0, z, 10, 10, &rule).unwrap();
            z = out.z;
        }
        assert_eq!(z, Z_FLOOR, "无支撑下坠必须夹在 Z_FLOOR");
        // 有支撑：z_up=500，support=500，fall_dz=1000 → max(500, 500-1000= -500) = 500（不穿入支撑面）
        let boxes = vec![Aabb::from_box(0, 0, 0, 1000, 1000, 500)];
        let out = step_actor_once(&boxes, 500, 500, 500, 10, 10, &r(0, 0, 0, 1000)).unwrap();
        assert_eq!(out.z, 500);
    }

    /// 溢出：dx = i64::MAX → EVAL_ERROR（禁回绕/截断）
    #[test]
    fn overflow_returns_eval_error() {
        let boxes = vec![Aabb::from_box(0, 0, 0, 1000, 1000, 200)];
        let err = step_actor_once(&boxes, 500, 500, 200, 200, 800, &r(i64::MAX, 0, 300, 100)).unwrap_err();
        assert_eq!(err, VlimoError::EvalError);
    }
}
