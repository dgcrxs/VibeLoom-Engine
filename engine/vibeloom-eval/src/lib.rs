//! vibeloom-eval：统一求值器（EDIT 增量重算 + SIM 固定 tick + RENDER trait 预留）。
pub mod edit;
pub mod evaluator;
pub mod render;
pub mod rules;
pub mod sim;

pub use edit::eval_edit;
pub use evaluator::{compute_node, eval_incremental, node_fingerprint, EvalReceipt, StepReceipt, MAX_TICKS, TICK_COST};
pub use render::RenderFrame;
pub use rules::{apply_rules_in_order, RuleTrace};
pub use sim::{step_sim, tick_once, TickFrame};

use vibeloom_world::{LeU32, NodeId, VlimoError, World};

/// 统一求值入口（dispatch by mode；本轮 EDIT/SIM 完整实现，RENDER 预留）。
pub trait EvalApi {
    fn eval(&self, node: Option<&NodeId>) -> Result<EvalReceipt, VlimoError>;
    fn step(&mut self, ticks: LeU32) -> Result<StepReceipt, VlimoError>;
}

/// 在 World 上直接调用的实现（contract 层封装为契约对象）。
pub struct Evaluator;
impl Evaluator {
    pub fn eval(world: &mut World, node: Option<&NodeId>) -> Result<EvalReceipt, VlimoError> {
        eval_edit(world, node)
    }
    pub fn step(world: &mut World, ticks: LeU32) -> Result<StepReceipt, VlimoError> {
        step_sim(world, ticks)
    }
}
