//! 视野锥判定（唯一判定源，整数乘性判据，无除法、无浮点、无三角函数；docs/51 §2.4 / docs/52 §6.3）。
use vibeloom_geom::Aabb;
use vibeloom_world::VlimoError;

/// 三轴 i64 → i128 加宽。
#[inline]
fn wide(p: [i64; 3]) -> [i128; 3] {
    [p[0] as i128, p[1] as i128, p[2] as i128]
}

/// 主轴与符号：`Δ = T − P`，`a = argmax|Δ|`（平局按 `x→y→z`），返回 `(a, sign(Δ_a))`；
/// `Δ = 0` → `None`（退化姿态）。
pub fn axis_and_sign(eye: [i64; 3], target: [i64; 3]) -> Option<(usize, i128)> {
    let p = wide(eye);
    let t = wide(target);
    let delta = [t[0] - p[0], t[1] - p[1], t[2] - p[2]];
    let abs = [delta[0].abs(), delta[1].abs(), delta[2].abs()];
    let mut best = 0usize;
    let mut best_v = abs[0];
    for a in 1..3 {
        // 严格大于：平局保留更早的轴 → `x → y → z`
        if abs[a] > best_v {
            best_v = abs[a];
            best = a;
        }
    }
    if best_v == 0 {
        return None;
    }
    let s = if delta[best] > 0 { 1 } else { -1 };
    Some((best, s))
}

/// 主轴码（`0=x` / `1=y` / `2=z`）；退化（`Δ = 0`）→ `EVAL_ERROR`。
pub fn axis_of(eye: [i64; 3], target: [i64; 3]) -> Result<u32, VlimoError> {
    match axis_and_sign(eye, target) {
        Some((a, _)) => Ok(a as u32),
        None => Err(VlimoError::EvalError),
    }
}

/// Box 代表点：`center = (x + (sx>>1), y + (sy>>1), z + (sz>>1))`（`i128` 计算，防 `i64` 溢出）。
pub fn box_center(x: i64, y: i64, z: i64, sx: i64, sy: i64, sz: i64) -> [i128; 3] {
    Aabb::from_box(x as i128, y as i128, z as i128, sx as i128, sy as i128, sz as i128).center_i128()
}

/// 视野锥判定（`q` 以 `i128` 传入，供 Box 中心等加宽点使用）：
/// 1. `Δ = T − P`；退化 → `EVAL_ERROR`；
/// 2. `s = sign(Δ_a)`；`d = (Q_a − P_a) · s`；
/// 3. 可见 ⇔ `0 ≤ d ≤ far` ∧ 对另外两轴 `b,c`：`|Q_b − P_b| · far ≤ half_span · d`。
pub fn in_view_point(
    eye: [i64; 3],
    target: [i64; 3],
    far: i64,
    half_span: i64,
    q: [i128; 3],
) -> Result<bool, VlimoError> {
    let Some((a, s)) = axis_and_sign(eye, target) else {
        return Err(VlimoError::EvalError);
    };
    let p = wide(eye);
    let far_w = far as i128;
    let hs_w = half_span as i128;
    let d = (q[a] - p[a]).checked_mul(s).ok_or(VlimoError::EvalError)?;
    if d < 0 || d > far_w {
        return Ok(false);
    }
    let rhs = hs_w.checked_mul(d).ok_or(VlimoError::EvalError)?;
    for b in 0..3 {
        if b == a {
            continue;
        }
        let off = (q[b] - p[b]).abs();
        let lhs = off.checked_mul(far_w).ok_or(VlimoError::EvalError)?;
        if lhs > rhs {
            return Ok(false);
        }
    }
    Ok(true)
}

/// 视野锥判定（`q: [i64; 3]` 公开签名，docs/53 §4.4）；内部委托 `in_view_point`。
pub fn in_view(
    eye: [i64; 3],
    target: [i64; 3],
    far: i64,
    half_span: i64,
    q: [i64; 3],
) -> Result<bool, VlimoError> {
    in_view_point(eye, target, far, half_span, wide(q))
}
