//! 逻辑哈希与事件链哈希的唯一入口（docs/22 §7, docs/28 §二）。
//! logical_hash = SHA256( DOMAIN_SEP ‖ schema_version:LeU32 ‖ postcard(logical_state_projection) )
use crate::error::VlimoError;
use crate::types::{EventWithoutChain, LogicalHash};
use crate::world::World;
use sha2::{Digest, Sha256};

pub const DOMAIN_SEP: &[u8] = b"VIBELOOM_LOGIC_V1"; // 17 字节，裸拼、无长度前缀
pub const GENESIS: [u8; 32] = [0u8; 32];

pub fn compute_logical_hash(world: &World) -> Result<LogicalHash, VlimoError> {
    let mut h = Sha256::new();
    h.update(DOMAIN_SEP);
    h.update(world.schema_version.as_bytes());
    let bytes = postcard::to_allocvec(&world.logical_state_projection())
        .map_err(|_| VlimoError::SchemaInvalid)?;
    h.update(&bytes);
    Ok(LogicalHash::from_bytes(h.finalize().into()))
}

pub fn compute_chain_hash(prev: &LogicalHash, event: &EventWithoutChain<'_>) -> LogicalHash {
    let mut h = Sha256::new();
    h.update(prev.as_bytes());
    let bytes = postcard::to_allocvec(event).expect("event canonical encode must be infallible");
    h.update(&bytes);
    LogicalHash::from_bytes(h.finalize().into())
}

pub fn genesis_hash() -> LogicalHash {
    LogicalHash::from_bytes(GENESIS)
}
