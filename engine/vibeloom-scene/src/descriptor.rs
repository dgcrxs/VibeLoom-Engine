//! 6 类 F6 描述符的结构化表示 + 由 `&Node` 解析（调用 `vibeloom_world::types` 单一校验；全只读）。
//! 本模块只做参数解读，不做跨键/跨节点/资产库校验（分别归 `binding.rs` / `derive.rs`）。
use std::collections::BTreeMap;
use vibeloom_world::{CanonStr, LeI64, NodeType, VlimoError};

fn get(params: &BTreeMap<CanonStr, LeI64>, key: &str) -> Result<i64, VlimoError> {
    params
        .get(&CanonStr::new(key))
        .map(|v| v.value())
        .ok_or(VlimoError::ParamType)
}

/// `Shape2D` 判别键 `kind ∈ {0,1,2,3}` 的结构化解读。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Shape2DDesc {
    Rect { x: i64, y: i64, w: i64, h: i64 },
    Circle { cx: i64, cy: i64, r: i64 },
    Polyline { n: i64, points: Vec<[i64; 2]> },
    Line { x0: i64, y0: i64, x1: i64, y1: i64 },
}

impl Shape2DDesc {
    pub fn from_params(params: &BTreeMap<CanonStr, LeI64>) -> Result<Self, VlimoError> {
        NodeType::validate_params(NodeType::Shape2D, params)?;
        Ok(match get(params, "kind")? {
            0 => Self::Rect {
                x: get(params, "x")?,
                y: get(params, "y")?,
                w: get(params, "w")?,
                h: get(params, "h")?,
            },
            1 => Self::Circle {
                cx: get(params, "cx")?,
                cy: get(params, "cy")?,
                r: get(params, "r")?,
            },
            2 => {
                let n = get(params, "n")?;
                let mut points = Vec::with_capacity(n as usize);
                for i in 0..n as usize {
                    points.push([get(params, &format!("p{i:04}x"))?, get(params, &format!("p{i:04}y"))?]);
                }
                Self::Polyline { n, points }
            }
            3 => Self::Line {
                x0: get(params, "x0")?,
                y0: get(params, "y0")?,
                x1: get(params, "x1")?,
                y1: get(params, "y1")?,
            },
            _ => return Err(VlimoError::ParamType),
        })
    }

    pub fn contour_kind(&self) -> i64 {
        match self {
            Self::Rect { .. } => 0,
            Self::Circle { .. } => 1,
            Self::Polyline { .. } => 2,
            Self::Line { .. } => 3,
        }
    }
}

/// `Mesh` 判别键 `src ∈ {0,1}` 的结构化解读。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MeshRefDesc {
    AssetRef { av: i64, h: [i64; 4], kind: i64, len: i64 },
    Box { sx: i64, sy: i64, sz: i64 },
}

impl MeshRefDesc {
    pub fn from_params(params: &BTreeMap<CanonStr, LeI64>) -> Result<Self, VlimoError> {
        NodeType::validate_params(NodeType::Mesh, params)?;
        Ok(match get(params, "src")? {
            0 => Self::AssetRef {
                av: get(params, "av")?,
                h: [
                    get(params, "h0")?,
                    get(params, "h1")?,
                    get(params, "h2")?,
                    get(params, "h3")?,
                ],
                kind: get(params, "kind")?,
                len: get(params, "len")?,
            },
            1 => Self::Box {
                sx: get(params, "sx")?,
                sy: get(params, "sy")?,
                sz: get(params, "sz")?,
            },
            _ => return Err(VlimoError::ParamType),
        })
    }
}

/// `Transform` 定点 TRS（9 键）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransformDesc {
    pub tx: i64,
    pub ty: i64,
    pub tz: i64,
    pub rx: i64,
    pub ry: i64,
    pub rz: i64,
    pub sx: i64,
    pub sy: i64,
    pub sz: i64,
}

impl TransformDesc {
    pub fn from_params(params: &BTreeMap<CanonStr, LeI64>) -> Result<Self, VlimoError> {
        NodeType::validate_params(NodeType::Transform, params)?;
        Ok(Self {
            tx: get(params, "tx")?,
            ty: get(params, "ty")?,
            tz: get(params, "tz")?,
            rx: get(params, "rx")?,
            ry: get(params, "ry")?,
            rz: get(params, "rz")?,
            sx: get(params, "sx")?,
            sy: get(params, "sy")?,
            sz: get(params, "sz")?,
        })
    }
}

/// `Material` 判别键 `tex ∈ {0,1}` 的结构化解读（含可选 PNG AssetRef）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MaterialDesc {
    pub r: i64,
    pub g: i64,
    pub b: i64,
    pub a: i64,
    pub metallic: i64,
    pub roughness: i64,
    pub tex: i64,
    pub tex_ref: Option<[i64; 4]>,
    pub tex_len: i64,
}

impl MaterialDesc {
    pub fn from_params(params: &BTreeMap<CanonStr, LeI64>) -> Result<Self, VlimoError> {
        NodeType::validate_params(NodeType::Material, params)?;
        let tex = get(params, "tex")?;
        let (tex_ref, tex_len) = if tex == 1 {
            (
                Some([
                    get(params, "h0")?,
                    get(params, "h1")?,
                    get(params, "h2")?,
                    get(params, "h3")?,
                ]),
                get(params, "len")?,
            )
        } else {
            (None, 0)
        };
        Ok(Self {
            r: get(params, "r")?,
            g: get(params, "g")?,
            b: get(params, "b")?,
            a: get(params, "a")?,
            metallic: get(params, "metallic")?,
            roughness: get(params, "roughness")?,
            tex,
            tex_ref,
            tex_len,
        })
    }
}

/// `UV` 定点变换（4 键）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UVDesc {
    pub us: i64,
    pub ut: i64,
    pub ou: i64,
    pub ot: i64,
}

impl UVDesc {
    pub fn from_params(params: &BTreeMap<CanonStr, LeI64>) -> Result<Self, VlimoError> {
        NodeType::validate_params(NodeType::UV, params)?;
        Ok(Self {
            us: get(params, "us")?,
            ut: get(params, "ut")?,
            ou: get(params, "ou")?,
            ot: get(params, "ot")?,
        })
    }
}

/// `Extrude` 程序化算子参数（2 键；`contour` 端口绑定归 `binding.rs`）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExtrudeDesc {
    pub depth: i64,
    pub bevel: i64,
}

impl ExtrudeDesc {
    pub fn from_params(params: &BTreeMap<CanonStr, LeI64>) -> Result<Self, VlimoError> {
        NodeType::validate_params(NodeType::Extrude, params)?;
        Ok(Self {
            depth: get(params, "depth")?,
            bevel: get(params, "bevel")?,
        })
    }
}
