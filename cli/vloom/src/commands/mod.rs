pub mod asset;
pub mod bundle;
pub mod frame;
pub mod graph;
pub mod init;
pub mod node;
pub mod preview;
pub mod scene;
pub mod snapshot;
pub mod verify;

use std::collections::BTreeMap;
use std::path::Path;
use vibeloom_contract::Contract;
use vibeloom_world::{CanonStr, LeI64, VlimoError};

pub fn open(root: &Path, seed: Option<i64>, budget: Option<u32>) -> Result<Contract, VlimoError> {
    // SEC-01：绝不直接赋值 c.budget.max_commands，否则绕过 Budget::new 的
    // .min(BUDGET_MAX_COMMANDS=256).max(1) 钳制。Contract::open 内部已用 Budget::new 构造，
    // 这里只负责透传原始值，钳制由唯一的预算构造器保证。
    Contract::open(root, seed.unwrap_or(0) as u64, budget, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SEC-01 回归：CLI 的 --budget 必须经过 Budget::new 钳制，不得直接赋值绕过。
    #[test]
    fn sec01_cli_budget_never_exceeds_hard_limits() {
        for requested in [1u32, 256, 257, 999999, u32::MAX] {
            let root = std::env::temp_dir().join(format!("vloom_sec01_{}_{}", requested, std::process::id()));
            let c = open(&root, Some(0), Some(requested)).unwrap();
            assert!(c.budget.max_commands >= 1 && c.budget.max_commands <= 256,
                "--budget {requested} 突破了 256 上限: {}", c.budget.max_commands);
            assert!(c.budget.max_cost >= 1 && c.budget.max_cost <= 10000,
                "成本上限被突破: {}", c.budget.max_cost);
        }
    }
}

pub fn parse_params(items: &[String]) -> Result<BTreeMap<CanonStr, LeI64>, VlimoError> {
    let mut out = BTreeMap::new();
    for item in items {
        let (k, v) = item.split_once('=').ok_or(VlimoError::ParamType)?;
        if k.is_empty() {
            return Err(VlimoError::ParamType);
        }
        let n: i64 = v.parse().map_err(|_| VlimoError::ParamType)?;
        out.insert(CanonStr::new(k), LeI64::new(n));
    }
    Ok(out)
}
