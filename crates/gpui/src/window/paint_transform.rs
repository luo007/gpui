use super::*;
use crate::{InvalidPaintTransform, PaintTransform};

impl Window {
    /// 应用不改变布局、焦点和命中区域的绘制变换。
    ///
    /// 同一元素须在prepaint及paint中使用相同参数：prepaint只为缓存记录上下文，
    /// paint才改变原语与裁剪。非法组合在调用回调前拒绝；展开时恢复原上下文。
    pub fn with_paint_transform<R>(
        &mut self,
        local: PaintTransform,
        f: impl FnOnce(&mut Self) -> R,
    ) -> Result<R, InvalidPaintTransform> {
        self.invalidator.debug_assert_paint_or_prepaint();
        if local == PaintTransform::default() {
            return Ok(f(self));
        }
        let previous = self.paint_transform;
        let cumulative = previous.compose(local)?;
        let dpi = self.scale_factor();
        let device = local.scaled(dpi);
        let cumulative_device = cumulative.scaled(dpi);
        let viewport = cumulative_device.bounds(Bounds {
            origin: point(ScaledPixels(0.), ScaledPixels(0.)),
            size: self.viewport_size().scale(dpi),
        });
        if !dpi.is_finite()
            || dpi <= 0.
            || !device.is_finite()
            || !cumulative_device.is_finite()
            || ![
                viewport.origin.x.0,
                viewport.origin.y.0,
                viewport.size.width.0,
                viewport.size.height.0,
            ]
            .iter()
            .all(|v| v.is_finite())
        {
            return Err(InvalidPaintTransform);
        }
        let clip = local.inverse_bounds(self.content_mask().bounds);
        if ![
            clip.origin.x.0,
            clip.origin.y.0,
            clip.size.width.0,
            clip.size.height.0,
        ]
        .iter()
        .all(|v| v.is_finite())
        {
            return Err(InvalidPaintTransform);
        }
        let painting = self.invalidator.inner.borrow().draw_phase == DrawPhase::Paint;
        let opacity = self.element_opacity;
        let clip_depth = self.content_mask_stack.len();
        self.paint_transform = cumulative;
        // 预绘制缓存键和实际绘制都读取这一透明度。
        self.element_opacity = opacity * local.opacity();
        if painting {
            // 外部裁剪留在屏幕空间；内部裁剪继续在原布局空间相交，再统一变换。
            self.content_mask_stack.push(ContentMask { bounds: clip });
            self.next_frame.scene.push_paint_transform(device);
        }
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(self)));
        if painting {
            self.next_frame.scene.pop_paint_transform();
            self.content_mask_stack.truncate(clip_depth);
        }
        self.element_opacity = opacity;
        self.paint_transform = previous;
        match result {
            Ok(value) => Ok(value),
            Err(panic) => std::panic::resume_unwind(panic),
        }
    }
    pub(crate) fn paint_transform(&self) -> PaintTransform {
        self.paint_transform
    }
}
