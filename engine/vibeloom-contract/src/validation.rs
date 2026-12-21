//! 验证面：纯函数断言，任意 tick 可调、零副作用（docs/26 §4.3, docs/43 §2.2/§三, docs/54 §二.2/§三）。
//!
//! - 规则集**条件扩展**：`validate`（不带规则名）恒跑 v0.1 三条；**当且仅当**
//!   `World::has_p2_nodes()`（已应用节点，单一判定源 docs/45 C-02）时追加 SQ-01~04；
//!   **当且仅当** `World::has_p3_nodes()`（docs/54 §2.2）时再追加 SQ-05~08（最多 11 条）。
//! - 显式 `--rule <SQ-xx>` 无条件执行；世界无 P2 节点 → `FAIL("not_applicable")`（不报错）。
//! - 未知规则名 → `ERR_SCHEMA_INVALID`（与 v0.1 一致）。
//! - **不写事件**（保持纯函数、事件条数不变，docs/41 A-41-02）。
use serde::{Deserialize, Serialize};
use vibeloom_world::{CanonStr, ValidateResult, VlimoError, World};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValidationResult {
    pub rule: CanonStr,
    pub result: ValidateResult,
    pub detail: Option<CanonStr>,
}

pub trait ValidationApi {
    fn validate(world: &World) -> Result<Vec<ValidationResult>, VlimoError>;
    fn validate_rule(world: &World, rule: &CanonStr) -> Result<ValidationResult, VlimoError>;
}

/// v0.1 三条（顺序固定，行为不变）。
pub const RULES_V01: &[&str] = &["acyclic", "no_dangling_port", "no_detached_state"];
/// P2 跨域不变量四条（顺序固定）。
pub const RULES_P2: &[&str] = &["reach_goal", "actor_supported", "no_penetration", "goal_grounded"];
/// P3 时间轴/视频不变量四条（顺序固定，docs/54 §2.2）。
pub const RULES_P3: &[&str] = &["camera_clear", "camera_track_clear", "keyframe_monotonic", "view_target_framed"];
/// 兼容别名（等价于 `RULES_V01`）。
pub const RULES: &[&str] = RULES_V01;

pub struct Validator;

impl Validator {
    fn outcome(name: &str, world: &World) -> Result<ValidationResult, VlimoError> {
        use vibeloom_game::checks;
        let (result, detail): (ValidateResult, Option<CanonStr>) = match name {
            "reach_goal" => {
                if !world.has_p2_nodes() {
                    (ValidateResult::Fail, Some(CanonStr::new("not_applicable")))
                } else {
                    let o = checks::reach_goal(world);
                    outcome_of(o)
                }
            }
            "actor_supported" => {
                if !world.has_p2_nodes() {
                    (ValidateResult::Fail, Some(CanonStr::new("not_applicable")))
                } else {
                    outcome_of(checks::actor_supported(world))
                }
            }
            "no_penetration" => {
                if !world.has_p2_nodes() {
                    (ValidateResult::Fail, Some(CanonStr::new("not_applicable")))
                } else {
                    outcome_of(checks::no_penetration(world))
                }
            }
            "goal_grounded" => {
                if !world.has_p2_nodes() {
                    (ValidateResult::Fail, Some(CanonStr::new("not_applicable")))
                } else {
                    outcome_of(checks::goal_grounded(world))
                }
            }
            // ---- P3 不变量（SQ-05~08）：无 P3 节点 → FAIL("not_applicable")（不报错） ----
            "camera_clear" => {
                if !world.has_p3_nodes() {
                    (ValidateResult::Fail, Some(CanonStr::new("not_applicable")))
                } else {
                    outcome_of_video(vibeloom_video::checks::camera_clear(world))
                }
            }
            "camera_track_clear" => {
                if !world.has_p3_nodes() {
                    (ValidateResult::Fail, Some(CanonStr::new("not_applicable")))
                } else {
                    outcome_of_video(vibeloom_video::checks::camera_track_clear(world))
                }
            }
            "keyframe_monotonic" => {
                if !world.has_p3_nodes() {
                    (ValidateResult::Fail, Some(CanonStr::new("not_applicable")))
                } else {
                    outcome_of_video(vibeloom_video::checks::keyframe_monotonic(world))
                }
            }
            "view_target_framed" => {
                if !world.has_p3_nodes() {
                    (ValidateResult::Fail, Some(CanonStr::new("not_applicable")))
                } else {
                    outcome_of_video(vibeloom_video::checks::view_target_framed(world))
                }
            }
            "acyclic" => {
                if world.index().has_cycle(world.nodes.len()) {
                    (ValidateResult::Fail, Some(CanonStr::new("dependency cycle detected")))
                } else {
                    (ValidateResult::Pass, None)
                }
            }
            "no_dangling_port" => {
                // 仅判「已声明 inputs 的边是否悬空/错位」；`MoveRule.actor` 属语义必填、结构可选，
                // 缺绑**不**在此报 FAIL（只由 SQ-01 暴露，docs/45 C-03）。
                let mut bad: Vec<String> = Vec::new();
                for (nid, node) in &world.nodes {
                    for (port, lid) in &node.inputs {
                        match world.edges.get(lid) {
                            None => bad.push(format!("{}.{} -> missing {}", nid.as_str(), port.as_str(), lid.as_str())),
                            Some(e) if &e.to_node != nid || &e.to_port != port => {
                                bad.push(format!("{}.{} -> edge mismatch", nid.as_str(), port.as_str()));
                            }
                            _ => {}
                        }
                    }
                }
                if bad.is_empty() {
                    (ValidateResult::Pass, None)
                } else {
                    (ValidateResult::Fail, Some(CanonStr::new(&bad.join("; "))))
                }
            }
            "no_detached_state" => {
                let mut bad: Vec<String> = Vec::new();
                for (lid, e) in &world.edges {
                    if !world.nodes.contains_key(&e.from_node) || !world.nodes.contains_key(&e.to_node) {
                        bad.push(format!("{} detached endpoints", lid.as_str()));
                    }
                }
                for r in world.resources.values() {
                    if r.logical_ref.is_empty() {
                        bad.push(format!("{} empty logical_ref", r.resource_id.as_str()));
                    }
                }
                if bad.is_empty() {
                    (ValidateResult::Pass, None)
                } else {
                    (ValidateResult::Fail, Some(CanonStr::new(&bad.join("; "))))
                }
            }
            _ => return Err(VlimoError::SchemaInvalid),
        };
        Ok(ValidationResult {
            rule: CanonStr::new(name),
            result,
            detail,
        })
    }
}

/// P3 领域 check 结果适配（`vibeloom_video::checks::CheckOutcome` 与 game 同形但独立）。
fn outcome_of_video(o: vibeloom_video::checks::CheckOutcome) -> (ValidateResult, Option<CanonStr>) {
    if o.passed {
        (ValidateResult::Pass, None)
    } else {
        (
            ValidateResult::Fail,
            Some(CanonStr::new(o.detail.as_deref().unwrap_or("unspecified"))),
        )
    }
}

fn outcome_of(o: vibeloom_game::CheckOutcome) -> (ValidateResult, Option<CanonStr>) {
    if o.passed {
        (ValidateResult::Pass, None)
    } else {
        (
            ValidateResult::Fail,
            Some(CanonStr::new(o.detail.as_deref().unwrap_or("unspecified"))),
        )
    }
}

impl ValidationApi for Validator {
    fn validate(world: &World) -> Result<Vec<ValidationResult>, VlimoError> {
        let mut out = Vec::with_capacity(RULES_V01.len() + RULES_P2.len() + RULES_P3.len());
        for r in RULES_V01 {
            out.push(Self::outcome(r, world)?);
        }
        if world.has_p2_nodes() {
            for r in RULES_P2 {
                out.push(Self::outcome(r, world)?);
            }
        }
        if world.has_p3_nodes() {
            for r in RULES_P3 {
                out.push(Self::outcome(r, world)?);
            }
        }
        Ok(out)
    }

    fn validate_rule(world: &World, rule: &CanonStr) -> Result<ValidationResult, VlimoError> {
        Self::outcome(rule.as_str(), world)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vibeloom_world::{LeI64, Node, NodeId, NodeType};
    use std::collections::BTreeMap;

    #[test]
    fn empty_world_all_pass() {
        let w = World::new(1, 0);
        let rs = Validator::validate(&w).unwrap();
        assert_eq!(rs.len(), 3);
        assert!(rs.iter().all(|r| r.result == ValidateResult::Pass));
        assert_eq!(
            Validator::validate_rule(&w, &CanonStr::new("unknown")),
            Err(VlimoError::SchemaInvalid)
        );
    }

    /// v0.1 纯参数化世界：仍只 3 条（回归不变，R-P2-08）；显式 P2 规则 → FAIL not_applicable。
    #[test]
    fn v01_world_still_three_rules_and_p2_rule_not_applicable() {
        let mut w = World::new(2, 0);
        let p = BTreeMap::from([(CanonStr::new("value"), LeI64::new(5))]);
        w.nodes.insert(NodeId::new("n1"), Node::new(NodeId::new("n1"), NodeType::Const, p));
        w.rebuild_derived();
        w.recompute_hash();
        let rs = Validator::validate(&w).unwrap();
        assert_eq!(rs.len(), 3);
        let one = Validator::validate_rule(&w, &CanonStr::new("reach_goal")).unwrap();
        assert_eq!(one.result, ValidateResult::Fail);
        assert_eq!(one.detail.unwrap().as_str(), "not_applicable");
    }

    /// 含 P2 节点世界：`validate` 恒 7 条，规则名顺序 == RULES_V01 ∪ RULES_P2。
    #[test]
    fn p2_world_yields_seven_rules_in_fixed_order() {
        let mut w = World::new(2, 0);
        w.nodes.insert(
            NodeId::new("n1"),
            Node::new(
                NodeId::new("n1"),
                NodeType::Box,
                BTreeMap::from([
                    (CanonStr::new("x"), LeI64::new(0)),
                    (CanonStr::new("y"), LeI64::new(0)),
                    (CanonStr::new("z"), LeI64::new(0)),
                    (CanonStr::new("sx"), LeI64::new(1000)),
                    (CanonStr::new("sy"), LeI64::new(1000)),
                    (CanonStr::new("sz"), LeI64::new(200)),
                ]),
            ),
        );
        w.rebuild_derived();
        w.recompute_hash();
        let rs = Validator::validate(&w).unwrap();
        let names: Vec<&str> = rs.iter().map(|r| r.rule.as_str()).collect();
        assert_eq!(
            names,
            vec![
                "acyclic",
                "no_dangling_port",
                "no_detached_state",
                "reach_goal",
                "actor_supported",
                "no_penetration",
                "goal_grounded"
            ]
        );
        // 无 Actor：reach_goal / actor_supported FAIL(no_actor)；no_penetration PASS；无 Goal → goal_grounded FAIL(no_goal)
        assert_eq!(rs[3].detail.as_ref().map(|d| d.as_str()), Some("no_actor"));
        assert_eq!(rs[4].detail.as_ref().map(|d| d.as_str()), Some("no_actor"));
        assert_eq!(rs[5].result, ValidateResult::Pass);
        assert_eq!(rs[6].detail.as_ref().map(|d| d.as_str()), Some("no_goal"));
    }
}
