//! RENDER 模式 trait 预留（本轮不实现渲染/帧求值，docs/15 §5）。
use vibeloom_world::{VlimoError, World};

pub trait RenderFrame {
    /// 帧求值纯函数：渲染器只读观察者，不得修改 World 或读取壁钟。
    fn render_frame(&self, world: &World) -> Result<Vec<u8>, VlimoError>;
}
