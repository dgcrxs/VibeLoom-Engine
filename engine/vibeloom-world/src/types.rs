//! 核心类型：ID newtype、哈希、枚举（显式 discriminant）、图/命令/事件/快照结构。
//! 字段声明序 = canonical 编码序（docs/22, docs/26）。
use crate::codec::{CanonStr, LeI128, LeI64, LeU32, LeU64};
use crate::error::VlimoError;
use serde::de::{self, Deserializer, SeqAccess, Visitor};
use serde::ser::{SerializeTuple, Serializer};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;

macro_rules! id_newtype {
    ($name:ident) => {
        #[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(CanonStr);
        impl $name {
            pub fn new(s: &str) -> Self {
                Self(CanonStr::new(s))
            }
            pub fn as_str(&self) -> &str {
                self.0.as_str()
            }
            pub fn as_canon(&self) -> &CanonStr {
                &self.0
            }
        }
        impl From<&str> for $name {
            fn from(s: &str) -> Self {
                Self::new(s)
            }
        }
        impl From<String> for $name {
            fn from(s: String) -> Self {
                Self::new(&s)
            }
        }
        impl Serialize for $name {
            fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                self.0.serialize(serializer)
            }
        }
        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                Ok(Self(CanonStr::deserialize(deserializer)?))
            }
        }
    };
}

id_newtype!(NodeId);
id_newtype!(LinkId);
id_newtype!(CmdId);
id_newtype!(SnapshotId);
id_newtype!(ModuleId);
id_newtype!(ResourceId);

pub type ParamName = CanonStr;
pub type PortName = CanonStr;
pub type ParamValue = LeI64;
pub type InterValue = i128;
pub type CacheValue = LeI128;
pub type Cost = LeU32;

/// SHA-256 逻辑哈希，postcard 编码为裸 32 字节。
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
pub struct LogicalHash([u8; 32]);

impl LogicalHash {
    pub const fn from_bytes(b: [u8; 32]) -> Self {
        Self(b)
    }
    pub const fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }
    pub fn from_hex(s: &str) -> Result<Self, VlimoError> {
        let s = s.strip_prefix("0x").unwrap_or(s);
        if s.len() != 64 {
            return Err(VlimoError::SchemaInvalid);
        }
        let mut out = [0u8; 32];
        for i in 0..32 {
            let byte = u8::from_str_radix(&s[i * 2..i * 2 + 2], 16)
                .map_err(|_| VlimoError::SchemaInvalid)?;
            out[i] = byte;
        }
        Ok(Self(out))
    }
    pub fn to_hex(&self) -> String {
        let mut s = String::with_capacity(66);
        s.push_str("0x");
        for b in &self.0 {
            s.push_str(&format!("{b:02x}"));
        }
        s
    }
}
impl Serialize for LogicalHash {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.0.serialize(serializer)
    }
}
impl<'de> Deserialize<'de> for LogicalHash {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Ok(Self(<[u8; 32]>::deserialize(deserializer)?))
    }
}

macro_rules! code_enum {
    ($name:ident { $($variant:ident = $disc:expr),+ $(,)? }) => {
        #[repr(u32)]
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Hash)]
        pub enum $name { $( $variant = $disc, )+ }
        impl $name {
            pub fn to_code(self) -> LeU32 { LeU32::new(self as u32) }
            pub fn from_code(c: LeU32) -> Result<Self, VlimoError> {
                match c.value() {
                    $( $disc => Ok(Self::$variant), )+
                    _ => Err(VlimoError::SchemaInvalid),
                }
            }
            pub fn as_str(self) -> &'static str {
                match self { $( Self::$variant => stringify!($variant), )+ }
            }
            pub fn from_name(s: &str) -> Result<Self, VlimoError> {
                match s.to_ascii_lowercase().as_str() {
                    $( stringify!($variant) => Ok(Self::$variant), )+
                    _ => Err(VlimoError::SchemaInvalid),
                }
            }
        }
        impl Serialize for $name {
            fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                self.to_code().serialize(serializer)
            }
        }
        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                let c = LeU32::deserialize(deserializer)?;
                Self::from_code(c).map_err(|_| serde::de::Error::custom("unknown enum discriminant"))
            }
        }
    };
}

code_enum!(NodeType {
    Const = 0, Add = 1, Sub = 2, Mul = 3, Neg = 4,
    Box = 5, Actor = 6, MoveRule = 7, Goal = 8,
    // P3 只追加 disc 9..11（docs/51 §二 / docs/52 §5.1）
    Camera = 9, Keyframe = 10, Compositor = 11,
    // F5 只追加 disc 12（docs/72 FR-F5-02 / docs/74 §3.1）
    Asset = 12,
    // F6 只追加 disc 13..18（docs/81 FR-F6-02 / docs/82 §5.1 / docs/83 §3.1）
    Shape2D = 13, Mesh = 14, Transform = 15, Material = 16, UV = 17, Extrude = 18
});

/// F5 单资产字节上限（8 MiB，护栏阈值唯一源；docs/73 §9.2 / docs/74 §9.1）。
pub const ASSET_MAX_BYTES: i64 = 8_388_608;

/// F6 全局冻结常量（唯一源 docs/82 §5.2 / docs/83 §3.7；`vibeloom-scene::limits` 转出）。
pub const SCENE_COORD_LIMIT: i64 = 1_000_000_000;
pub const SCENE_MAX_MILLI_DEGREE: i64 = 360_000;
pub const SCENE_MAX_MILLI_SCALE: i64 = 1_000_000;
pub const MAX_POLYLINE_POINTS: i64 = 4096;
code_enum!(EvalMode { Edit = 0, Sim = 1, Render = 2 });
code_enum!(CommandKind { NodeAdd = 0, NodeRemove = 1, SetParam = 2, Link = 3, Unlink = 4, Step = 5 });
code_enum!(CommandStatus { Pending = 0, Applied = 1, Rejected = 2, BudgetQueued = 3 });
code_enum!(EventType { TxnApplied = 0, TickHash = 1, Restore = 2, Validate = 3, Rejected = 4, Budget = 5 });
code_enum!(ValidateResult { Pass = 0, Fail = 1 });
code_enum!(NodeRuntimeState { Active = 0, Dirty = 1, Unresolved = 2, Error = 3 });
code_enum!(PortDirection { In = 0, Out = 1 });
code_enum!(ValueType { Int = 0 });

impl Default for NodeType { fn default() -> Self { Self::Const } }
impl Default for EvalMode { fn default() -> Self { Self::Edit } }
impl Default for CommandStatus { fn default() -> Self { Self::Pending } }
impl Default for ValidateResult { fn default() -> Self { Self::Pass } }

impl NodeType {
    /// CLI `--type` / JSON `kind` 名称（docs/42 §2.1, A-42-01）。
    /// 0..4 与 v0.1 `as_str().to_lowercase()` 逐字符一致；`MoveRule` 为 `"move"`（**不得** `"moverule"`）。
    pub fn code_name(self) -> &'static str {
        match self {
            Self::Const => "const",
            Self::Add => "add",
            Self::Sub => "sub",
            Self::Mul => "mul",
            Self::Neg => "neg",
            Self::Box => "box",
            Self::Actor => "actor",
            Self::MoveRule => "move",
            Self::Goal => "goal",
            Self::Camera => "camera",
            Self::Keyframe => "keyframe",
            Self::Compositor => "compositor",
            Self::Asset => "asset",
            // F6：6 类描述符节点（docs/82 §5.1）
            Self::Shape2D => "shape2d",
            Self::Mesh => "mesh",
            Self::Transform => "transform",
            Self::Material => "material",
            Self::UV => "uv",
            Self::Extrude => "extrude",
        }
    }

    /// 按 `code_name` 大小写不敏感解析（未命中 → `ERR_NODE_TYPE_UNKNOWN`）。
    pub fn from_code_name(s: &str) -> Result<Self, VlimoError> {
        let low = s.to_ascii_lowercase();
        for k in [
            Self::Const,
            Self::Add,
            Self::Sub,
            Self::Mul,
            Self::Neg,
            Self::Box,
            Self::Actor,
            Self::MoveRule,
            Self::Goal,
            Self::Camera,
            Self::Keyframe,
            Self::Compositor,
            Self::Asset,
            Self::Shape2D,
            Self::Mesh,
            Self::Transform,
            Self::Material,
            Self::UV,
            Self::Extrude,
        ] {
            if k.code_name() == low {
                return Ok(k);
            }
        }
        Err(VlimoError::NodeTypeUnknown)
    }

    /// P2 追加的节点类型（disc 5..8）：**严禁**纳入 9..11（docs/51 §二 / R-P3-07）。
    pub fn is_p2(self) -> bool {
        matches!(self, Self::Box | Self::Actor | Self::MoveRule | Self::Goal)
    }

    /// P3 追加的节点类型（disc 9..11，docs/52 §5.1）。
    pub fn is_p3(self) -> bool {
        matches!(self, Self::Camera | Self::Keyframe | Self::Compositor)
    }

    /// F5 追加的节点类型（disc 12，docs/72 FR-F5-02）。
    pub fn is_f5(self) -> bool {
        matches!(self, Self::Asset)
    }

    /// F6 追加的 6 类几何/材质描述符节点（disc 13..18，docs/81 FR-F6-02）。
    pub fn is_f6(self) -> bool {
        matches!(
            self,
            Self::Shape2D | Self::Mesh | Self::Transform | Self::Material | Self::UV | Self::Extrude
        )
    }

    /// 准入的 `min_schema_version` 单调阶（docs/52 A-52-02 / docs/73 A-F5-17 / docs/82 §5.1）：
    /// 0..4→1、5..8→2、9..11→3、12→4、13..18→5。
    /// 准入判定为 `world.schema_version < kind.min_schema_version()`（单一判定源）。
    pub fn min_schema_version(self) -> u32 {
        if self.is_f6() {
            5
        } else if self.is_f5() {
            4
        } else if self.is_p3() {
            3
        } else if self.is_p2() {
            2
        } else {
            1
        }
    }

    /// 节点参数精确键集合（docs/53 §3.1，全必填、无默认值、`LeI64`）。
    /// 语义序不等于编码序：`params` 为 `BTreeMap`，编码序按 UTF-8 字节序（docs/45 C-01）。
    pub fn param_names(self) -> &'static [&'static str] {
        match self {
            Self::Const => &["value"],
            Self::Add | Self::Sub | Self::Mul | Self::Neg => &[],
            Self::Box => &["x", "y", "z", "sx", "sy", "sz"],
            Self::Actor => &["radius", "height", "x", "y", "z"],
            Self::MoveRule => &["dx", "dy", "step_max", "fall_dz"],
            Self::Goal => &["x", "y", "z", "sx", "sy", "sz", "horizon"],
            Self::Camera => &["x", "y", "z", "tx", "ty", "tz", "far", "half_span"],
            Self::Keyframe => &["t", "x", "y", "z", "tx", "ty", "tz"],
            Self::Compositor => &["w", "h", "frames", "t0", "dt"],
            // F5：声明序 == UTF-8 字节序 == BTreeMap 迭代序（docs/73 A-F5-15）
            Self::Asset => &["av", "h0", "h1", "h2", "h3", "kind", "len"],
            // F6：基础键并集（UTF-8 字节序；精确闭合由 validate_f6_params 按判别键分派；docs/82 §5.11）
            Self::Shape2D => &["cx","cy","h","kind","n","r","w","x","x0","x1","y","y0","y1"],
            Self::Mesh => &["av","h0","h1","h2","h3","kind","len","src","sx","sy","sz"],
            Self::Transform => &["rx","ry","rz","sx","sy","sz","tx","ty","tz"],
            Self::Material => &["a","av","b","g","h0","h1","h2","h3","kind","len","metallic","r","roughness","tex"],
            Self::UV => &["ot","ou","us","ut"],
            Self::Extrude => &["bevel","depth"],
        }
    }

    /// 参数键集合闭合 + 单键值约束校验（`node add` / `set-param` / tick 二次校验共用）。
    /// 缺键/多键/越界一律 `ERR_PARAM_TYPE`（状态零变更）。
    pub fn validate_params(
        kind: NodeType,
        params: &BTreeMap<ParamName, LeI64>,
    ) -> Result<(), VlimoError> {
        // F6：6 类节点按判别键分派精确键集合（A-F6-16）；旧 13 类分支逐行不变。
        if kind.is_f6() {
            return Self::validate_f6_params(kind, params);
        }
        let names = kind.param_names();
        if params.len() != names.len()
            || !names.iter().all(|k| params.contains_key(&CanonStr::new(k)))
        {
            return Err(VlimoError::ParamType);
        }
        for (k, v) in params {
            Self::validate_param_value(kind, k.as_str(), *v)?;
        }
        Ok(())
    }

    /// F6 判别键分派精确键集合闭合（docs/82 §5.3~§5.8 / docs/83 §4.1~§4.6）。
    /// 缺键/多键/点键索引不连续/判别值越界 → `ERR_PARAM_TYPE`；
    /// `polyline.n > MAX_POLYLINE_POINTS` → `BUDGET_EXCEEDED`。
    fn validate_f6_params(
        kind: NodeType,
        params: &BTreeMap<ParamName, LeI64>,
    ) -> Result<(), VlimoError> {
        let get = |k: &str| -> Result<i64, VlimoError> {
            params
                .get(&CanonStr::new(k))
                .map(|v| v.value())
                .ok_or(VlimoError::ParamType)
        };
        let exact = |keys: &[&str]| -> Result<(), VlimoError> {
            if params.len() != keys.len()
                || !keys.iter().all(|k| params.contains_key(&CanonStr::new(k)))
            {
                return Err(VlimoError::ParamType);
            }
            Ok(())
        };
        match kind {
            NodeType::Shape2D => {
                match get("kind")? {
                    0 => exact(&["h", "kind", "w", "x", "y"])?,
                    1 => exact(&["cx", "cy", "kind", "r"])?,
                    2 => {
                        let n = get("n")?;
                        if n < 2 {
                            return Err(VlimoError::ParamType);
                        }
                        if n > MAX_POLYLINE_POINTS {
                            return Err(VlimoError::BudgetExceeded);
                        }
                        // 结构化闭合：{"kind","n"} ∪ {p<i:04>x, p<i:04>y | i=0..n-1}
                        let expected = 2 + 2 * (n as usize);
                        if params.len() != expected
                            || !params.contains_key(&CanonStr::new("kind"))
                            || !params.contains_key(&CanonStr::new("n"))
                        {
                            return Err(VlimoError::ParamType);
                        }
                        for i in 0..n as usize {
                            if !params.contains_key(&CanonStr::new(&format!("p{i:04}x")))
                                || !params.contains_key(&CanonStr::new(&format!("p{i:04}y")))
                            {
                                return Err(VlimoError::ParamType);
                            }
                        }
                    }
                    3 => exact(&["kind", "x0", "x1", "y0", "y1"])?,
                    _ => return Err(VlimoError::ParamType),
                }
            }
            NodeType::Mesh => match get("src")? {
                0 => exact(&["av", "h0", "h1", "h2", "h3", "kind", "len", "src"])?,
                1 => exact(&["src", "sx", "sy", "sz"])?,
                _ => return Err(VlimoError::ParamType),
            },
            NodeType::Transform => exact(&["rx", "ry", "rz", "sx", "sy", "sz", "tx", "ty", "tz"])?,
            NodeType::Material => match get("tex")? {
                0 => exact(&["a", "b", "g", "metallic", "r", "roughness", "tex"])?,
                1 => exact(&[
                    "a", "av", "b", "g", "h0", "h1", "h2", "h3", "kind", "len", "metallic", "r",
                    "roughness", "tex",
                ])?,
                _ => return Err(VlimoError::ParamType),
            },
            NodeType::UV => exact(&["ot", "ou", "us", "ut"])?,
            NodeType::Extrude => exact(&["bevel", "depth"])?,
            _ => return Err(VlimoError::ParamType),
        }
        for (k, v) in params {
            Self::validate_param_value(kind, k.as_str(), *v)?;
        }
        Ok(())
    }

    /// Shape2D polyline 结构化点键谓词 `^p[0-9]{4}[xy]$`（docs/82 §5.3 / FZ-83-05）。
    pub fn is_shape2d_point_key(key: &str) -> bool {
        let b = key.as_bytes();
        b.len() == 6
            && b[0] == b'p'
            && b[1..5].iter().all(|c| c.is_ascii_digit())
            && (b[5] == b'x' || b[5] == b'y')
    }

    /// 单键校验：键必须属于该类型参数集合，且值满足约束（全部约束均为单键独立判定）。
    pub fn validate_param_value(kind: NodeType, key: &str, value: LeI64) -> Result<(), VlimoError> {
        if !kind.param_names().contains(&key)
            && !(kind == NodeType::Shape2D && Self::is_shape2d_point_key(key))
        {
            return Err(VlimoError::ParamType);
        }
        let v = value.value();
        match (kind, key) {
            // Box：sx/sy/sz > 0
            (NodeType::Box, "sx") | (NodeType::Box, "sy") | (NodeType::Box, "sz") => {
                if v <= 0 {
                    return Err(VlimoError::ParamType);
                }
            }
            // Actor：radius/height > 0
            (NodeType::Actor, "radius") | (NodeType::Actor, "height") => {
                if v <= 0 {
                    return Err(VlimoError::ParamType);
                }
            }
            // MoveRule：step_max >= 0, fall_dz >= 0
            (NodeType::MoveRule, "step_max") | (NodeType::MoveRule, "fall_dz") => {
                if v < 0 {
                    return Err(VlimoError::ParamType);
                }
            }
            // Goal：sx/sy/sz > 0，1 <= horizon <= 60
            (NodeType::Goal, "sx") | (NodeType::Goal, "sy") | (NodeType::Goal, "sz") => {
                if v <= 0 {
                    return Err(VlimoError::ParamType);
                }
            }
            (NodeType::Goal, "horizon") => {
                if !(1..=60).contains(&v) {
                    return Err(VlimoError::ParamType);
                }
            }
            // P3 Camera：far > 0, half_span > 0（docs/53 §3.1；无 near 平面，A-P3-04）
            (NodeType::Camera, "far") | (NodeType::Camera, "half_span") => {
                if v <= 0 {
                    return Err(VlimoError::ParamType);
                }
            }
            // P3 Keyframe：t >= 0
            (NodeType::Keyframe, "t") => {
                if v < 0 {
                    return Err(VlimoError::ParamType);
                }
            }
            // P3 Compositor：w,h ∈ [1,4096]；frames ∈ [1,120]；t0 ∈ [0,3_600_000]；dt ∈ [1,60_000]
            (NodeType::Compositor, "w") | (NodeType::Compositor, "h") => {
                if !(1..=4096).contains(&v) {
                    return Err(VlimoError::ParamType);
                }
            }
            (NodeType::Compositor, "frames") => {
                if !(1..=120).contains(&v) {
                    return Err(VlimoError::ParamType);
                }
            }
            (NodeType::Compositor, "t0") => {
                if !(0..=3_600_000).contains(&v) {
                    return Err(VlimoError::ParamType);
                }
            }
            (NodeType::Compositor, "dt") => {
                if !(1..=60_000).contains(&v) {
                    return Err(VlimoError::ParamType);
                }
            }
            // F5 Asset：7 键闭合，单键约束（h0..h3 任意 i64，跨键语义由资产层校验）
            (NodeType::Asset, "av") => {
                if v != 1 {
                    return Err(VlimoError::ParamType);
                }
            }
            (NodeType::Asset, "kind") => {
                if !(0..=2).contains(&v) {
                    return Err(VlimoError::ParamType);
                }
            }
            (NodeType::Asset, "len") => {
                if !(1..=ASSET_MAX_BYTES).contains(&v) {
                    return Err(VlimoError::ParamType);
                }
            }
            // F6 Shape2D：判别键 kind + 图元单键约束（docs/82 §5.3 / docs/83 §4.1）
            (NodeType::Shape2D, "kind") => {
                if !(0..=3).contains(&v) {
                    return Err(VlimoError::ParamType);
                }
            }
            (NodeType::Shape2D, "x")
            | (NodeType::Shape2D, "y")
            | (NodeType::Shape2D, "cx")
            | (NodeType::Shape2D, "cy")
            | (NodeType::Shape2D, "x0")
            | (NodeType::Shape2D, "x1")
            | (NodeType::Shape2D, "y0")
            | (NodeType::Shape2D, "y1") => {
                if !(-SCENE_COORD_LIMIT..=SCENE_COORD_LIMIT).contains(&v) {
                    return Err(VlimoError::ParamType);
                }
            }
            (NodeType::Shape2D, "w")
            | (NodeType::Shape2D, "h")
            | (NodeType::Shape2D, "r") => {
                if !(1..=SCENE_COORD_LIMIT).contains(&v) {
                    return Err(VlimoError::ParamType);
                }
            }
            (NodeType::Shape2D, "n") => {
                if v < 2 {
                    return Err(VlimoError::ParamType);
                }
                if v > MAX_POLYLINE_POINTS {
                    return Err(VlimoError::BudgetExceeded);
                }
            }
            (NodeType::Shape2D, key) if Self::is_shape2d_point_key(key) => {
                if !(-SCENE_COORD_LIMIT..=SCENE_COORD_LIMIT).contains(&v) {
                    return Err(VlimoError::ParamType);
                }
            }
            // F6 Mesh：src=0 AssetRef / src=1 box（docs/82 §5.4 / docs/83 §4.2）
            (NodeType::Mesh, "src") => {
                if !(0..=1).contains(&v) {
                    return Err(VlimoError::ParamType);
                }
            }
            (NodeType::Mesh, "av") => {
                if v != 1 {
                    return Err(VlimoError::ParamType);
                }
            }
            (NodeType::Mesh, "kind") => {
                if !(0..=1).contains(&v) {
                    return Err(VlimoError::ParamType);
                }
            }
            (NodeType::Mesh, "len") => {
                if !(1..=ASSET_MAX_BYTES).contains(&v) {
                    return Err(VlimoError::ParamType);
                }
            }
            (NodeType::Mesh, "sx") | (NodeType::Mesh, "sy") | (NodeType::Mesh, "sz") => {
                if !(1..=SCENE_COORD_LIMIT).contains(&v) {
                    return Err(VlimoError::ParamType);
                }
            }
            // F6 Transform：定点 TRS（docs/82 §5.5 / docs/83 §4.3）
            (NodeType::Transform, "rx")
            | (NodeType::Transform, "ry")
            | (NodeType::Transform, "rz") => {
                if !(-SCENE_MAX_MILLI_DEGREE..=SCENE_MAX_MILLI_DEGREE).contains(&v) {
                    return Err(VlimoError::ParamType);
                }
            }
            (NodeType::Transform, "sx")
            | (NodeType::Transform, "sy")
            | (NodeType::Transform, "sz") => {
                if !(1..=SCENE_MAX_MILLI_SCALE).contains(&v) {
                    return Err(VlimoError::ParamType);
                }
            }
            (NodeType::Transform, "tx")
            | (NodeType::Transform, "ty")
            | (NodeType::Transform, "tz") => {
                if !(-SCENE_COORD_LIMIT..=SCENE_COORD_LIMIT).contains(&v) {
                    return Err(VlimoError::ParamType);
                }
            }
            // F6 Material：PBR 整数/定点 + PNG AssetRef（docs/82 §5.6 / docs/83 §4.4）
            (NodeType::Material, "tex") => {
                if !(0..=1).contains(&v) {
                    return Err(VlimoError::ParamType);
                }
            }
            (NodeType::Material, "r")
            | (NodeType::Material, "g")
            | (NodeType::Material, "b")
            | (NodeType::Material, "a") => {
                if !(0..=255).contains(&v) {
                    return Err(VlimoError::ParamType);
                }
            }
            (NodeType::Material, "metallic") | (NodeType::Material, "roughness") => {
                if !(0..=1000).contains(&v) {
                    return Err(VlimoError::ParamType);
                }
            }
            (NodeType::Material, "av") => {
                if v != 1 {
                    return Err(VlimoError::ParamType);
                }
            }
            (NodeType::Material, "kind") => {
                if v != 2 {
                    return Err(VlimoError::ParamType);
                }
            }
            (NodeType::Material, "len") => {
                if !(1..=ASSET_MAX_BYTES).contains(&v) {
                    return Err(VlimoError::ParamType);
                }
            }
            // F6 UV：定点变换（docs/82 §5.7 / docs/83 §4.5）
            (NodeType::UV, "us") | (NodeType::UV, "ut") => {
                if !(1..=SCENE_MAX_MILLI_SCALE).contains(&v) {
                    return Err(VlimoError::ParamType);
                }
            }
            (NodeType::UV, "ou") | (NodeType::UV, "ot") => {
                if !(-SCENE_MAX_MILLI_SCALE..=SCENE_MAX_MILLI_SCALE).contains(&v) {
                    return Err(VlimoError::ParamType);
                }
            }
            // F6 Extrude：depth / bevel（docs/82 §5.8 / docs/83 §4.6）
            (NodeType::Extrude, "depth") => {
                if !(1..=SCENE_COORD_LIMIT).contains(&v) {
                    return Err(VlimoError::ParamType);
                }
            }
            (NodeType::Extrude, "bevel") => {
                if !(0..=SCENE_COORD_LIMIT).contains(&v) {
                    return Err(VlimoError::ParamType);
                }
            }
            _ => {}
        }
        Ok(())
    }

    pub fn input_ports(self) -> &'static [&'static str] {
        match self {
            Self::Const => &[],
            Self::Add | Self::Sub | Self::Mul => &["a", "b"],
            Self::Neg => &["a"],
            Self::Box | Self::Actor | Self::Goal => &[],
            Self::MoveRule => &["actor"],
            // P3：Camera 无输入端口；Keyframe/Compositor 语义必填 `camera`（docs/53 §2.1）
            Self::Camera => &[],
            Self::Keyframe | Self::Compositor => &["camera"],
            // F5：Asset 为描述符节点，无输入端口（docs/72 FR-F5-02）
            Self::Asset => &[],
            // F6：仅 Transform 与 Extrude 有输入端口（docs/82 §5.1）
            Self::Shape2D | Self::Mesh | Self::Material | Self::UV => &[],
            Self::Transform => &["input"],
            Self::Extrude => &["contour"],
        }
    }
}

/// 状态写入指令（唯一位置写入口 `world::apply_actor_moves` 的入参）。
/// 定义在状态主权 crate：领域 crate（`vibeloom-game`）只产出它，不自行写 World。
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ActorMove {
    pub node_id: NodeId,
    pub x: i64,
    pub y: i64,
    pub z: i64,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Node {
    pub node_id: NodeId,
    pub kind: NodeType,
    pub params: BTreeMap<ParamName, LeI64>,
    pub inputs: BTreeMap<PortName, LinkId>,
    pub value_cache: Option<LeI128>,
    pub cache_fingerprint: Option<LogicalHash>,
}
impl Node {
    pub fn new(node_id: NodeId, kind: NodeType, params: BTreeMap<ParamName, LeI64>) -> Self {
        Self {
            node_id,
            kind,
            params,
            inputs: BTreeMap::new(),
            value_cache: None,
            cache_fingerprint: None,
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Edge {
    pub link_id: LinkId,
    pub from_node: NodeId,
    pub from_port: PortName,
    pub to_node: NodeId,
    pub to_port: PortName,
}

#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub struct RngState {
    pub state: LeU64,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct ComponentState {
    pub module_id: ModuleId,
    pub abi_version: LeU32,
    pub projection: BTreeMap<ParamName, LeI64>,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct ResourceMeta {
    pub resource_id: ResourceId,
    pub kind: CanonStr,
    pub logical_ref: CanonStr,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum CommandPayload {
    NodeAdd { kind: NodeType, params: BTreeMap<ParamName, LeI64> },
    NodeRemove { node_id: NodeId },
    SetParam { node_id: NodeId, key: ParamName, value: LeI64 },
    Link { from_node: NodeId, from_port: PortName, to_node: NodeId, to_port: PortName },
    Unlink { link_id: LinkId },
    Step { ticks: LeU32 },
}

impl CommandPayload {
    fn tag(&self) -> u32 {
        match self {
            Self::NodeAdd { .. } => 0,
            Self::NodeRemove { .. } => 1,
            Self::SetParam { .. } => 2,
            Self::Link { .. } => 3,
            Self::Unlink { .. } => 4,
            Self::Step { .. } => 5,
        }
    }
}

impl Serialize for CommandPayload {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // postcard 对 tuple 不写长度，仅顺序输出各元素 → 判别式 LeU32 + 顺序字段
        let mut tup = serializer.serialize_tuple(2)?;
        tup.serialize_element(&LeU32::new(self.tag()))?;
        match self {
            Self::NodeAdd { kind, params } => {
                tup.serialize_element(kind)?;
                tup.serialize_element(params)?;
            }
            Self::NodeRemove { node_id } => {
                tup.serialize_element(node_id)?;
            }
            Self::SetParam { node_id, key, value } => {
                tup.serialize_element(node_id)?;
                tup.serialize_element(key)?;
                tup.serialize_element(value)?;
            }
            Self::Link { from_node, from_port, to_node, to_port } => {
                tup.serialize_element(from_node)?;
                tup.serialize_element(from_port)?;
                tup.serialize_element(to_node)?;
                tup.serialize_element(to_port)?;
            }
            Self::Unlink { link_id } => {
                tup.serialize_element(link_id)?;
            }
            Self::Step { ticks } => {
                tup.serialize_element(ticks)?;
            }
        }
        tup.end()
    }
}

impl<'de> Deserialize<'de> for CommandPayload {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct PayloadVisitor;
        impl<'de> Visitor<'de> for PayloadVisitor {
            type Value = CommandPayload;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                write!(f, "CommandPayload discriminant + fields")
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
                fn need<'de, T: Deserialize<'de>, A: SeqAccess<'de>>(
                    seq: &mut A,
                    v: &PayloadVisitor,
                ) -> Result<T, A::Error> {
                    seq.next_element::<T>()?
                        .ok_or_else(|| de::Error::invalid_length(0, v))
                }
                let tag = need::<LeU32, A>(&mut seq, &self)?.value();
                match tag {
                    0 => Ok(CommandPayload::NodeAdd {
                        kind: need(&mut seq, &self)?,
                        params: need(&mut seq, &self)?,
                    }),
                    1 => Ok(CommandPayload::NodeRemove { node_id: need(&mut seq, &self)? }),
                    2 => Ok(CommandPayload::SetParam {
                        node_id: need(&mut seq, &self)?,
                        key: need(&mut seq, &self)?,
                        value: need(&mut seq, &self)?,
                    }),
                    3 => Ok(CommandPayload::Link {
                        from_node: need(&mut seq, &self)?,
                        from_port: need(&mut seq, &self)?,
                        to_node: need(&mut seq, &self)?,
                        to_port: need(&mut seq, &self)?,
                    }),
                    4 => Ok(CommandPayload::Unlink { link_id: need(&mut seq, &self)? }),
                    5 => Ok(CommandPayload::Step { ticks: need(&mut seq, &self)? }),
                    _ => Err(de::Error::custom("unknown CommandPayload tag")),
                }
            }
        }
        deserializer.deserialize_tuple(usize::MAX, PayloadVisitor)
    }
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Command {
    pub cmd_id: CmdId,
    pub kind: CommandKind,
    pub payload: CommandPayload,
    pub status: CommandStatus,
    pub enqueue_tick: LeU64,
    pub cost: Cost,
}

impl Command {
    pub fn kind_of(payload: &CommandPayload) -> CommandKind {
        match payload {
            CommandPayload::NodeAdd { .. } => CommandKind::NodeAdd,
            CommandPayload::NodeRemove { .. } => CommandKind::NodeRemove,
            CommandPayload::SetParam { .. } => CommandKind::SetParam,
            CommandPayload::Link { .. } => CommandKind::Link,
            CommandPayload::Unlink { .. } => CommandKind::Unlink,
            CommandPayload::Step { .. } => CommandKind::Step,
        }
    }
    pub fn new(cmd_id: CmdId, kind: CommandKind, payload: CommandPayload, enqueue_tick: LeU64, cost: u32) -> Self {
        Self {
            cmd_id,
            kind,
            payload,
            status: CommandStatus::Pending,
            enqueue_tick,
            cost: LeU32::new(cost),
        }
    }
    pub fn base_cost(kind: CommandKind, payload: &CommandPayload) -> u32 {
        match kind {
            CommandKind::NodeAdd => 10,
            CommandKind::NodeRemove => 5,
            CommandKind::SetParam => 1,
            CommandKind::Link | CommandKind::Unlink => 2,
            CommandKind::Step => match payload {
                CommandPayload::Step { ticks } => ticks.value().saturating_mul(2).max(1),
                _ => 1,
            },
        }
    }
}

/// 因果事件（11 字段，落盘行式 JSON；chain_hash 由前序事件链接算出）。
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Event {
    pub seq: LeU64,
    pub event_type: EventType,
    pub tick: LeU64,
    pub cmd_ids: Vec<CmdId>,
    pub input_digest: LogicalHash,
    pub affected_nodes: Vec<NodeId>,
    pub validate_result: ValidateResult,
    pub hash_before: LogicalHash,
    pub hash_after: LogicalHash,
    pub restore_source_sid: Option<SnapshotId>,
    pub chain_hash: LogicalHash,
}

/// chain_hash canonical 预映像（docs/28 §二 GH-E1/E2 锁定口径）。
/// SEC-03：必须覆盖 Event 的全部 10 个非链字段（含 input_digest 与 restore_source_sid），
/// 否则篡改这两字段后 verify 仍通过，破坏"篡改任一字段必检出"承诺。
/// 字段声明序与 Event 定义一致：seq, event_type, tick, cmd_ids, input_digest,
/// affected_nodes, validate_result, hash_before, hash_after, restore_source_sid。
#[derive(Serialize)]
pub struct EventWithoutChain<'a> {
    pub seq: LeU64,
    pub event_type: EventType,
    pub tick: LeU64,
    pub cmd_ids: &'a [CmdId],
    pub input_digest: LogicalHash,
    pub affected_nodes: &'a [NodeId],
    pub validate_result: ValidateResult,
    pub hash_before: LogicalHash,
    pub hash_after: LogicalHash,
    pub restore_source_sid: &'a Option<SnapshotId>,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct GraphSnapshot {
    pub nodes: BTreeMap<NodeId, Node>,
    pub edges: BTreeMap<LinkId, Edge>,
}

/// SnapshotPayload 10 字段（docs/22 §8, docs/24 §2.2），缺一即回放漂移。
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct SnapshotPayload {
    pub graph: GraphSnapshot,
    pub components: BTreeMap<ModuleId, ComponentState>,
    pub resources: BTreeMap<ResourceId, ResourceMeta>,
    pub rng: RngState,
    pub tick: LeU64,
    pub eval_mode: EvalMode,
    pub pending_commands: BTreeMap<CmdId, Command>,
    pub schema_version: LeU32,
    pub snapshot_id: SnapshotId,
    pub logical_hash: LogicalHash,
}

/// 逻辑状态投影：哈希白名单唯一权威定义（docs/22 §6, docs/26 §2.1）。
/// 严禁出现 value_cache / cache_fingerprint / components / resources / layout 等字段。
#[derive(Serialize)]
pub struct LogicalStateProjection {
    pub nodes: BTreeMap<NodeId, NodeProjection>,
    pub edges: BTreeMap<LinkId, EdgeProjection>,
    pub eval_mode: LeU32,
    pub rng_state: LeU64,
    pub tick: LeU64,
    pub pending: BTreeMap<CmdId, CommandProjection>,
}

#[derive(Serialize)]
pub struct NodeProjection {
    pub kind: LeU32,
    pub params: BTreeMap<ParamName, LeI64>,
    pub inputs: BTreeMap<PortName, LinkId>,
}

#[derive(Serialize)]
pub struct EdgeProjection {
    pub from_node: NodeId,
    pub from_port: PortName,
    pub to_node: NodeId,
    pub to_port: PortName,
}

#[derive(Serialize)]
pub struct CommandProjection {
    pub kind: LeU32,
    pub payload: CommandPayload,
    pub status: LeU32,
    pub enqueue_tick: LeU64,
    pub cost: LeU32,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codec::{CanonStr, LeI64};
    #[test]
    fn discriminant_lock() {
        assert_eq!(NodeType::Const as u32, 0);
        assert_eq!(NodeType::Asset as u32, 12);
        assert_eq!(NodeType::Add as u32, 1);
        assert_eq!(NodeType::Sub as u32, 2);
        assert_eq!(NodeType::Mul as u32, 3);
        assert_eq!(NodeType::Neg as u32, 4);
        assert_eq!(EvalMode::Edit as u32, 0);
        assert_eq!(EvalMode::Sim as u32, 1);
        assert_eq!(EvalMode::Render as u32, 2);
        assert_eq!(CommandStatus::Pending as u32, 0);
        assert_eq!(CommandStatus::Applied as u32, 1);
        assert_eq!(CommandStatus::Rejected as u32, 2);
        assert_eq!(CommandStatus::BudgetQueued as u32, 3);
        assert_eq!(EventType::TxnApplied as u32, 0);
        assert_eq!(EventType::TickHash as u32, 1);
        assert_eq!(EventType::Restore as u32, 2);
        assert_eq!(EventType::Validate as u32, 3);
        assert_eq!(EventType::Rejected as u32, 4);
        assert_eq!(EventType::Budget as u32, 5);
        assert_eq!(CommandKind::NodeAdd as u32, 0);
        assert_eq!(CommandKind::Step as u32, 5);
        assert_eq!(ValidateResult::Pass as u32, 0);
        assert_eq!(ValidateResult::Fail as u32, 1);
        // F6 判别式只追加 13..18（docs/82 §5.1 / docs/83 §3.1）
        assert_eq!(NodeType::Shape2D as u32, 13);
        assert_eq!(NodeType::Mesh as u32, 14);
        assert_eq!(NodeType::Transform as u32, 15);
        assert_eq!(NodeType::Material as u32, 16);
        assert_eq!(NodeType::UV as u32, 17);
        assert_eq!(NodeType::Extrude as u32, 18);
        for (k, name, ports) in [
            (NodeType::Shape2D, "shape2d", &[] as &[&str]),
            (NodeType::Mesh, "mesh", &[]),
            (NodeType::Transform, "transform", &["input"]),
            (NodeType::Material, "material", &[]),
            (NodeType::UV, "uv", &[]),
            (NodeType::Extrude, "extrude", &["contour"]),
        ] {
            assert_eq!(k.code_name(), name);
            assert_eq!(NodeType::from_code_name(name).unwrap(), k);
            assert!(k.is_f6());
            assert_eq!(k.min_schema_version(), 5);
            assert_eq!(k.input_ports(), ports);
        }
        assert_eq!(NodeType::from_code_name("SHAPE2D").unwrap(), NodeType::Shape2D);
        assert_eq!(NodeType::from_code_name("EXTRUDE").unwrap(), NodeType::Extrude);
        // param_names() 基础键并集 UTF-8 字节序
        for (k, expected) in [
            (NodeType::Shape2D, ["cx","cy","h","kind","n","r","w","x","x0","x1","y","y0","y1"].as_slice()),
            (NodeType::Mesh, ["av","h0","h1","h2","h3","kind","len","src","sx","sy","sz"].as_slice()),
            (NodeType::Transform, ["rx","ry","rz","sx","sy","sz","tx","ty","tz"].as_slice()),
            (NodeType::Material, ["a","av","b","g","h0","h1","h2","h3","kind","len","metallic","r","roughness","tex"].as_slice()),
            (NodeType::UV, ["ot","ou","us","ut"].as_slice()),
            (NodeType::Extrude, ["bevel","depth"].as_slice()),
        ] {
            assert_eq!(k.param_names(), expected);
            let mut sorted = expected.to_vec();
            sorted.sort_unstable();
            assert_eq!(sorted, expected, "{k:?} param_names 必须为 UTF-8 字节序");
        }
    }
    #[test]
    fn logical_hash_hex_roundtrip() {
        let raw = [0xabu8; 32];
        let h = LogicalHash::from_bytes(raw);
        assert_eq!(LogicalHash::from_hex(&h.to_hex()).unwrap(), h);
        assert!(LogicalHash::from_hex("0x1234").is_err());
    }
    #[test]
    fn command_payload_roundtrip() {
        let mut params = BTreeMap::new();
        params.insert(CanonStr::new("value"), LeI64::new(-7));
        let p = CommandPayload::NodeAdd { kind: NodeType::Const, params };
        let b = postcard::to_allocvec(&p).unwrap();
        assert_eq!(postcard::from_bytes::<CommandPayload>(&b).unwrap(), p);
    }
}
