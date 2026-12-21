//! vibeloom-game：P2 游戏域纯函数（节点输出 / 移动规则 / 可达 rollout / 4 条不变量）。
//!
//! 纪律（docs/41 §2.3）：
//! - **零独立状态**：Actor 位置 / 规则 / Goal 参数唯一驻留 `World.nodes[*].params`；
//!   本 crate 无全局/静态可变状态、无缓存，不接收可变 World 引用。
//! - **纯函数进出**：`fn(&World) -> 纯数据` 或 `fn(几何/参数) -> 结果`；状态写入由
//!   `vibeloom_world::apply_actor_moves`（唯一写入口）完成。
//! - **整数口径**：全 i128 中间运算；回写值必须 `i64::try_from` 成功否则 `EVAL_ERROR`；
//!   禁浮点类型与超越函数；禁哈希表容器、壁钟、随机源。
//! - **遍历确定性**：一律按 `NodeId`（BTreeMap 键序）升序。
pub mod checks;
pub mod eval;
pub mod reach;
pub mod rules;
pub mod state;

pub use checks::CheckOutcome;
pub use reach::ReachReport;
pub use state::{ActorState, Z_FLOOR};
