//! vibeloom-video：P3 时间轴与帧求值领域 crate（**只读观察者**，docs/51 / docs/52 §2）。
//!
//! 三条铁律（docs/52 §2.4）：
//! 1. **零独立状态**：无全局量、无线程局部、无锁、无缓存；参数唯一驻留 `World.nodes[*].params`。
//! 2. **纯函数进出**：全部 `fn(&World, …) -> Result<纯数据, VlimoError>`，**绝不接收 `&mut World`**。
//! 3. **确定性**：无壁钟/随机/哈希容器/浮点；遍历一律 `BTreeMap`（`NodeId` 字节序）。
//!
//! 只读保证（docs/51 §3.1）：不改 `world.bin` / 事件 / `hash` / `tick` / `rng` / `eval_mode` /
//! `pending_commands`；不消费预算；不读壁钟。
pub mod binding;
pub mod checks;
pub mod eval;
pub mod export;
pub mod frame;
pub mod frustum;
pub mod time;

pub use binding::camera_binding_of;
pub use checks::{camera_clear, camera_track_clear, keyframe_monotonic, view_target_framed, CheckOutcome};
pub use eval::{camera_output, compositor_output, keyframe_output};
pub use export::{assemble_seq_hash, frame_hashes_of};
pub use frame::{
    export_sequence, frame_at, frame_hash_of, seq_hash_of, Frame, FrameProjection, FrameSequence,
    FRAME_DOMAIN_SEP, SEQ_DOMAIN_SEP,
};
pub use frustum::{axis_of, box_center, in_view, in_view_point};
pub use time::{base_pose, keyframes_of, pose_at, KeyframePose};
