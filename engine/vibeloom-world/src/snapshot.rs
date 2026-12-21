//! 快照落盘与原子 restore（docs/24 §2）。
//! 格式：VLSNAP1(7B) ‖ format_version:u32(LE) ‖ postcard(SnapshotPayload) ‖ SHA256(payload)。
//! 写：tmp + fsync + 原子 rename + 目录 fsync；保留最近 SNAPSHOT_KEEP=20 个。
use crate::codec::{CanonStr, LeU64};
use crate::error::VlimoError;
use crate::types::*;
use crate::world::World;
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

pub const SNAP_MAGIC: &[u8; 7] = b"VLSNAP1";
pub const FORMAT_VERSION: u32 = 1;
pub const SNAPSHOT_KEEP: usize = 20;

pub fn encode_snapshot(payload: &SnapshotPayload) -> Result<Vec<u8>, VlimoError> {
    let body = postcard::to_allocvec(payload).map_err(|_| VlimoError::PersistFail)?;
    let checksum: [u8; 32] = Sha256::digest(&body).into();
    let mut out = Vec::with_capacity(7 + 4 + body.len() + 32);
    out.extend_from_slice(SNAP_MAGIC);
    out.extend_from_slice(&FORMAT_VERSION.to_le_bytes());
    out.extend_from_slice(&body);
    out.extend_from_slice(&checksum);
    Ok(out)
}

pub fn decode_snapshot(raw: &[u8]) -> Result<SnapshotPayload, VlimoError> {
    if raw.len() < 7 + 4 + 32 || &raw[0..7] != SNAP_MAGIC {
        return Err(VlimoError::RestoreFail);
    }
    let version = u32::from_le_bytes([raw[7], raw[8], raw[9], raw[10]]);
    if version != FORMAT_VERSION {
        return Err(VlimoError::RestoreFail);
    }
    let body = &raw[11..raw.len() - 32];
    let checksum = &raw[raw.len() - 32..];
    let expected: [u8; 32] = Sha256::digest(body).into();
    if &expected[..] != checksum {
        return Err(VlimoError::RestoreFail);
    }
    postcard::from_bytes(body).map_err(|_| VlimoError::RestoreFail)
}

#[derive(Clone, Debug)]
pub struct SnapshotStore {
    pub root: PathBuf,
}

impl SnapshotStore {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }
    pub fn vibeloom_dir(&self) -> PathBuf {
        self.root.join(".vibeloom")
    }
    pub fn snapshots_dir(&self) -> PathBuf {
        self.vibeloom_dir().join("snapshots")
    }
    pub fn world_bin(&self) -> PathBuf {
        self.vibeloom_dir().join("world.bin")
    }
    pub fn events_log(&self) -> PathBuf {
        self.vibeloom_dir().join("events.log")
    }

    pub fn ensure_dirs(&self) -> Result<(), VlimoError> {
        fs::create_dir_all(self.snapshots_dir()).map_err(|_| VlimoError::PersistFail)
    }

    pub fn persist_world(&self, world: &World) -> Result<(), VlimoError> {
        self.ensure_dirs()?;
        let payload = world.to_payload(SnapshotId::new("current"));
        let body = postcard::to_allocvec(&payload).map_err(|_| VlimoError::PersistFail)?;
        atomic_write(&self.world_bin(), &body)
    }

    /// 读取 world.bin 到临时 World；校验全部成功才返回。
    pub fn load_world(&self) -> Result<World, VlimoError> {
        let body = fs::read(self.world_bin()).map_err(|_| VlimoError::RestoreFail)?;
        let payload: SnapshotPayload = postcard::from_bytes(&body).map_err(|_| VlimoError::RestoreFail)?;
        World::from_payload(&payload)
    }

    pub fn save(&self, world: &World, tag: &str) -> Result<(SnapshotId, LogicalHash), VlimoError> {
        self.ensure_dirs()?;
        let next_seq = self.next_snapshot_seq();
        let safe_tag: String = tag
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
            .collect();
        let sid = SnapshotId::new(&format!("s{}-{}", next_seq, if safe_tag.is_empty() { "snap" } else { &safe_tag }));
        let payload = world.to_payload(sid.clone());
        let raw = encode_snapshot(&payload)?;
        let path = self.snapshots_dir().join(format!("{}.vlsnap", sid.as_str()));
        atomic_write(&path, &raw)?;
        self.rotate()?;
        Ok((sid, payload.logical_hash))
    }

    fn next_snapshot_seq(&self) -> u64 {
        self.list_paths()
            .iter()
            .filter_map(|p| {
                let name = p.file_stem()?.to_str()?;
                name.trim_start_matches('s')
                    .split('-')
                    .next()
                    .and_then(|s| s.parse::<u64>().ok())
            })
            .max()
            .unwrap_or(0)
            + 1
    }

    fn list_paths(&self) -> Vec<PathBuf> {
        let Ok(rd) = fs::read_dir(self.snapshots_dir()) else {
            return Vec::new();
        };
        let mut paths: Vec<PathBuf> = rd
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("vlsnap"))
            .collect();
        paths.sort_by(|a, b| snapshot_seq(a).cmp(&snapshot_seq(b)));
        paths
    }

    fn rotate(&self) -> Result<(), VlimoError> {
        let paths = self.list_paths();
        if paths.len() > SNAPSHOT_KEEP {
            for p in &paths[..paths.len() - SNAPSHOT_KEEP] {
                fs::remove_file(p).map_err(|_| VlimoError::PersistFail)?;
            }
        }
        Ok(())
    }

    pub fn list(&self) -> Vec<SnapshotMeta> {
        self.list_paths()
            .iter()
            .filter_map(|p| {
                let raw = fs::read(p).ok()?;
                let payload = decode_snapshot(&raw).ok()?;
                let tag = payload
                    .snapshot_id
                    .as_str()
                    .split_once('-')
                    .map(|(_, t)| t.to_string())
                    .unwrap_or_default();
                Some(SnapshotMeta {
                    snapshot_id: payload.snapshot_id,
                    tag: CanonStr::new(&tag),
                    tick: payload.tick,
                    hash: payload.logical_hash,
                })
            })
            .collect()
    }

    /// 原子 restore：读文件 → MAGIC/版本/checksum → 临时 World → hash 比对 → 写 world.bin → 整体替换。
    /// 任一步失败，原 World 字节不变。
    pub fn restore(&self, world: &mut World, sid: &SnapshotId) -> Result<LogicalHash, VlimoError> {
        // SEC-04：sid 白名单清洗，禁止 '../' 或绝对路径经 PathBuf::join 逃逸 snapshots 目录
        validate_snapshot_id(sid)?;
        let path = self.snapshots_dir().join(format!("{}.vlsnap", sid.as_str()));
        let raw = fs::read(&path).map_err(|_| VlimoError::RestoreFail)?;
        let payload = decode_snapshot(&raw)?;
        if payload.snapshot_id != *sid {
            return Err(VlimoError::RestoreFail);
        }
        // P2 跨版本设卡（docs/42 §4.2-4 / R-P2-15）：payload 版本必须 == 当前 World 版本且 ∈{1,2}；
        // 先校验、后 from_payload/落盘/替换 —— 失败时原 world.bin 与内存 World 字节均不变。
        if payload.schema_version != world.schema_version {
            return Err(VlimoError::SchemaVersionUnsupported);
        }
        crate::world::check_schema_version(
            payload.schema_version.value(),
            payload.graph.nodes.values().map(|n| n.kind),
        )?;
        let temp_world = World::from_payload(&payload)?; // 内部重算 hash，不符 → HASH_MISMATCH
        // 全部校验通过后才落 world.bin 并整体替换内存 World
        self.persist_world(&temp_world)?;
        let _old = std::mem::replace(world, temp_world);
        Ok(world.hash())
    }
}

/// SEC-04：SnapshotId 只允许 [A-Za-z0-9_-]，防路径穿越 / 绝对路径替换。
fn validate_snapshot_id(sid: &SnapshotId) -> Result<(), VlimoError> {
    let s = sid.as_str();
    if s.is_empty() || s.len() > 128 || !s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
        return Err(VlimoError::RestoreFail);
    }
    Ok(())
}

fn snapshot_seq(p: &Path) -> u64 {
    p.file_stem()
        .and_then(|s| s.to_str())
        .and_then(|s| s.trim_start_matches('s').split('-').next())
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(u64::MAX)
}

fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), VlimoError> {
    let tmp = path.with_extension("tmp");
    let result = (|| -> Result<(), VlimoError> {
        let mut f = File::create(&tmp).map_err(|_| VlimoError::PersistFail)?;
        f.write_all(bytes).map_err(|_| VlimoError::PersistFail)?;
        f.sync_all().map_err(|_| VlimoError::PersistFail)?;
        drop(f);
        fs::rename(&tmp, path).map_err(|_| VlimoError::PersistFail)?;
        if let Some(parent) = path.parent() {
            if let Ok(dir) = File::open(parent) {
                let _ = dir.sync_all();
            }
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

pub struct SnapshotMeta {
    pub snapshot_id: SnapshotId,
    pub tag: CanonStr,
    pub tick: LeU64,
    pub hash: LogicalHash,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codec::{LeI64, LeU32, LeU64};
    use std::collections::BTreeMap;

    #[test]
    fn magic_and_checksum_corruption_detected() {
        let mut w = World::new(1, 0);
        let mut p = BTreeMap::new();
        p.insert(CanonStr::new("value"), LeI64::new(5));
        w.nodes.insert(NodeId::new("n1"), Node::new(NodeId::new("n1"), NodeType::Const, p));
        w.recompute_hash();
        let payload = w.to_payload(SnapshotId::new("s1-base"));
        let mut raw = encode_snapshot(&payload).unwrap();
        assert_eq!(&raw[0..7], b"VLSNAP1");
        assert_eq!(decode_snapshot(&raw).unwrap().logical_hash, w.hash());
        raw[0] = b'X';
        assert_eq!(decode_snapshot(&raw), Err(VlimoError::RestoreFail));
        raw[0] = b'V';
        let last = raw.len() - 1;
        raw[last] ^= 0xff;
        assert_eq!(decode_snapshot(&raw), Err(VlimoError::RestoreFail));
    }

    /// SEC-04 回归：快照 id 路径穿越必须被拒绝，且原 World 不变。
    #[test]
    fn restore_rejects_path_traversal_id() {
        let dir = std::env::temp_dir().join(format!("vloom_sec04_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let store = SnapshotStore::new(&dir);
        let mut w = World::new(1, 0);
        let before = postcard::to_allocvec(&w.to_payload(SnapshotId::new("x"))).unwrap();
        for bad in ["../../etc/passwd", "/etc/passwd", "s1/../evil", "", "s1 bad"] {
            assert_eq!(store.restore(&mut w, &SnapshotId::new(bad)), Err(VlimoError::RestoreFail),
                "非法 sid 必须被拒绝: {bad:?}");
        }
        let after = postcard::to_allocvec(&w.to_payload(SnapshotId::new("x"))).unwrap();
        assert_eq!(before, after, "SEC-04: 拒绝后原 World 字节不变");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rotate_keeps_20() {
        let dir = std::env::temp_dir().join(format!("vloom_rot_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let store = SnapshotStore::new(&dir);
        let w = World::new(1, 0);
        for _ in 0..23 {
            store.save(&w, "base").unwrap();
        }
        assert_eq!(store.list().len(), 20);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn restore_failure_keeps_world_unchanged() {
        let dir = std::env::temp_dir().join(format!("vloom_res_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let store = SnapshotStore::new(&dir);
        let mut w = World::new(1, 0);
        let (sid, _) = store.save(&w, "base").unwrap();
        let mut p = BTreeMap::new();
        p.insert(CanonStr::new("value"), LeI64::new(9));
        w.nodes.insert(NodeId::new("n2"), Node::new(NodeId::new("n2"), NodeType::Const, p));
        w.tick = LeU64::new(3);
        w.schema_version = LeU32::new(1);
        w.recompute_hash();
        let before = postcard::to_allocvec(&w.to_payload(SnapshotId::new("x"))).unwrap();
        // 损坏快照文件
        let path = store.snapshots_dir().join(format!("{}.vlsnap", sid.as_str()));
        let mut raw = fs::read(&path).unwrap();
        raw[11] ^= 0xff;
        fs::write(&path, &raw).unwrap();
        assert_eq!(store.restore(&mut w, &sid), Err(VlimoError::RestoreFail));
        let after = postcard::to_allocvec(&w.to_payload(SnapshotId::new("x"))).unwrap();
        assert_eq!(before, after, "失败后原 World 字节不变");
        let _ = fs::remove_dir_all(&dir);
    }
}
