//! vibeloom-world：状态主权内核。
//! 图/节点/依赖/RNG/tick/待处理命令/事件/canonical 投影/哈希/SplitMix64。
pub mod codec;
pub mod error;
pub mod events;
pub mod graph;
pub mod hash;
pub mod rng;
pub mod snapshot;
pub mod txn;
pub mod types;
pub mod world;

pub use codec::{CanonStr, LeI128, LeI64, LeU32, LeU64};
pub use error::VlimoError;
pub use events::{EventJson, EventLog};
pub use graph::GraphIndex;
pub use hash::{compute_chain_hash, compute_logical_hash, genesis_hash, DOMAIN_SEP};
pub use rng::SplitMix64;
pub use snapshot::{decode_snapshot, encode_snapshot, SnapshotMeta, SnapshotStore, FORMAT_VERSION, SNAPSHOT_KEEP};
pub use types::*;
pub use world::{apply_actor_moves, check_schema_version, World, SCHEMA_VERSION_SUPPORTED};
