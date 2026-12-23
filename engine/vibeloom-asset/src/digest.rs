//! FormatDigest 三变体（手工 Serialize/Deserialize，固定键序与精确键集合；docs/73 §7.2 / docs/74 §5）。
use crate::kind::AssetKind;
use crate::limits::{PNG_MAX_CHUNKS, PNG_MAX_DIM, PNG_MIN_DIM};
use serde::de::{self, MapAccess, Visitor};
use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;
use vibeloom_world::VlimoError;

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum FormatDigest {
    Gltf {
        scenes: i64,
        nodes: i64,
        meshes: i64,
        accessors: i64,
        buffers: i64,
    },
    Obj {
        v: i64,
        vt: i64,
        vn: i64,
        f: i64,
    },
    Png {
        width: i64,
        height: i64,
        bit_depth: i64,
        color_type: i64,
        compression: i64,
        filter: i64,
        interlace: i64,
        chunks: i64,
    },
}

impl FormatDigest {
    pub fn format(&self) -> &'static str {
        match self {
            Self::Gltf { .. } => "gltf",
            Self::Obj { .. } => "obj",
            Self::Png { .. } => "png",
        }
    }

    /// 由 blob 字节重新解析（权威来源，不信任导入期缓存）。
    pub fn from_bytes(kind: AssetKind, bytes: &[u8]) -> Result<Self, VlimoError> {
        match kind {
            AssetKind::Gltf => {
                let d = crate::gltf::parse_gltf(bytes)?;
                Ok(Self::Gltf {
                    scenes: d.scenes,
                    nodes: d.nodes,
                    meshes: d.meshes,
                    accessors: d.accessors,
                    buffers: d.buffers,
                })
            }
            AssetKind::Obj => {
                let d = crate::obj::parse_obj(bytes)?;
                Ok(Self::Obj { v: d.v, vt: d.vt, vn: d.vn, f: d.f })
            }
            AssetKind::Png => {
                let d = crate::png::parse_png(bytes)?;
                Ok(Self::Png {
                    width: d.width,
                    height: d.height,
                    bit_depth: d.bit_depth,
                    color_type: d.color_type,
                    compression: d.compression,
                    filter: d.filter,
                    interlace: d.interlace,
                    chunks: d.chunks,
                })
            }
        }
    }

    /// 严格范围校验（verify 侧反序列化后用）。
    pub fn validate_ranges(&self) -> Result<(), VlimoError> {
        match self {
            Self::Gltf { scenes, nodes, meshes, accessors, buffers } => {
                for v in [scenes, nodes, meshes, accessors, buffers] {
                    if *v < 0 {
                        return Err(VlimoError::SchemaInvalid);
                    }
                }
            }
            Self::Obj { v, vt, vn, f } => {
                for x in [v, vt, vn, f] {
                    if *x < 0 {
                        return Err(VlimoError::SchemaInvalid);
                    }
                }
            }
            Self::Png {
                width, height, bit_depth, color_type, compression, filter, interlace, chunks,
            } => {
                if !(PNG_MIN_DIM..=PNG_MAX_DIM).contains(width)
                    || !(PNG_MIN_DIM..=PNG_MAX_DIM).contains(height)
                    || !matches!(bit_depth, 1 | 2 | 4 | 8 | 16)
                    || !matches!(color_type, 0 | 2 | 3 | 4 | 6)
                    || *compression != 0
                    || *filter != 0
                    || !matches!(interlace, 0 | 1)
                    || !(0..=PNG_MAX_CHUNKS as i64).contains(chunks)
                {
                    return Err(VlimoError::SchemaInvalid);
                }
            }
        }
        Ok(())
    }
}

impl Serialize for FormatDigest {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("format", self.format())?;
        match self {
            Self::Gltf { scenes, nodes, meshes, accessors, buffers } => {
                map.serialize_entry("scenes", scenes)?;
                map.serialize_entry("nodes", nodes)?;
                map.serialize_entry("meshes", meshes)?;
                map.serialize_entry("accessors", accessors)?;
                map.serialize_entry("buffers", buffers)?;
            }
            Self::Obj { v, vt, vn, f } => {
                map.serialize_entry("v", v)?;
                map.serialize_entry("vt", vt)?;
                map.serialize_entry("vn", vn)?;
                map.serialize_entry("f", f)?;
            }
            Self::Png {
                width, height, bit_depth, color_type, compression, filter, interlace, chunks,
            } => {
                map.serialize_entry("width", width)?;
                map.serialize_entry("height", height)?;
                map.serialize_entry("bit_depth", bit_depth)?;
                map.serialize_entry("color_type", color_type)?;
                map.serialize_entry("compression", compression)?;
                map.serialize_entry("filter", filter)?;
                map.serialize_entry("interlace", interlace)?;
                map.serialize_entry("chunks", chunks)?;
            }
        }
        map.end()
    }
}

fn get_int(
    fields: &std::collections::BTreeMap<String, serde_json::Value>,
    key: &str,
    expected: &[&str],
) -> Result<i64, VlimoError> {
    if !expected.contains(&key) {
        return Err(VlimoError::SchemaInvalid);
    }
    fields
        .get(key)
        .and_then(|v| v.as_i64())
        .ok_or(VlimoError::SchemaInvalid)
}

impl<'de> Deserialize<'de> for FormatDigest {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct DigestVisitor;
        impl<'de> Visitor<'de> for DigestVisitor {
            type Value = FormatDigest;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                write!(f, "FormatDigest object")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                let mut fields: std::collections::BTreeMap<String, serde_json::Value> =
                    std::collections::BTreeMap::new();
                while let Some((k, v)) = map.next_entry::<String, serde_json::Value>()? {
                    if fields.insert(k.clone(), v).is_some() {
                        return Err(de::Error::custom("duplicate key in format_digest"));
                    }
                }
                let fmt = fields
                    .get("format")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| de::Error::custom("missing format"))?;
                let err = || de::Error::custom("invalid format_digest key set or value");
                let d = match fmt {
                    "gltf" => {
                        let keys = ["format", "scenes", "nodes", "meshes", "accessors", "buffers"];
                        if fields.len() != keys.len() || !keys.iter().all(|k| fields.contains_key(*k)) {
                            return Err(err());
                        }
                        FormatDigest::Gltf {
                            scenes: get_int(&fields, "scenes", &keys).map_err(|_| err())?,
                            nodes: get_int(&fields, "nodes", &keys).map_err(|_| err())?,
                            meshes: get_int(&fields, "meshes", &keys).map_err(|_| err())?,
                            accessors: get_int(&fields, "accessors", &keys).map_err(|_| err())?,
                            buffers: get_int(&fields, "buffers", &keys).map_err(|_| err())?,
                        }
                    }
                    "obj" => {
                        let keys = ["format", "v", "vt", "vn", "f"];
                        if fields.len() != keys.len() || !keys.iter().all(|k| fields.contains_key(*k)) {
                            return Err(err());
                        }
                        FormatDigest::Obj {
                            v: get_int(&fields, "v", &keys).map_err(|_| err())?,
                            vt: get_int(&fields, "vt", &keys).map_err(|_| err())?,
                            vn: get_int(&fields, "vn", &keys).map_err(|_| err())?,
                            f: get_int(&fields, "f", &keys).map_err(|_| err())?,
                        }
                    }
                    "png" => {
                        let keys = [
                            "format", "width", "height", "bit_depth", "color_type",
                            "compression", "filter", "interlace", "chunks",
                        ];
                        if fields.len() != keys.len() || !keys.iter().all(|k| fields.contains_key(*k)) {
                            return Err(err());
                        }
                        FormatDigest::Png {
                            width: get_int(&fields, "width", &keys).map_err(|_| err())?,
                            height: get_int(&fields, "height", &keys).map_err(|_| err())?,
                            bit_depth: get_int(&fields, "bit_depth", &keys).map_err(|_| err())?,
                            color_type: get_int(&fields, "color_type", &keys).map_err(|_| err())?,
                            compression: get_int(&fields, "compression", &keys).map_err(|_| err())?,
                            filter: get_int(&fields, "filter", &keys).map_err(|_| err())?,
                            interlace: get_int(&fields, "interlace", &keys).map_err(|_| err())?,
                            chunks: get_int(&fields, "chunks", &keys).map_err(|_| err())?,
                        }
                    }
                    _ => return Err(err()),
                };
                d.validate_ranges().map_err(|_| err())?;
                Ok(d)
            }
        }
        deserializer.deserialize_map(DigestVisitor)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn digest_key_order_and_strictness() {
        let d = FormatDigest::Gltf { scenes: 1, nodes: 2, meshes: 1, accessors: 3, buffers: 1 };
        let s = serde_json::to_string(&d).unwrap();
        assert_eq!(s, r#"{"format":"gltf","scenes":1,"nodes":2,"meshes":1,"accessors":3,"buffers":1}"#);
        assert_eq!(serde_json::from_str::<FormatDigest>(&s).unwrap(), d);
        assert!(serde_json::from_str::<FormatDigest>(r#"{"format":"gltf","scenes":1.0,"nodes":2,"meshes":1,"accessors":3,"buffers":1}"#).is_err());
        assert!(serde_json::from_str::<FormatDigest>(r#"{"format":"gltf","scenes":1,"nodes":2,"meshes":1,"accessors":3,"buffers":1,"extra":0}"#).is_err());
    }
}
