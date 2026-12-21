//! 进程内命令预算与限流（docs/23 Q-04, docs/15 §8）。
//! 本轮不引入 Redis：预算窗口 = 当前 pending_commands 队列。
use vibeloom_world::{CommandStatus, LeU32, VlimoError, World};

pub const BUDGET_MAX_COMMANDS: u32 = 256;
pub const BUDGET_MAX_COST: u32 = 10000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BudgetPolicy {
    Reject,
    Defer,
}

#[derive(Clone, Copy, Debug)]
pub struct Budget {
    pub max_commands: u32,
    pub max_cost: u32,
    pub policy: BudgetPolicy,
}

impl Default for Budget {
    fn default() -> Self {
        Self {
            max_commands: BUDGET_MAX_COMMANDS,
            max_cost: BUDGET_MAX_COST,
            policy: BudgetPolicy::Reject,
        }
    }
}

impl Budget {
    pub fn new(max_commands: u32, max_cost: u32) -> Self {
        Self {
            max_commands: max_commands.min(BUDGET_MAX_COMMANDS).max(1),
            max_cost: max_cost.min(BUDGET_MAX_COST).max(1),
            policy: BudgetPolicy::Reject,
        }
    }

    pub fn check(&self, world: &World, extra_cost: u32) -> Result<(), VlimoError> {
        let pending: Vec<_> = world
            .pending_commands
            .values()
            .filter(|c| c.status == CommandStatus::Pending)
            .collect();
        let count = pending.len() as u32;
        let cost: u32 = pending.iter().fold(0u32, |acc, c| acc.saturating_add(c.cost.value()));
        if count >= self.max_commands || cost.saturating_add(extra_cost) > self.max_cost {
            return Err(match self.policy {
                BudgetPolicy::Reject => VlimoError::BudgetExceeded,
                BudgetPolicy::Defer => VlimoError::BudgetQueued,
            });
        }
        Ok(())
    }

    pub fn max_commands_code(self) -> LeU32 {
        LeU32::new(self.max_commands)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vibeloom_world::{CmdId, Command, CommandKind, CommandPayload, LeU64};

    #[test]
    fn budget_limits() {
        let mut w = World::new(1, 0);
        let b = Budget::new(2, 5);
        assert_eq!(b.check(&w, 5), Ok(()));
        for i in 0..2 {
            let id = CmdId::new(&format!("c{}", i + 1));
            w.pending_commands.insert(id.clone(), Command::new(
                id, CommandKind::SetParam,
                CommandPayload::SetParam { node_id: vibeloom_world::NodeId::new("n1"), key: vibeloom_world::CanonStr::new("value"), value: 1.into() },
                LeU64::new(0), 2,
            ));
        }
        assert_eq!(b.check(&w, 1), Err(VlimoError::BudgetExceeded));
    }
}
