//! 最小 `.gltf` 校验（docs/72 FR-F5-05 / docs/74 §5.2）：
//! UTF-8 JSON object + `asset.version` 为 `2.x` + `buffers[]`/`images[]` 仅允许 `data:` URI
//! + 统计 5 项计数；不解码 data: 载荷、不做 accessor/索引/场景图语义校验、不支持 `.glb`。
use serde_json::Value;
use vibeloom_world::VlimoError;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GltfCounts {
    pub scenes: i64,
    pub nodes: i64,
    pub meshes: i64,
    pub accessors: i64,
    pub buffers: i64,
}

fn count_of(root: &Value, key: &str) -> Result<i64, VlimoError> {
    match root.get(key) {
        None => Ok(0),
        Some(Value::Array(a)) => Ok(a.len() as i64),
        Some(_) => Err(VlimoError::SchemaInvalid),
    }
}

fn check_uris(root: &Value, key: &str) -> Result<(), VlimoError> {
    if let Some(Value::Array(items)) = root.get(key) {
        for item in items {
            if let Some(uri) = item.get("uri") {
                let s = uri.as_str().ok_or(VlimoError::SchemaInvalid)?;
                if !s.starts_with("data:") {
                    return Err(VlimoError::SchemaInvalid);
                }
            }
        }
    }
    Ok(())
}

pub fn parse_gltf(bytes: &[u8]) -> Result<GltfCounts, VlimoError> {
    if bytes.is_empty() {
        return Err(VlimoError::SchemaInvalid);
    }
    let v: Value = serde_json::from_slice(bytes).map_err(|_| VlimoError::SchemaInvalid)?;
    let obj = v.as_object().ok_or(VlimoError::SchemaInvalid)?;
    let version = obj
        .get("asset")
        .and_then(|a| a.get("version"))
        .and_then(|s| s.as_str())
        .ok_or(VlimoError::SchemaInvalid)?;
    if !(version.starts_with("2.")
        && version.len() > 2
        && version[2..].bytes().all(|b| b.is_ascii_digit()))
    {
        return Err(VlimoError::SchemaInvalid);
    }
    check_uris(&v, "buffers")?;
    check_uris(&v, "images")?;
    Ok(GltfCounts {
        scenes: count_of(&v, "scenes")?,
        nodes: count_of(&v, "nodes")?,
        meshes: count_of(&v, "meshes")?,
        accessors: count_of(&v, "accessors")?,
        buffers: count_of(&v, "buffers")?,
    })
}
