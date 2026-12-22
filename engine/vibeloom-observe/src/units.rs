//! 单位与定点比例冻结常量（docs/64 §6.2 / docs/65 §3.2）。
//!
//! 坐标为整数毫米（1 整数 = 1 mm），`fixed_scale = 1000` 是渲染层将逻辑毫米
//! 换算为渲染世界单位（米）的除数：`x_meters = x_mm / 1000`。
//! 浮点转换只发生在观察链之外的渲染层；场景描述与 SVG 回退全程只含整数。
use serde::{Deserialize, Serialize};

/// 长度单位 `"mm"` → canonical 编码 `LeU32(0)`。
pub const UNITS_LENGTH_CODE: u32 = 0;
/// 时间单位 `"ms"` → canonical 编码 `LeU32(0)`。
pub const UNITS_TIME_CODE: u32 = 0;
/// 冻结的定点比例常量（整数 mm → 米除数），只追加、不静默改值。
pub const FIXED_SCALE: u64 = 1000;

/// `units` 对象（3 子字段，声明序 = JSON 键序 = canonical 序）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Units {
    pub length: String,
    pub time: String,
    pub fixed_scale: u64,
}

impl Default for Units {
    fn default() -> Self {
        Self {
            length: "mm".to_string(),
            time: "ms".to_string(),
            fixed_scale: FIXED_SCALE,
        }
    }
}
