//! 三类 P3 节点的输出值（供 `vibeloom-eval::compute_node` 调用；只读 params，无跨节点依赖）。
//! `Camera → axis`（退化 → `EVAL_ERROR`）；`Keyframe → t`；`Compositor → frames`。
use crate::frustum::axis_of;
use crate::time::param_i64;
use std::collections::BTreeMap;
use vibeloom_world::{LeI64, ParamName, VlimoError};

/// `Camera → axis`（`0=x / 1=y / 2=z`）；姿态退化 → `EVAL_ERROR`。
pub fn camera_output(params: &BTreeMap<ParamName, LeI64>) -> Result<i64, VlimoError> {
    let eye = [
        param_i64(params, "x")?,
        param_i64(params, "y")?,
        param_i64(params, "z")?,
    ];
    let target = [
        param_i64(params, "tx")?,
        param_i64(params, "ty")?,
        param_i64(params, "tz")?,
    ];
    Ok(axis_of(eye, target)? as i64)
}

/// `Keyframe → t`（本关键帧时刻，ms）。
pub fn keyframe_output(params: &BTreeMap<ParamName, LeI64>) -> Result<i64, VlimoError> {
    param_i64(params, "t")
}

/// `Compositor → frames`（帧数）。
pub fn compositor_output(params: &BTreeMap<ParamName, LeI64>) -> Result<i64, VlimoError> {
    param_i64(params, "frames")
}
