//! F6 规模护栏与冻结常量（唯一源 docs/82 §9.1 / docs/83 §8.1）。
//! 全局坐标/角度/比例/点数阈值转出 `vibeloom_world::types`，场景图侧阈值在本文件定义。
pub use vibeloom_world::types::{
    ASSET_MAX_BYTES, MAX_POLYLINE_POINTS, SCENE_COORD_LIMIT, SCENE_MAX_MILLI_DEGREE,
    SCENE_MAX_MILLI_SCALE,
};

pub const MAX_SCENE_GRAPH_NODES: usize = 4096;
pub const MAX_DERIVED_MESHES: usize = 4096;
pub const MAX_DERIVED_VERTICES_PER_MESH: usize = 8192;
pub const MAX_DERIVED_FACES_PER_MESH: usize = 16384;
pub const MAX_EXTRUDE_DEPTH: i64 = SCENE_COORD_LIMIT;
pub const MAX_SCENE_GRAPH_JSON_BYTES: usize = 8_388_608;

pub const FORMAT_VERSION: u32 = 1;
pub const SCENE_GRAPH_SCHEMA_VERSION: u32 = 1;

pub const UNITS_LENGTH: &str = "mm";
pub const UNITS_TIME: &str = "ms";
pub const UNITS_FIXED_SCALE: u64 = 1000;

pub const RENDER_HINTS_BACKEND: &str = "svg-dom-fallback";
pub const RENDER_HINTS_LINE_WIDTH: i64 = 1;
