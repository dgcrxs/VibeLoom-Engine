//! `SceneGraphDescription` 及全部子 DTO（字段声明序 = JSON 键序；全整数、零 `null`）
//! 与只读投影入口 `project_scene_graph` / `scene_graph_json` / `scene_meshes`（docs/82 §7 / §8.1）。
use crate::binding::{validate_asset_ref, validate_bindings};
use crate::canonical::canonical_json_line;
use crate::derive::{derive_extrude, derive_mesh_node};
use crate::hash::{derived_hash_of, scene_graph_hash, SceneGraphPreimage};
use crate::limits::*;
use crate::report::{MeshItem, SceneMeshReport};
use serde::Serialize;
use std::collections::BTreeMap;
use vibeloom_asset::AssetStore;
use vibeloom_world::{check_schema_version, CanonStr, NodeId, NodeType, VlimoError, World};

#[derive(Clone, Debug, Serialize)]
pub struct Units {
    pub length: &'static str,
    pub time: &'static str,
    pub fixed_scale: u64,
}

impl Default for Units {
    fn default() -> Self {
        Self {
            length: UNITS_LENGTH,
            time: UNITS_TIME,
            fixed_scale: UNITS_FIXED_SCALE,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct RenderHints {
    pub backend_hint: &'static str,
    pub line_width: i64,
}

impl Default for RenderHints {
    fn default() -> Self {
        Self {
            backend_hint: RENDER_HINTS_BACKEND,
            line_width: RENDER_HINTS_LINE_WIDTH,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct SceneNodeItem {
    pub node_id: String,
    pub kind: &'static str,
    pub params: BTreeMap<String, i64>,
}

/// `shape2d[].data`：按图元精确键集合，UTF-8 字节序声明，全整数。
#[derive(Clone, Debug, Serialize)]
#[serde(untagged)]
pub enum Shape2DData {
    Rect { h: i64, w: i64, x: i64, y: i64 },
    Circle { cx: i64, cy: i64, r: i64 },
    Polyline { n: i64, points: Vec<[i64; 2]> },
    Line { x0: i64, x1: i64, y0: i64, y1: i64 },
}

impl Shape2DData {
    pub fn kind_name(&self) -> &'static str {
        match self {
            Self::Rect { .. } => "rect",
            Self::Circle { .. } => "circle",
            Self::Polyline { .. } => "polyline",
            Self::Line { .. } => "line",
        }
    }

    pub fn kind_code(&self) -> i64 {
        match self {
            Self::Rect { .. } => 0,
            Self::Circle { .. } => 1,
            Self::Polyline { .. } => 2,
            Self::Line { .. } => 3,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Shape2DItem {
    pub node_id: String,
    pub kind: &'static str,
    pub data: Shape2DData,
}

#[derive(Clone, Debug, Serialize)]
pub struct TransformItem {
    pub node_id: String,
    pub bind: String,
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

#[derive(Clone, Debug, Serialize)]
pub struct MaterialItem {
    pub node_id: String,
    pub r: i64,
    pub g: i64,
    pub b: i64,
    pub a: i64,
    pub metallic: i64,
    pub roughness: i64,
    pub tex: i64,
    pub tex_len: i64,
    pub tex_sha256: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct UVItem {
    pub node_id: String,
    pub us: i64,
    pub ut: i64,
    pub ou: i64,
    pub ot: i64,
}

/// `mesh_refs[]` 元素：9 键（docs/84 D-84-01），`src` 判别，空真用哨兵非 `null`。
#[derive(Clone, Debug, Serialize)]
pub struct MeshRefItem {
    pub node_id: String,
    pub src: i64,
    pub kind: &'static str,
    pub sha256: String,
    pub byte_len: i64,
    pub av: i64,
    pub sx: i64,
    pub sy: i64,
    pub sz: i64,
}

/// `derived_meshes[]` 元素（9 键，声明序 = JSON 键序）。
#[derive(Clone, Debug, Serialize)]
pub struct DerivedMeshItem {
    pub node_id: String,
    pub source_kind: &'static str,
    pub derive_tag: u32,
    pub vertex_count: i64,
    pub face_count: i64,
    pub vertices: Vec<[i64; 3]>,
    pub faces: Vec<[i64; 3]>,
    pub params: BTreeMap<String, i64>,
    pub derived_hash: String,
}

impl DerivedMeshItem {
    /// 计算并回填 `derived_hash`（排除自身；4B 前缀为 derive_tag）。
    pub fn with_hash(mut self) -> Result<Self, VlimoError> {
        let h = derived_hash_of(&self)?;
        self.derived_hash = h;
        Ok(self)
    }
}

/// `SceneGraphDescription` 顶层 14 键（`render_hints` 可选，不进哈希）。
#[derive(Clone, Debug, Serialize)]
pub struct SceneGraphDescription {
    pub format_version: u32,
    pub scene_graph_schema_version: u32,
    pub world_schema_version: u32,
    pub source_hash: String,
    pub scene_graph_hash: String,
    pub units: Units,
    pub nodes: Vec<SceneNodeItem>,
    pub shape2d: Vec<Shape2DItem>,
    pub transform: Vec<TransformItem>,
    pub material: Vec<MaterialItem>,
    pub uv: Vec<UVItem>,
    pub mesh_refs: Vec<MeshRefItem>,
    pub derived_meshes: Vec<DerivedMeshItem>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub render_hints: Option<RenderHints>,
}

fn get_param<'a>(params: &'a BTreeMap<CanonStr, vibeloom_world::LeI64>, key: &str) -> Result<i64, VlimoError> {
    params
        .get(&CanonStr::new(key))
        .map(|v| v.value())
        .ok_or(VlimoError::ParamType)
}

fn hash_hex(d: &[u8; 32]) -> String {
    let mut s = String::with_capacity(66);
    s.push_str("0x");
    for b in d {
        s.push_str(&format!("{b:02x}"));
    }
    s
}

/// 只读投影 F6 场景图描述（全 `&World`；校验绑定与 AssetRef 一致性；不含写盘）。
pub fn project_scene_graph(
    world: &World,
    store: &AssetStore,
) -> Result<SceneGraphDescription, VlimoError> {
    let sv = world.schema_version.value();
    check_schema_version(sv, world.nodes.values().map(|n| n.kind))?;
    validate_bindings(world)?;

    let mut nodes: Vec<SceneNodeItem> = Vec::new();
    let mut shape2d: Vec<Shape2DItem> = Vec::new();
    let mut transform: Vec<TransformItem> = Vec::new();
    let mut material: Vec<MaterialItem> = Vec::new();
    let mut uv: Vec<UVItem> = Vec::new();
    let mut mesh_refs: Vec<MeshRefItem> = Vec::new();
    let mut derived_meshes: Vec<DerivedMeshItem> = Vec::new();

    for (id, node) in &world.nodes {
        if !node.kind.is_f6() {
            continue;
        }
        let nid = id.as_str().to_string();
        let params: BTreeMap<String, i64> = node
            .params
            .iter()
            .map(|(k, v)| (k.as_str().to_string(), v.value()))
            .collect();
        nodes.push(SceneNodeItem {
            node_id: nid.clone(),
            kind: node.kind.code_name(),
            params,
        });
        if nodes.len() > MAX_SCENE_GRAPH_NODES {
            return Err(VlimoError::BudgetExceeded);
        }
        match node.kind {
            NodeType::Shape2D => {
                let data = match get_param(&node.params, "kind")? {
                    0 => Shape2DData::Rect {
                        h: get_param(&node.params, "h")?,
                        w: get_param(&node.params, "w")?,
                        x: get_param(&node.params, "x")?,
                        y: get_param(&node.params, "y")?,
                    },
                    1 => Shape2DData::Circle {
                        cx: get_param(&node.params, "cx")?,
                        cy: get_param(&node.params, "cy")?,
                        r: get_param(&node.params, "r")?,
                    },
                    2 => {
                        let n = get_param(&node.params, "n")?;
                        let mut points = Vec::with_capacity(n as usize);
                        for i in 0..n as usize {
                            points.push([
                                get_param(&node.params, &format!("p{i:04}x"))?,
                                get_param(&node.params, &format!("p{i:04}y"))?,
                            ]);
                        }
                        Shape2DData::Polyline { n, points }
                    }
                    3 => Shape2DData::Line {
                        x0: get_param(&node.params, "x0")?,
                        x1: get_param(&node.params, "x1")?,
                        y0: get_param(&node.params, "y0")?,
                        y1: get_param(&node.params, "y1")?,
                    },
                    _ => return Err(VlimoError::ParamType),
                };
                let kind = data.kind_name();
                shape2d.push(Shape2DItem { node_id: nid, kind, data });
            }
            NodeType::Transform => {
                let bind = match node.inputs.get(&CanonStr::new("input")) {
                    Some(lid) => {
                        let edge = world.edges.get(lid).ok_or(VlimoError::NodeNotFound)?;
                        edge.from_node.as_str().to_string()
                    }
                    None => String::new(),
                };
                transform.push(TransformItem {
                    node_id: nid,
                    bind,
                    tx: get_param(&node.params, "tx")?,
                    ty: get_param(&node.params, "ty")?,
                    tz: get_param(&node.params, "tz")?,
                    rx: get_param(&node.params, "rx")?,
                    ry: get_param(&node.params, "ry")?,
                    rz: get_param(&node.params, "rz")?,
                    sx: get_param(&node.params, "sx")?,
                    sy: get_param(&node.params, "sy")?,
                    sz: get_param(&node.params, "sz")?,
                });
            }
            NodeType::Material => {
                let tex = get_param(&node.params, "tex")?;
                let (tex_len, tex_sha256) = if tex == 0 {
                    (0, String::new())
                } else {
                    let h = [
                        get_param(&node.params, "h0")?,
                        get_param(&node.params, "h1")?,
                        get_param(&node.params, "h2")?,
                        get_param(&node.params, "h3")?,
                    ];
                    let len = get_param(&node.params, "len")?;
                    let kind = get_param(&node.params, "kind")?;
                    let sha = validate_asset_ref(store, &h, len, kind)?;
                    (len, hash_hex(&sha))
                };
                material.push(MaterialItem {
                    node_id: nid,
                    r: get_param(&node.params, "r")?,
                    g: get_param(&node.params, "g")?,
                    b: get_param(&node.params, "b")?,
                    a: get_param(&node.params, "a")?,
                    metallic: get_param(&node.params, "metallic")?,
                    roughness: get_param(&node.params, "roughness")?,
                    tex,
                    tex_len,
                    tex_sha256,
                });
            }
            NodeType::UV => {
                uv.push(UVItem {
                    node_id: nid,
                    us: get_param(&node.params, "us")?,
                    ut: get_param(&node.params, "ut")?,
                    ou: get_param(&node.params, "ou")?,
                    ot: get_param(&node.params, "ot")?,
                });
            }
            NodeType::Mesh => {
                let src = get_param(&node.params, "src")?;
                let (kind, sha256, byte_len, av, sx, sy, sz) = if src == 0 {
                    let h = [
                        get_param(&node.params, "h0")?,
                        get_param(&node.params, "h1")?,
                        get_param(&node.params, "h2")?,
                        get_param(&node.params, "h3")?,
                    ];
                    let len = get_param(&node.params, "len")?;
                    let k = get_param(&node.params, "kind")?;
                    let sha = validate_asset_ref(store, &h, len, k)?;
                    let kind_name = match k {
                        0 => "gltf",
                        1 => "obj",
                        _ => return Err(VlimoError::ParamType),
                    };
                    (kind_name, hash_hex(&sha), len, 1, 0, 0, 0)
                } else {
                    ("box", String::new(), 0, 0,
                        get_param(&node.params, "sx")?,
                        get_param(&node.params, "sy")?,
                        get_param(&node.params, "sz")?)
                };
                mesh_refs.push(MeshRefItem {
                    node_id: nid.clone(),
                    src,
                    kind,
                    sha256,
                    byte_len,
                    av,
                    sx,
                    sy,
                    sz,
                });
                derived_meshes.push(derive_mesh_node(nid, id, &node.params)?);
            }
            NodeType::Extrude => {
                let depth = get_param(&node.params, "depth")?;
                let bevel = get_param(&node.params, "bevel")?;
                let lid = node
                    .inputs
                    .get(&CanonStr::new("contour"))
                    .ok_or(VlimoError::ParamType)?;
                let edge = world.edges.get(lid).ok_or(VlimoError::NodeNotFound)?;
                let contour_node = world.nodes.get(&edge.from_node).ok_or(VlimoError::NodeNotFound)?;
                if contour_node.kind != NodeType::Shape2D {
                    return Err(VlimoError::ParamType);
                }
                let contour_data = parse_shape2d(&contour_node.params)?;
                derived_meshes.push(derive_extrude(nid, depth, bevel, &contour_data)?);
            }
            _ => unreachable!("仅 F6 描述符节点进入本分支"),
        }
    }

    // Box 节点派生（Box 不是 F6 描述符节点，但 scene mesh / describe 需包含 Box→Mesh）
    for (id, node) in &world.nodes {
        if node.kind == NodeType::Box {
            derived_meshes.push(derive_mesh_node(id.as_str().to_string(), id, &node.params)?);
        }
    }
    derived_meshes.sort_by(|a, b| {
        a.node_id
            .cmp(&b.node_id)
            .then_with(|| a.derive_tag.cmp(&b.derive_tag))
    });
    if derived_meshes.len() > MAX_DERIVED_MESHES {
        return Err(VlimoError::BudgetExceeded);
    }

    let source_hash = world.hash().to_hex();
    let mut sg = SceneGraphDescription {
        format_version: FORMAT_VERSION,
        scene_graph_schema_version: SCENE_GRAPH_SCHEMA_VERSION,
        world_schema_version: sv,
        source_hash,
        scene_graph_hash: String::new(),
        units: Units::default(),
        nodes,
        shape2d,
        transform,
        material,
        uv,
        mesh_refs,
        derived_meshes,
        render_hints: Some(RenderHints::default()),
    };
    let pre = SceneGraphPreimage::from_description(&sg);
    sg.scene_graph_hash = scene_graph_hash(&pre)?;
    Ok(sg)
}

fn parse_shape2d(params: &BTreeMap<CanonStr, vibeloom_world::LeI64>) -> Result<Shape2DData, VlimoError> {
    match get_param(params, "kind")? {
        0 => Ok(Shape2DData::Rect {
            h: get_param(params, "h")?,
            w: get_param(params, "w")?,
            x: get_param(params, "x")?,
            y: get_param(params, "y")?,
        }),
        1 => Ok(Shape2DData::Circle {
            cx: get_param(params, "cx")?,
            cy: get_param(params, "cy")?,
            r: get_param(params, "r")?,
        }),
        2 => {
            let n = get_param(params, "n")?;
            let mut points = Vec::with_capacity(n as usize);
            for i in 0..n as usize {
                points.push([
                    get_param(params, &format!("p{i:04}x"))?,
                    get_param(params, &format!("p{i:04}y"))?,
                ]);
            }
            Ok(Shape2DData::Polyline { n, points })
        }
        3 => Ok(Shape2DData::Line {
            x0: get_param(params, "x0")?,
            x1: get_param(params, "x1")?,
            y0: get_param(params, "y0")?,
            y1: get_param(params, "y1")?,
        }),
        _ => Err(VlimoError::ParamType),
    }
}

/// 只读导出场景图描述 canonical JSON 文本（末尾恰一个 LF；> 8 MiB → BUDGET_EXCEEDED；不写盘）。
pub fn scene_graph_json(world: &World, store: &AssetStore) -> Result<String, VlimoError> {
    let sg = project_scene_graph(world, store)?;
    let text = canonical_json_line(&sg)?;
    if text.len() > MAX_SCENE_GRAPH_JSON_BYTES {
        return Err(VlimoError::BudgetExceeded);
    }
    Ok(text)
}

/// 只读导出节点网格描述符（None → 全部；Some(id) → 仅该项，5 键摘要）。
pub fn scene_meshes(
    world: &World,
    store: &AssetStore,
    node: Option<&NodeId>,
) -> Result<SceneMeshReport, VlimoError> {
    let sg = project_scene_graph(world, store)?;
    if let Some(id) = node {
        let n = world.nodes.get(id).ok_or(VlimoError::NodeNotFound)?;
        if !matches!(n.kind, NodeType::Box | NodeType::Mesh | NodeType::Extrude) {
            return Err(VlimoError::ParamType);
        }
    }
    let meshes: Vec<MeshItem> = sg
        .derived_meshes
        .iter()
        .filter(|dm| match node {
            Some(id) => dm.node_id == id.as_str(),
            None => true,
        })
        .map(|dm| MeshItem {
            node_id: dm.node_id.clone(),
            source_kind: dm.source_kind,
            vertex_count: dm.vertex_count,
            face_count: dm.face_count,
            derived_hash: dm.derived_hash.clone(),
        })
        .collect();
    Ok(SceneMeshReport {
        mesh_count: meshes.len(),
        meshes,
        source_hash: sg.source_hash.clone(),
        scene_graph_hash: sg.scene_graph_hash.clone(),
    })
}
