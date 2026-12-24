//! ★唯一允许 `f64` 的文件★：定点 → 浮点换算（docs/82 §7.6，仅渲染层调用）。
//! 绝不被 `hash.rs` / `canonical.rs` / `derive.rs` / `scene_graph.rs` 引用；不进任何哈希或持久化路径。
//! 冻结比例：`mm/1000=m`、`millidegree/1000=°`、`milli-scale/1000=1.0`、`rgba/255`、`pbr/1000`。

pub fn mm_to_m(mm: i64) -> f64 {
    (mm as f64) / 1000.0
}

pub fn millidegree_to_degree(md: i64) -> f64 {
    (md as f64) / 1000.0
}

pub fn milli_scale_to_scale(ms: i64) -> f64 {
    (ms as f64) / 1000.0
}

/// 返回 `(平移 m, 旋转 °, 缩放无量纲)`；欧拉角序仅渲染层解释 `R=Rz·Ry·Rx`、`T·R·S`。
pub fn trs_to_f64(
    tx: i64,
    ty: i64,
    tz: i64,
    rx: i64,
    ry: i64,
    rz: i64,
    sx: i64,
    sy: i64,
    sz: i64,
) -> ([f64; 3], [f64; 3], [f64; 3]) {
    (
        [mm_to_m(tx), mm_to_m(ty), mm_to_m(tz)],
        [millidegree_to_degree(rx), millidegree_to_degree(ry), millidegree_to_degree(rz)],
        [milli_scale_to_scale(sx), milli_scale_to_scale(sy), milli_scale_to_scale(sz)],
    )
}

pub fn uv_to_f64(us: i64, ut: i64, ou: i64, ot: i64) -> ([f64; 2], [f64; 2]) {
    (
        [milli_scale_to_scale(us), milli_scale_to_scale(ut)],
        [milli_scale_to_scale(ou), milli_scale_to_scale(ot)],
    )
}

pub fn rgba_to_f64(r: i64, g: i64, b: i64, a: i64) -> [f64; 4] {
    [(r as f64) / 255.0, (g as f64) / 255.0, (b as f64) / 255.0, (a as f64) / 255.0]
}

pub fn pbr_to_f64(metallic: i64, roughness: i64) -> (f64, f64) {
    ((metallic as f64) / 1000.0, (roughness as f64) / 1000.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn frozen_ratios() {
        assert_eq!(mm_to_m(1000), 1.0);
        assert_eq!(millidegree_to_degree(90_000), 90.0);
        assert_eq!(milli_scale_to_scale(1000), 1.0);
        assert_eq!(rgba_to_f64(255, 0, 128, 255), [1.0, 0.0, 128.0 / 255.0, 1.0]);
        assert_eq!(pbr_to_f64(500, 750), (0.5, 0.75));
        assert_eq!(uv_to_f64(2000, 2000, 0, 0), ([2.0, 2.0], [0.0, 0.0]));
    }
}
