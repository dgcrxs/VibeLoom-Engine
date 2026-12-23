//! 内容寻址资产库（docs/73 §6 / docs/74 §2.3）：`<world>/.vibeloom/assets/<64位小写hex>`。
//! 只写一次、不覆盖、不修复、读回校验、拒绝 symlink/非普通文件，失败无 `.tmp` 残留。
//!
//! 平台降级（KL-F5-01，docs/73 §6.5）：`fs::hard_link` 在个别文件系统/权限模型下可能返回
//! `EPERM`/`EOPNOTSUPP`；此时降级为 `rename`（原子但可覆盖）+ 写后读回校验。降级仅可能发生在
//! 「目标恰好同时被别人创建」的竞态，读回校验会立即暴露不一致并返回 `HASH_MISMATCH`，
//! 不自动修复、不重写。
//!
//! 本模块只暴露 `assets/` 路径与读写，不暴露 world.bin / events.log / snapshots。
use crate::limits::ASSET_MAX_BYTES;
use crate::refs::hex64;
use sha2::{Digest, Sha256};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::PathBuf;
use vibeloom_world::{SnapshotStore, VlimoError};

#[derive(Clone, Debug)]
pub struct AssetStore {
    vibeloom_dir: PathBuf,
}

impl AssetStore {
    pub fn from_vibeloom_dir(dir: PathBuf) -> Self {
        Self { vibeloom_dir: dir }
    }

    /// 唯一入口：复用既有 `SnapshotStore::vibeloom_dir()`，不另拼 `".vibeloom"` 字面量。
    pub fn from_store(store: &SnapshotStore) -> Self {
        Self::from_vibeloom_dir(store.vibeloom_dir())
    }

    pub fn assets_dir(&self) -> PathBuf {
        self.vibeloom_dir.join("assets")
    }

    pub fn blob_path(&self, sha256: &[u8; 32]) -> PathBuf {
        self.assets_dir().join(hex64(sha256))
    }

    /// 只读探测 `assets/` 目录：不存在 → `Err(NotFound)`；符号链接/非目录 → `RestoreFail`。
    fn check_assets_dir_exists(&self) -> Result<PathBuf, VlimoError> {
        let dir = self.assets_dir();
        match fs::symlink_metadata(&dir) {
            Ok(md) => {
                if md.file_type().is_symlink() || !md.is_dir() {
                    return Err(VlimoError::RestoreFail);
                }
                Ok(dir)
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Err(VlimoError::RestoreFail),
            Err(_) => Err(VlimoError::RestoreFail),
        }
    }

    /// 写路径确保 `assets/` 存在（仅写路径调用 `create_dir_all`）。
    fn ensure_assets_dir(&self) -> Result<PathBuf, VlimoError> {
        let dir = self.assets_dir();
        if let Ok(md) = fs::symlink_metadata(&dir) {
            if md.file_type().is_symlink() || !md.is_dir() {
                return Err(VlimoError::RestoreFail);
            }
        } else {
            fs::create_dir_all(&dir).map_err(|_| VlimoError::PersistFail)?;
        }
        Ok(dir)
    }

    /// 读取 blob 字节（所有读 blob 路径唯一入口）；步 5 重算 sha256 不符 → `HASH_MISMATCH`。
    /// 调用方还应比对声明的 `byte_len` 与 `kind`。
    pub fn read_blob(&self, sha256: &[u8; 32]) -> Result<Vec<u8>, VlimoError> {
        self.check_assets_dir_exists()?;
        let target = self.blob_path(sha256);
        let md = fs::symlink_metadata(&target).map_err(|_| VlimoError::RestoreFail)?;
        if md.file_type().is_symlink() || !md.is_file() {
            return Err(VlimoError::RestoreFail);
        }
        if md.len() > ASSET_MAX_BYTES as u64 {
            return Err(VlimoError::BudgetExceeded);
        }
        let mut f = File::open(&target).map_err(|_| VlimoError::RestoreFail)?;
        let mut bytes = Vec::with_capacity(md.len() as usize);
        f.read_to_end(&mut bytes).map_err(|_| VlimoError::RestoreFail)?;
        if bytes.len() as u64 != md.len() {
            return Err(VlimoError::RestoreFail);
        }
        let actual: [u8; 32] = Sha256::digest(&bytes).into();
        if &actual != sha256 {
            return Err(VlimoError::HashMismatch);
        }
        Ok(bytes)
    }

    /// 只读探测 blob 是否存在（存在 ∧ 普通文件 ∧ 大小 == byte_len），不读内容、不重算摘要。
    pub fn blob_present(&self, sha256: &[u8; 32], byte_len: i64) -> bool {
        let Ok(dir_md) = fs::symlink_metadata(self.assets_dir()) else {
            return false;
        };
        if dir_md.file_type().is_symlink() || !dir_md.is_dir() {
            return false;
        }
        let Ok(md) = fs::symlink_metadata(self.blob_path(sha256)) else {
            return false;
        };
        !md.file_type().is_symlink() && md.is_file() && md.len() == byte_len as u64
    }

    /// 枚举 `assets/` 中符合 `^[0-9a-f]{64}$` 的 blob 哈希（升序；忽略其它名字）。
    pub fn list_blob_hashes(&self) -> Vec<[u8; 32]> {
        let Ok(dir) = self.check_assets_dir_exists() else {
            return Vec::new();
        };
        let Ok(rd) = fs::read_dir(dir) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for e in rd.flatten() {
            let Some(name) = e.file_name().to_str().map(|s| s.to_string()) else {
                continue;
            };
            if name.len() != 64 || !name.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) {
                continue;
            }
            if let Ok(raw) = hex::decode_hex64(&name) {
                out.push(raw);
            }
        }
        out.sort();
        out
    }

    /// 原子、不覆盖写入 blob；返回 `created`（true=本次新建，false=已存在且内容一致幂等复用）。
    pub fn write_blob(&self, sha256: &[u8; 32], bytes: &[u8]) -> Result<bool, VlimoError> {
        let len = bytes.len() as i64;
        if len <= 0 || len > ASSET_MAX_BYTES {
            return Err(VlimoError::BudgetExceeded);
        }
        let actual: [u8; 32] = Sha256::digest(bytes).into();
        if &actual != sha256 {
            return Err(VlimoError::HashMismatch);
        }
        let dir = self.ensure_assets_dir()?;
        let target = self.blob_path(sha256);
        if fs::symlink_metadata(&target).is_ok() {
            return self.verify_existing(&target, bytes, sha256).map(|_| false);
        }
        let tmp = dir.join(format!("{}.tmp-{}", hex64(sha256), std::process::id()));
        let mut created_by_rename = false;
        let write_step = (|| -> Result<(), VlimoError> {
            let mut f = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&tmp)
                .map_err(|_| VlimoError::PersistFail)?;
            f.write_all(bytes).map_err(|_| VlimoError::PersistFail)?;
            f.sync_all().map_err(|_| VlimoError::PersistFail)?;
            drop(f);
            match fs::hard_link(&tmp, &target) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                    let _ = fs::remove_file(&tmp);
                    return self.verify_existing(&target, bytes, sha256).map(|_| ());
                }
                Err(_) => {
                    // 平台降级（KL-F5-01）：rename 原子但可覆盖，随后读回校验
                    fs::rename(&tmp, &target).map_err(|_| VlimoError::PersistFail)?;
                    created_by_rename = true;
                }
            }
            if tmp.exists() {
                let _ = fs::remove_file(&tmp);
            }
            self.verify_existing(&target, bytes, sha256)?;
            if let Ok(d) = File::open(&dir) {
                let _ = d.sync_all();
            }
            Ok(())
        })();
        if write_step.is_err() {
            let _ = fs::remove_file(&tmp);
            if created_by_rename {
                let _ = fs::remove_file(&target);
            }
            return write_step.map(|_| false);
        }
        Ok(true)
    }

    fn verify_existing(&self, target: &std::path::Path, bytes: &[u8], sha256: &[u8; 32]) -> Result<(), VlimoError> {
        let md = fs::symlink_metadata(target).map_err(|_| VlimoError::RestoreFail)?;
        if md.file_type().is_symlink() || !md.is_file() {
            return Err(VlimoError::RestoreFail);
        }
        if md.len() != bytes.len() as u64 {
            return Err(VlimoError::HashMismatch);
        }
        let mut back = Vec::with_capacity(bytes.len());
        File::open(target)
            .map_err(|_| VlimoError::RestoreFail)?
            .read_to_end(&mut back)
            .map_err(|_| VlimoError::RestoreFail)?;
        let actual: [u8; 32] = Sha256::digest(&back).into();
        if &actual != sha256 || back != bytes {
            return Err(VlimoError::HashMismatch);
        }
        Ok(())
    }
}

mod hex {
    pub fn decode_hex64(s: &str) -> Result<[u8; 32], ()> {
        let b = s.as_bytes();
        if b.len() != 64 {
            return Err(());
        }
        let mut out = [0u8; 32];
        for i in 0..32 {
            let hi = nibble(b[2 * i])?;
            let lo = nibble(b[2 * i + 1])?;
            out[i] = (hi << 4) | lo;
        }
        Ok(out)
    }
    fn nibble(b: u8) -> Result<u8, ()> {
        match b {
            b'0'..=b'9' => Ok(b - b'0'),
            b'a'..=b'f' => Ok(b - b'a' + 10),
            _ => Err(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn tmp_store(tag: &str) -> (AssetStore, PathBuf) {
        let dir = std::env::temp_dir().join(format!("vloom_asset_store_{}_{}", tag, std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let store = AssetStore::from_store(&SnapshotStore::new(&dir));
        (store, dir)
    }
    #[test]
    fn write_idempotent_and_no_tmp() {
        let (store, dir) = tmp_store("ok");
        let bytes = b"hello f5 asset".to_vec();
        let sha: [u8; 32] = Sha256::digest(&bytes).into();
        assert_eq!(store.write_blob(&sha, &bytes), Ok(true));
        assert_eq!(store.write_blob(&sha, &bytes), Ok(false));
        assert_eq!(store.read_blob(&sha).unwrap(), bytes);
        assert!(store.blob_present(&sha, bytes.len() as i64));
        let names: Vec<String> = fs::read_dir(store.assets_dir()).unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().to_string()).collect();
        assert_eq!(names, vec![crate::refs::hex64(&sha)]);
        assert_eq!(store.list_blob_hashes(), vec![sha]);
        let _ = fs::remove_dir_all(&dir);
    }
    #[test]
    fn existing_mismatch_never_overwrites() {
        let (store, dir) = tmp_store("mismatch");
        let bytes = b"original".to_vec();
        let sha: [u8; 32] = Sha256::digest(&bytes).into();
        store.write_blob(&sha, &bytes).unwrap();
        let target = store.blob_path(&sha);
        fs::write(&target, b"tampered!!").unwrap();
        assert_eq!(store.read_blob(&sha), Err(VlimoError::HashMismatch));
        assert_eq!(store.write_blob(&sha, &bytes), Err(VlimoError::HashMismatch));
        assert_eq!(fs::read(&target).unwrap(), b"tampered!!");
        let _ = fs::remove_dir_all(&dir);
    }
    #[test]
    fn symlink_target_rejected() {
        let (store, dir) = tmp_store("symlink");
        let bytes = b"x".to_vec();
        let sha: [u8; 32] = Sha256::digest(&bytes).into();
        fs::create_dir_all(store.assets_dir()).unwrap();
        std::os::unix::fs::symlink("/etc/passwd", store.blob_path(&sha)).unwrap();
        assert_eq!(store.read_blob(&sha), Err(VlimoError::RestoreFail));
        assert_eq!(store.write_blob(&sha, &bytes), Err(VlimoError::RestoreFail));
        let _ = fs::remove_dir_all(&dir);
    }
}
