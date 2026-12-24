//! 纯函数整数派生：`Box→Mesh` 与 `Extrude`（docs/82 §6 / docs/83 §5）。
//! 全只读、中间 `i128` + `checked_*`、确定性固定顶点/面表、零浮点、零状态写入。
use crate::descriptor::MeshRefDesc;
use crate::hash::{
    DERIVE_TAG_BOX_MESH, DERIVE_TAG_EXTRUDE_POLYLINE, DERIVE_TAG_EXTRUDE_RECT,
    DERIVE_TAG_MESH_ASSET_REF,
};
use crate::limits::{
    MAX_DERIVED_FACES_PER_MESH, MAX_DERIVED_VERTICES_PER_MESH, SCENE_COORD_LIMIT,
};
use crate::scene_graph::{DerivedMeshItem, Shape2DData};
use std::collections::BTreeMap;
use vibeloom_world::{CanonStr, LeI64, NodeId, NodeType, VlimoError};

/// Box 固定 12 个三角形面三元组（顶点索引，确定性升序；沿用 F4 `observe::svg` 顶点序）。
pub fn box_mesh_faces() -> Vec<[i64; 3]> {
    vec![
        [0, 2, 1], [0, 3, 2], // 底面 z
        [4, 5, 7], [4, 7, 6], // 顶面 z+sz
        [0, 1, 5], [0, 5, 4], // 前面 y
        [2, 6, 7], [2, 7, 3], // 后面 y+sy
        [0, 4, 6], [0, 6, 2], // 左面 x
        [1, 3, 7], [1, 7, 5], // 右面 x+sx
    ]
}

fn checked_coord(v: i128) -> Result<i64, VlimoError> {
    if !(-(SCENE_COORD_LIMIT as i128)..=2 * (SCENE_COORD_LIMIT as i128)).contains(&v) {
        return Err(VlimoError::EvalError);
    }
    i64::try_from(v).map_err(|_| VlimoError::EvalError)
}

/// `Box` 固定 8 顶点顺序（i128 中间、checked 加法，坐标越 `[-1e9, 2e9]` → `EVAL_ERROR`）。
pub fn box_mesh_vertices(
    x: i64,
    y: i64,
    z: i64,
    sx: i64,
    sy: i64,
    sz: i64,
) -> Result<Vec<[i64; 3]>, VlimoError> {
    let (x, y, z) = (x as i128, y as i128, z as i128);
    let (x1, y1, z1) = (
        x.checked_add(sx as i128).ok_or(VlimoError::EvalError)?,
        y.checked_add(sy as i128).ok_or(VlimoError::EvalError)?,
        z.checked_add(sz as i128).ok_or(VlimoError::EvalError)?,
    );
    let raw = [
        [x, y, z], [x1, y, z], [x, y1, z], [x1, y1, z],
        [x, y, z1], [x1, y, z1], [x, y1, z1], [x1, y1, z1],
    ];
    let mut out = Vec::with_capacity(8);
    for p in raw {
        out.push([checked_coord(p[0])?, checked_coord(p[1])?, checked_coord(p[2])?]);
    }
    Ok(out)
}

fn guard_size(vertices: usize, faces: usize) -> Result<(), VlimoError> {
    if vertices > MAX_DERIVED_VERTICES_PER_MESH || faces > MAX_DERIVED_FACES_PER_MESH {
        return Err(VlimoError::BudgetExceeded);
    }
    Ok(())
}

fn box_derived(
    node_id: String,
    x: i64,
    y: i64,
    z: i64,
    sx: i64,
    sy: i64,
    sz: i64,
) -> Result<DerivedMeshItem, VlimoError> {
    let vertices = box_mesh_vertices(x, y, z, sx, sy, sz)?;
    let faces = box_mesh_faces();
    guard_size(vertices.len(), faces.len())?;
    let mut params = BTreeMap::new();
    params.insert("sx".to_string(), sx);
    params.insert("sy".to_string(), sy);
    params.insert("sz".to_string(), sz);
    DerivedMeshItem {
        node_id,
        source_kind: "box_mesh",
        derive_tag: DERIVE_TAG_BOX_MESH,
        vertex_count: vertices.len() as i64,
        face_count: faces.len() as i64,
        vertices,
        faces,
        params,
        derived_hash: String::new(),
    }
    .with_hash()
}

/// `Box` 或 `Mesh` 节点 → `DerivedMeshItem`（由参数键集合区分；`Mesh(src=0)` 仅产描述符项）。
pub fn derive_mesh_node(
    node_id: String,
    _id: &NodeId,
    params: &BTreeMap<CanonStr, LeI64>,
) -> Result<DerivedMeshItem, VlimoError> {
    let get = |k: &str| -> Result<i64, VlimoError> {
        params
            .get(&CanonStr::new(k))
            .map(|v| v.value())
            .ok_or(VlimoError::ParamType)
    };
    if params.contains_key(&CanonStr::new("src")) {
        match MeshRefDesc::from_params(params)? {
            MeshRefDesc::Box { sx, sy, sz } => box_derived(node_id, 0, 0, 0, sx, sy, sz),
            MeshRefDesc::AssetRef { av, h, kind, len } => {
                let mut p = BTreeMap::new();
                p.insert("av".to_string(), av);
                p.insert("h0".to_string(), h[0]);
                p.insert("h1".to_string(), h[1]);
                p.insert("h2".to_string(), h[2]);
                p.insert("h3".to_string(), h[3]);
                p.insert("kind".to_string(), kind);
                p.insert("len".to_string(), len);
                DerivedMeshItem {
                    node_id,
                    source_kind: "asset_ref",
                    derive_tag: DERIVE_TAG_MESH_ASSET_REF,
                    vertex_count: 0,
                    face_count: 0,
                    vertices: Vec::new(),
                    faces: Vec::new(),
                    params: p,
                    derived_hash: String::new(),
                }
                .with_hash()
            }
        }
    } else {
        NodeType::validate_params(NodeType::Box, params)?;
        box_derived(
            node_id,
            get("x")?,
            get("y")?,
            get("z")?,
            get("sx")?,
            get("sy")?,
            get("sz")?,
        )
    }
}

/// `Extrude` 程序化派生（rect → 8/12，polyline → 侧壁带 `2n` 顶点 `2(n-1)` 面）。
pub fn derive_extrude(
    node_id: String,
    depth: i64,
    bevel: i64,
    contour: &Shape2DData,
) -> Result<DerivedMeshItem, VlimoError> {
    if bevel >= depth {
        return Err(VlimoError::EvalError);
    }
    let (derive_tag, vertices, faces) = match contour {
        Shape2DData::Rect { x, y, w, h } => {
            let v = box_mesh_vertices(*x, *y, 0, *w, *h, depth)?;
            (DERIVE_TAG_EXTRUDE_RECT, v, box_mesh_faces())
        }
        Shape2DData::Polyline { points, .. } => {
            let n = points.len();
            let mut vertices: Vec<[i64; 3]> = Vec::with_capacity(2 * n);
            for p in points {
                vertices.push([checked_coord(p[0] as i128)?, checked_coord(p[1] as i128)?, 0]);
            }
            for p in points {
                vertices.push([
                    checked_coord(p[0] as i128)?,
                    checked_coord(p[1] as i128)?,
                    checked_coord(depth as i128)?,
                ]);
            }
            let mut faces: Vec<[i64; 3]> = Vec::with_capacity(2 * n.saturating_sub(1));
            for i in 0..n.saturating_sub(1) {
                let x = i as i64;
                faces.push([x, x + 1, n as i64 + 1 + x]);
                faces.push([x, n as i64 + 1 + x, n as i64 + x]);
            }
            (DERIVE_TAG_EXTRUDE_POLYLINE, vertices, faces)
        }
        Shape2DData::Circle { .. } | Shape2DData::Line { .. } => return Err(VlimoError::EvalError),
    };
    guard_size(vertices.len(), faces.len())?;
    let mut params = BTreeMap::new();
    params.insert("bevel".to_string(), bevel);
    params.insert("contour_kind".to_string(), contour.kind_code());
    params.insert("depth".to_string(), depth);
    DerivedMeshItem {
        node_id,
        source_kind: "extrude",
        derive_tag,
        vertex_count: vertices.len() as i64,
        face_count: faces.len() as i64,
        vertices,
        faces,
        params,
        derived_hash: String::new(),
    }
    .with_hash()
}
