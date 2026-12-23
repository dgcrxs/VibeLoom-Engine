//! AssetKind（disc 0=Gltf, 1=Obj, 2=Png）与格式判定（docs/73 §5.1 / docs/75 A-75-10）。
use vibeloom_world::VlimoError;

pub const MAX_KIND_CODE: i64 = 2;

#[repr(u32)]
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Hash)]
pub enum AssetKind {
    Gltf = 0,
    Obj = 1,
    Png = 2,
}

impl AssetKind {
    pub fn code_name(self) -> &'static str {
        match self {
            Self::Gltf => "gltf",
            Self::Obj => "obj",
            Self::Png => "png",
        }
    }

    /// 严格小写三字面量（`--kind` 参数，其它含大写 → `ERR_PARAM_TYPE`）。
    pub fn from_code_name(s: &str) -> Result<Self, VlimoError> {
        match s {
            "gltf" => Ok(Self::Gltf),
            "obj" => Ok(Self::Obj),
            "png" => Ok(Self::Png),
            _ => Err(VlimoError::ParamType),
        }
    }

    pub fn from_code(v: i64) -> Result<Self, VlimoError> {
        match v {
            0 => Ok(Self::Gltf),
            1 => Ok(Self::Obj),
            2 => Ok(Self::Png),
            _ => Err(VlimoError::ParamType),
        }
    }

    /// 由扩展名判定（大小写不敏感；`.glb` / 未知扩展名 → `None`）。
    pub fn from_path(path: &std::path::Path) -> Option<Self> {
        let ext = path.extension()?.to_str()?.to_ascii_lowercase();
        match ext.as_str() {
            "gltf" => Some(Self::Gltf),
            "obj" => Some(Self::Obj),
            "png" => Some(Self::Png),
            _ => None,
        }
    }
}

/// 格式判定：`--kind` 优先；与可判定扩展名冲突 → `ERR_SCHEMA_INVALID`；
/// 两者皆无 → `ERR_SCHEMA_INVALID`；扩展名不可判（含 `.glb`）而给了 `--kind` → 用 `--kind`。
pub fn resolve_kind(kind_hint: Option<AssetKind>, path: &std::path::Path) -> Result<AssetKind, VlimoError> {
    let ext_kind = AssetKind::from_path(path);
    match (kind_hint, ext_kind) {
        (Some(h), Some(e)) if h != e => Err(VlimoError::SchemaInvalid),
        (Some(h), _) => Ok(h),
        (None, Some(e)) => Ok(e),
        (None, None) => Err(VlimoError::SchemaInvalid),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn kind_resolution() {
        assert_eq!(AssetKind::from_code_name("gltf"), Ok(AssetKind::Gltf));
        assert_eq!(AssetKind::from_code_name("GLTF"), Err(VlimoError::ParamType));
        assert_eq!(AssetKind::from_code(3), Err(VlimoError::ParamType));
        assert_eq!(resolve_kind(None, std::path::Path::new("a.GLTF")), Ok(AssetKind::Gltf));
        assert_eq!(resolve_kind(None, std::path::Path::new("a.glb")), Err(VlimoError::SchemaInvalid));
        assert_eq!(resolve_kind(Some(AssetKind::Gltf), std::path::Path::new("a.obj")), Err(VlimoError::SchemaInvalid));
        assert_eq!(resolve_kind(Some(AssetKind::Gltf), std::path::Path::new("a.glb")), Ok(AssetKind::Gltf));
    }
}
