//! 语义查询面（SQ-Q1/Q2）：**只读**（全 `&self`，零 `&mut World`）、零副作用
//! （不消费预算、不写事件、不落盘、不改 hash）——docs/43 §2.1。
use crate::Contract;
use vibeloom_world::{NodeId, VlimoError};
pub use vibeloom_game::{ActorState, ReachReport};

pub trait SemanticApi {
    /// SQ-Q1：只读语义查询——Actor 当前几何/支撑状态。
    fn actor_state(&self, actor: &NodeId) -> Result<ActorState, VlimoError>;
    /// SQ-Q2：只读语义查询——从当前状态做纯函数 rollout 的可达性报告。
    fn reach(&self, actor: &NodeId, goal: &NodeId) -> Result<ReachReport, VlimoError>;
}

impl SemanticApi for Contract {
    fn actor_state(&self, actor: &NodeId) -> Result<ActorState, VlimoError> {
        vibeloom_game::state::actor_state(&self.world, actor)
    }

    fn reach(&self, actor: &NodeId, goal: &NodeId) -> Result<ReachReport, VlimoError> {
        vibeloom_game::reach::reach(&self.world, actor, goal)
    }
}
