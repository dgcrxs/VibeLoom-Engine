//! T-ENC canonical 编码适配层。
//! 标量一律定长 LE（裸字节，无 varint 前缀）；容器长度交给 postcard varint。
//! 依据 docs/22 §2.2（T-ENC 拍板）与 docs/28 §0。
use serde::de::{self, Deserializer, SeqAccess, Visitor};
use serde::ser::{SerializeTuple, Serializer};
use serde::{Deserialize, Serialize};
use std::fmt;

macro_rules! impl_le_fixed {
    ($name:ident, $arr:ty, $prim:ty, $bytes:expr) => {
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
        pub struct $name($arr);

        impl $name {
            pub const fn new(v: $prim) -> Self {
                Self(v.to_le_bytes())
            }
            pub const fn value(self) -> $prim {
                <$prim>::from_le_bytes(self.0)
            }
            pub const fn as_bytes(&self) -> &[u8; $bytes] {
                &self.0
            }
        }
        impl From<$prim> for $name {
            fn from(v: $prim) -> Self {
                Self::new(v)
            }
        }
        impl From<$name> for $prim {
            fn from(v: $name) -> Self {
                v.value()
            }
        }
        // [u8; N] 经 serde postcard 编为裸 N 字节，无长度前缀。
        impl Serialize for $name {
            fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                self.0.serialize(serializer)
            }
        }
        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                let raw = <$arr>::deserialize(deserializer)?;
                Ok(Self(raw))
            }
        }
    };
}

impl_le_fixed!(LeU32, [u8; 4], u32, 4);
impl_le_fixed!(LeU64, [u8; 8], u64, 8);
impl_le_fixed!(LeI64, [u8; 8], i64, 8);
impl_le_fixed!(LeI128, [u8; 16], i128, 16);

/// canonical 字符串：LeU32 长度前缀 + UTF-8 裸字节（禁二次 varint 前缀）。
/// Ord 按 UTF-8 字节字典序，保证 BTreeMap 确定性遍历序。
#[derive(Clone, Debug, Default)]
pub struct CanonStr {
    len: LeU32,
    bytes: Vec<u8>,
}

impl CanonStr {
    pub fn new(s: &str) -> Self {
        let bytes = s.as_bytes().to_vec();
        Self {
            len: LeU32::new(bytes.len() as u32),
            bytes,
        }
    }
    pub fn as_str(&self) -> &str {
        // 仅由 new/deserialize 构造，deserialize 校验 UTF-8
        std::str::from_utf8(&self.bytes).unwrap_or("")
    }
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }
    pub fn len(&self) -> usize {
        self.bytes.len()
    }
    pub fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }
}

impl PartialEq for CanonStr {
    fn eq(&self, other: &Self) -> bool {
        self.bytes == other.bytes
    }
}
impl Eq for CanonStr {}
impl PartialOrd for CanonStr {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for CanonStr {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.bytes.cmp(&other.bytes)
    }
}
impl std::hash::Hash for CanonStr {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.bytes.hash(state);
    }
}
impl From<&str> for CanonStr {
    fn from(s: &str) -> Self {
        Self::new(s)
    }
}
impl From<String> for CanonStr {
    fn from(s: String) -> Self {
        Self::new(&s)
    }
}

impl Serialize for CanonStr {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // postcard 的 tuple 不写长度：依次输出 4B 长度 + 裸 UTF-8 字节（无二次 varint）
        let mut tup = serializer.serialize_tuple(1 + self.bytes.len())?;
        tup.serialize_element(&self.len)?;
        for b in &self.bytes {
            tup.serialize_element(b)?;
        }
        tup.end()
    }
}

impl<'de> Deserialize<'de> for CanonStr {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct CanonVisitor;
        impl<'de> Visitor<'de> for CanonVisitor {
            type Value = CanonStr;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                write!(f, "CanonStr (4B LE length + raw UTF-8 bytes)")
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<CanonStr, A::Error> {
                let mut raw_len = [0u8; 4];
                for b in &mut raw_len {
                    *b = seq
                        .next_element::<u8>()?
                        .ok_or_else(|| de::Error::invalid_length(0, &self))?;
                }
                let len = LeU32::new(u32::from_le_bytes(raw_len));
                let mut bytes = Vec::with_capacity(len.value() as usize);
                for _ in 0..len.value() {
                    bytes.push(
                        seq.next_element::<u8>()?
                            .ok_or_else(|| de::Error::invalid_length(bytes.len(), &self))?,
                    );
                }
                if std::str::from_utf8(&bytes).is_err() {
                    return Err(de::Error::custom("CanonStr bytes must be valid UTF-8"));
                }
                Ok(CanonStr { len, bytes })
            }
        }
        // postcard 的 deserialize_tuple 不读 varint 长度；传 usize::MAX 作为流上限，
        // visitor 按 4B 长度字段 + len 个裸字节精确消费，不产生二次 varint 前缀。
        deserializer.deserialize_tuple(usize::MAX, CanonVisitor)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canon_str_no_second_varint_prefix() {
        let bytes = postcard::to_allocvec(&CanonStr::new("n1")).unwrap();
        assert_eq!(bytes, vec![0x02, 0x00, 0x00, 0x00, b'n', b'1']);
        let dec: CanonStr = postcard::from_bytes(&bytes).unwrap();
        assert_eq!(dec.as_str(), "n1");
    }

    #[test]
    fn le_roundtrip_all_boundaries() {
        for v in [0u32, 1, u32::MAX] {
            let b = postcard::to_allocvec(&LeU32::new(v)).unwrap();
            assert_eq!(b.len(), 4);
            assert_eq!(postcard::from_bytes::<LeU32>(&b).unwrap().value(), v);
        }
        for v in [0u64, 1, u64::MAX] {
            let b = postcard::to_allocvec(&LeU64::new(v)).unwrap();
            assert_eq!(b.len(), 8);
            assert_eq!(postcard::from_bytes::<LeU64>(&b).unwrap().value(), v);
        }
        for v in [0i64, 1, -1, i64::MAX, i64::MIN] {
            let b = postcard::to_allocvec(&LeI64::new(v)).unwrap();
            assert_eq!(b.len(), 8);
            assert_eq!(postcard::from_bytes::<LeI64>(&b).unwrap().value(), v);
        }
        for v in [0i128, -1, i128::MAX, i128::MIN] {
            let b = postcard::to_allocvec(&LeI128::new(v)).unwrap();
            assert_eq!(b.len(), 16);
            assert_eq!(postcard::from_bytes::<LeI128>(&b).unwrap().value(), v);
        }
    }

    #[test]
    fn canon_str_order_is_utf8_lexicographic() {
        let mut v = vec![
            CanonStr::new("n10"),
            CanonStr::new("n2"),
            CanonStr::new("n1"),
        ];
        v.sort();
        assert_eq!(v[0].as_str(), "n1");
        assert_eq!(v[1].as_str(), "n10");
        assert_eq!(v[2].as_str(), "n2");
    }
}
