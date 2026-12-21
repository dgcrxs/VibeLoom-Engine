//! vibeloom-abi：版本化头文件 + 加载时版本校验骨架（本轮不实装 C 内核 / bindgen / 插件加载）。
//! 依赖窄契约 vibeloom-world；C 侧不得私存状态或读取壁钟（R-A05）。
pub const ABI_VERSION: u32 = 1;
pub const ABI_MAGIC: u32 = 0x564C_4142; // "VLAB"

use vibeloom_world::VlimoError;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModuleManifest {
    pub magic: u32,
    pub abi_version: u32,
    pub node_type_base: u32,
    pub node_type_count: u32,
}

impl ModuleManifest {
    /// 加载时版本校验：不符返回 ABI_VERSION_MISMATCH / MODULE_REJECTED。
    pub fn verify(&self) -> Result<(), VlimoError> {
        if self.magic != ABI_MAGIC {
            return Err(VlimoError::ModuleRejected);
        }
        check_abi_version(self.abi_version)
    }
}

pub fn check_abi_version(version: u32) -> Result<(), VlimoError> {
    if version == ABI_VERSION {
        Ok(())
    } else {
        Err(VlimoError::AbiVersionMismatch)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn version_gate() {
        assert_eq!(check_abi_version(1), Ok(()));
        assert_eq!(check_abi_version(2), Err(VlimoError::AbiVersionMismatch));
        let ok = ModuleManifest { magic: ABI_MAGIC, abi_version: 1, node_type_base: 100, node_type_count: 0 };
        assert_eq!(ok.verify(), Ok(()));
        let bad = ModuleManifest { magic: 0, abi_version: 1, node_type_base: 100, node_type_count: 0 };
        assert_eq!(bad.verify(), Err(VlimoError::ModuleRejected));
    }
}
