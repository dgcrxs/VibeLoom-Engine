//! 轴对齐包围盒（AABB）与全部整数谓词（docs/40 §2.3, docs/42 §3.2）。
//!
//! 坐标一律 **i128**（由 i64 参数加宽构造），故谓词本身没有失败分支（不会溢出/回绕）。
//! 口径一次性写死：
//! | 判据 | 定义 |
//! |---|---|
//! | 内部相交（穿透） | 三轴均 `max(min_a,min_b) < min(max_a,max_b)`（**开区间**，面贴合不算） |
//! | footprint 相交 | 仅 x、y 两轴满足同式 |
//! | 点落区 | 左闭右开：`min <= p < max`（三轴） |
//! | 上台阶 | `z < top <= z + step_max`（闭右端） |

/// 三轴 AABB：`min[axis] = 下界`，`max[axis] = 上界`（x=0,y=1,z=2）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Aabb {
    pub min: [i128; 3],
    pub max: [i128; 3],
}

impl Aabb {
    pub const fn new(min: [i128; 3], max: [i128; 3]) -> Self {
        Self { min, max }
    }

    /// `Box`：占据 `[x, x+sx] × [y, y+sy] × [z, z+sz]`；`top = z + sz`。
    pub const fn from_box(x: i128, y: i128, z: i128, sx: i128, sy: i128, sz: i128) -> Self {
        Self {
            min: [x, y, z],
            max: [x + sx, y + sy, z + sz],
        }
    }

    /// `Goal`：与 Box 同形的 AABB（点落区语义由 `contains_point_lc` 提供：左闭右开）。
    pub const fn from_goal(x: i128, y: i128, z: i128, sx: i128, sy: i128, sz: i128) -> Self {
        Self::from_box(x, y, z, sx, sy, sz)
    }

    /// `Actor`：竖立圆柱的 AABB 包络 `[x-r, x+r] × [y-r, y+r] × [z, z+h]`；位置=底面中心。
    pub const fn from_actor(radius: i128, height: i128, x: i128, y: i128, z: i128) -> Self {
        Self {
            min: [x - radius, y - radius, z],
            max: [x + radius, y + radius, z + height],
        }
    }

    /// 顶面高度（z 上界）。
    pub const fn top(&self) -> i128 {
        self.max[2]
    }

    /// 底面高度（z 下界）。
    pub const fn bottom(&self) -> i128 {
        self.min[2]
    }

    /// 内部相交（**开区间**）：三轴均 `max(min) < min(max)`；面贴合（相等）不算穿透。
    pub fn overlaps_open(&self, other: &Self) -> bool {
        (0..3).all(|a| {
            let lo = if self.min[a] > other.min[a] { self.min[a] } else { other.min[a] };
            let hi = if self.max[a] < other.max[a] { self.max[a] } else { other.max[a] };
            lo < hi
        })
    }

    /// footprint 相交：仅 x、y 两轴开区间相交（支撑/踩踏/上台阶判定用）。
    pub fn footprint_overlaps(&self, other: &Self) -> bool {
        (0..2).all(|a| {
            let lo = if self.min[a] > other.min[a] { self.min[a] } else { other.min[a] };
            let hi = if self.max[a] < other.max[a] { self.max[a] } else { other.max[a] };
            lo < hi
        })
    }

    /// 点落区（左闭右开）：三轴均 `min <= p < max`。
    pub fn contains_point_lc(&self, px: i128, py: i128, pz: i128) -> bool {
        px >= self.min[0]
            && px < self.max[0]
            && py >= self.min[1]
            && py < self.max[1]
            && pz >= self.min[2]
            && pz < self.max[2]
    }

    /// 二维点落区（左闭右开，仅 x、y）：用于 `goal_grounded` 的中心落点判定。
    pub fn contains_xy_lc(&self, px: i128, py: i128) -> bool {
        px >= self.min[0] && px < self.max[0] && py >= self.min[1] && py < self.max[1]
    }

    /// 中心 x（i128 整数下取整：`min + (max-min)/2`，等价 `x + (sx>>1)`，sx>0）。
    pub fn center_x(&self) -> i128 {
        self.min[0] + (self.max[0] - self.min[0]) / 2
    }

    /// 中心 y（口径同 center_x）。
    pub fn center_y(&self) -> i128 {
        self.min[1] + (self.max[1] - self.min[1]) / 2
    }

    /// 点严格落在**开区间**内部：三轴均 `min < p < max`（面/棱/角贴合不算内部）。
    /// P3 新增（docs/51 §四 SQ-05 / docs/53 §九，纯追加谓词；既有谓词零改动）。
    pub fn contains_point_open(&self, px: i128, py: i128, pz: i128) -> bool {
        self.min[0] < px
            && px < self.max[0]
            && self.min[1] < py
            && py < self.max[1]
            && self.min[2] < pz
            && pz < self.max[2]
    }

    /// 三轴中心 `[x + (sx>>1), y + (sy>>1), z + (sz>>1)]`（`>>1` 向下取整，i128 计算）。
    /// P3 新增（Box 代表点，docs/51 §2.4 / docs/53 §九）；等价 `min + ((max-min) >> 1)`。
    pub fn center_i128(&self) -> [i128; 3] {
        [
            self.min[0] + ((self.max[0] - self.min[0]) >> 1),
            self.min[1] + ((self.max[1] - self.min[1]) >> 1),
            self.min[2] + ((self.max[2] - self.min[2]) >> 1),
        ]
    }
}

/// 上台阶带（**闭右端**）：`z < top && top - z <= step_max`。
/// `top - z == step_max` 可上；`== step_max + 1` 不可上；`top == z` 不算台阶。
pub fn step_up_allowed(z: i128, top: i128, step_max: i128) -> bool {
    top > z && (top - z) <= step_max
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_interval_touch_is_not_penetration() {
        // Actor 底面贴 Box 顶面：z == top → 不算穿透
        let b = Aabb::from_box(0, 0, 0, 1000, 1000, 200);
        let a = Aabb::from_actor(200, 800, 500, 500, 200);
        assert!(!a.overlaps_open(&b), "面贴合不算穿透");
        // z = top - 1 → 内部分相交 → 穿透
        let a2 = Aabb::from_actor(200, 800, 500, 500, 199);
        assert!(a2.overlaps_open(&b));
        // x 面贴合：x - r == box.x + sx → footprint 不相交
        let a3 = Aabb::from_actor(200, 800, 1200, 500, 400);
        assert!(!a3.footprint_overlaps(&b), "x 面贴合不算 footprint 相交");
        assert!(!a3.overlaps_open(&b));
    }

    #[test]
    fn point_region_is_left_closed_right_open() {
        let g = Aabb::from_goal(1200, 300, 400, 600, 400, 100);
        assert!(g.contains_point_lc(1200, 300, 400), "左闭：边界点算在内");
        assert!(g.contains_point_lc(1799, 699, 499), "右开：max-1 仍在内");
        assert!(!g.contains_point_lc(1800, 500, 400), "右开：x == max 不在内");
        assert!(!g.contains_point_lc(1500, 700, 400), "y == max 不在内");
        assert!(!g.contains_point_lc(1500, 500, 500), "z == max 不在内");
        assert!(!g.contains_point_lc(1199, 500, 400), "x < min 不在内");
    }

    #[test]
    fn step_up_band_is_closed_on_right() {
        assert!(step_up_allowed(200, 500, 300), "top - z == step_max 可上");
        assert!(!step_up_allowed(200, 501, 300), "top - z == step_max + 1 不可上");
        assert!(!step_up_allowed(200, 200, 300), "top == z 不算台阶");
        assert!(!step_up_allowed(200, 199, 300));
        assert!(!step_up_allowed(200, 300, 0), "step_max == 0 永不上台阶");
    }

    #[test]
    fn center_uses_floor_half_in_i128() {
        let g = Aabb::from_goal(1200, 300, 400, 601, 401, 100);
        assert_eq!(g.center_x(), 1200 + 300);
        assert_eq!(g.center_y(), 300 + 200);
        // i128 计算：i64::MAX 级坐标不得溢出
        let big = Aabb::from_goal(i64::MAX as i128, i64::MAX as i128, 0, 10, 10, 1);
        assert_eq!(big.center_x(), i64::MAX as i128 + 5);
    }

    #[test]
    fn actor_envelope_matches_spec() {
        let a = Aabb::from_actor(200, 800, 500, 500, 200);
        assert_eq!(a.min, [300, 300, 200]);
        assert_eq!(a.max, [700, 700, 1000]);
        assert_eq!(a.top(), 1000);
        assert_eq!(a.bottom(), 200);
    }

    /// P3 追加谓词：开区间点判定（面/棱/角贴合不算内部）与三轴中心 `x+(sx>>1)`。
    #[test]
    fn p3_open_point_and_center_i128() {
        let b = Aabb::from_box(0, 0, 0, 1000, 1000, 200);
        assert!(b.contains_point_open(500, 500, 100));
        assert!(!b.contains_point_open(0, 500, 100), "x == min 贴合不算内部");
        assert!(!b.contains_point_open(1000, 500, 100), "x == max 贴合不算内部");
        assert!(!b.contains_point_open(500, 500, 200), "z == max 面贴合不算内部");
        assert!(!b.contains_point_open(500, 500, 0));
        // 中心：x + (sx>>1)
        assert_eq!(b.center_i128(), [500, 500, 100]);
        let odd = Aabb::from_box(0, 0, 0, 601, 401, 101);
        assert_eq!(odd.center_i128(), [300, 200, 50], "sx>>1 向下取整");
        let big = Aabb::from_box(i64::MAX as i128, 0, 0, 10, 10, 10);
        assert_eq!(big.center_i128()[0], i64::MAX as i128 + 5);
    }
}
