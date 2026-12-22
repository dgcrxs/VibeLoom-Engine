//! 确定性 SVG 线框静态回退（与 Web 无 GPU 回退同源，docs/64 §6.4 / INV-F4-04/06）。
//!
//! === 算法口径（CLI `observe::svg` 与 Web `projection/wireframe.js` 逐元素一致）===
//! 1. 输入：与场景描述同一 `SceneDescription`（同一 source_hash / scene_hash）；全程纯整数，无浮点。
//! 2. viewBox 坐标映射公式（整数 mm；fixed_scale=1000 仅是渲染层 mm→m 的除数，
//!    SVG 全程整数 mm，不做任何除法换算/浮点）：
//!      对每个 Box `aabb=[x,y,z,sx,sy,sz]`（i128 加宽）：
//!        min_i = (x, y, z)，max_i = (x+sx, y+sy, z+sz)
//!        min = ⊓ min_i，max = ⊔ max_i，span = max − min（逐轴）
//!        pad_a = max(1, span_a / 10)（整数截断，a ∈ {x, y}）
//!        vb_x = min_x − pad_x，vb_y = min_y − pad_y
//!        vb_w = span_x + 2·pad_x，vb_h = span_y + 2·pad_y
//!      空场景（无 render_items）使用确定性默认 viewBox = "0 0 1000 1000"。
//! 3. 屏幕坐标映射（正交沿 Z 轴投影，纯整数）：
//!      screen_x(px, py, pz) = px，screen_y(px, py, pz) = py；
//!      不投影相机姿态、不做透视除法、不做缓动（X-F4-05）。
//! 4. 顶点序与 12 条棱序（固定表，CLI/JS 同表）：
//!      v0=(x,y,z),   v1=(x+sx,y,z),   v2=(x,y+sy,z),   v3=(x+sx,y+sy,z)
//!      v4=(x,y,z+sz),v5=(x+sx,y,z+sz),v6=(x,y+sy,z+sz),v7=(x+sx,y+sy,z+sz)
//!      棱：(0,1),(1,3),(3,2),(2,0), (4,5),(5,7),(7,6),(6,4), (0,4),(1,5),(2,6),(3,7)
//! 5. 可见集合：取 `frame_summary.visible`（NodeId 字节序升序）；可见项高亮描边
//!      stroke="#000000" stroke-width="2"，非可见项弱描边 stroke="#9ca3af" stroke-width="1"。
//! 6. 确定性保证：render_items 已按 NodeId UTF-8 字节序升序；整数坐标、固定顶点/棱序、
//!      无时间戳/绝对路径/主机名/随机/浮点；输出末尾恰一个 LF；线段上界 4096×12=49152。
//!      viewBox 与棱坐标计算全程 i128 + checked_*，溢出 → EVAL_ERROR（零副作用）。
use crate::guards::MAX_SVG_LINES;
use crate::scene::SceneDescription;
use std::collections::BTreeSet;
use vibeloom_world::VlimoError;

const EDGES: [(usize, usize); 12] = [
    (0, 1), (1, 3), (3, 2), (2, 0),
    (4, 5), (5, 7), (7, 6), (6, 4),
    (0, 4), (1, 5), (2, 6), (3, 7),
];
const DEFAULT_VIEWBOX: &str = "0 0 1000 1000";
const STROKE_VISIBLE: &str = "#000000";
const STROKE_DIM: &str = "#9ca3af";

fn add(a: i128, b: i128) -> Result<i128, VlimoError> {
    a.checked_add(b).ok_or(VlimoError::EvalError)
}

fn sub(a: i128, b: i128) -> Result<i128, VlimoError> {
    a.checked_sub(b).ok_or(VlimoError::EvalError)
}

fn pad_of(span: i128) -> Result<i128, VlimoError> {
    let p = span / 10;
    if p < 1 { Ok(1) } else { Ok(p) }
}

/// 由 `render_items` 的 AABB 并集计算确定性整数 viewBox `(x, y, w, h)`。
fn view_box(scene: &SceneDescription) -> Result<[i128; 4], VlimoError> {
    if scene.render_items.is_empty() {
        return Ok([0, 0, 1000, 1000]);
    }
    let mut min = [i128::MAX; 3];
    let mut max = [i128::MIN; 3];
    for item in &scene.render_items {
        let a = &item.aabb;
        let lo = [a[0] as i128, a[1] as i128, a[2] as i128];
        let hi = [
            add(lo[0], a[3] as i128)?,
            add(lo[1], a[4] as i128)?,
            add(lo[2], a[5] as i128)?,
        ];
        for k in 0..3 {
            if lo[k] < min[k] { min[k] = lo[k]; }
            if hi[k] > max[k] { max[k] = hi[k]; }
        }
    }
    let span_x = sub(max[0], min[0])?;
    let span_y = sub(max[1], min[1])?;
    let pad_x = pad_of(span_x)?;
    let pad_y = pad_of(span_y)?;
    let vx = sub(min[0], pad_x)?;
    let vy = sub(min[1], pad_y)?;
    let vw = add(add(span_x, pad_x)?, pad_x)?;
    let vh = add(add(span_y, pad_y)?, pad_y)?;
    Ok([vx, vy, vw, vh])
}

/// 8 顶点固定顺序：正交 XY 投影取 `(px, py)`（Z 仅参与 AABB 并集与棱序定义）。
fn vertices(a: &[i64; 6]) -> Result<[[i128; 2]; 8], VlimoError> {
    let x = a[0] as i128;
    let y = a[1] as i128;
    let z = a[2] as i128;
    let x1 = add(x, a[3] as i128)?;
    let y1 = add(y, a[4] as i128)?;
    let z1 = add(z, a[5] as i128)?;
    // V 轴按固定表列出（第三分量 z 仅说明棱属于哪一层）
    let _ = (z, z1);
    Ok([
        [x, y], [x1, y], [x, y1], [x1, y1],
        [x, y], [x1, y], [x, y1], [x1, y1],
    ])
}

/// 纯函数输出确定性 SVG 文本（末尾恰一个 LF；无 IO、无壁钟、无浮点）。
pub fn scene_svg(scene: &SceneDescription) -> Result<String, VlimoError> {
    let vb = view_box(scene)?;
    let vb_text = if scene.render_items.is_empty() {
        DEFAULT_VIEWBOX.to_string()
    } else {
        format!("{} {} {} {}", vb[0], vb[1], vb[2], vb[3])
    };
    let visible: BTreeSet<&str> = scene
        .frame_summary
        .as_ref()
        .map(|f| f.visible.iter().map(|s| s.as_str()).collect())
        .unwrap_or_default();
    let mut out = String::new();
    out.push_str(&format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{}\" \
         data-source-hash=\"{}\" data-scene-hash=\"{}\" \
         data-render-items=\"{}\" data-visible=\"{}\" data-fixed-scale=\"{}\">\n",
        vb_text,
        scene.source_hash,
        scene.scene_hash,
        scene.render_items.len(),
        visible.len(),
        scene.units.fixed_scale,
    ));
    let mut lines = 0usize;
    for item in &scene.render_items {
        let vs = vertices(&item.aabb)?;
        let is_visible = visible.contains(item.node_id.as_str());
        let (stroke, width) = if is_visible {
            (STROKE_VISIBLE, 2)
        } else {
            (STROKE_DIM, 1)
        };
        for (i, j) in EDGES {
            let a = vs[i];
            let b = vs[j];
            out.push_str(&format!(
                "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{}\" stroke-width=\"{}\"/>\n",
                a[0], a[1], b[0], b[1], stroke, width
            ));
            lines += 1;
            if lines > MAX_SVG_LINES {
                return Err(VlimoError::BudgetExceeded);
            }
        }
    }
    out.push_str("</svg>\n");
    Ok(out)
}
