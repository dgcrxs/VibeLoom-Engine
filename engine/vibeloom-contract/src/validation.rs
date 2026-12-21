//! 验证面：纯函数断言，任意 tick 可调、零副作用（docs/26 §4.3）。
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

pub const RULES: &[&str] = &["acyclic", "no_dangling_port", "no_detached_state"];

pub struct Validator;
impl ValidationApi for Validator {
    fn validate(world: &World) -> Result<Vec<ValidationResult>, VlimoError> {
        Ok(RULES
            .iter()
            .map(|r| Self::validate_rule(world, &CanonStr::new(r)).unwrap_or(ValidationResult {
                rule: CanonStr::new(r),
                result: ValidateResult::Fail,
                detail: Some(CanonStr::new("unknown_rule")),
            }))
            .collect())
    }

    fn validate_rule(world: &World, rule: &CanonStr) -> Result<ValidationResult, VlimoError> {
        let (result, detail): (ValidateResult, Option<CanonStr>) = match rule.as_str() {
            "acyclic" => {
                if world.index().has_cycle(world.nodes.len()) {
                    (ValidateResult::Fail, Some(CanonStr::new("dependency cycle detected")))
                } else {
                    (ValidateResult::Pass, None)
                }
            }
            "no_dangling_port" => {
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
            rule: rule.clone(),
            result,
            detail,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vibeloom_world::World;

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
}
