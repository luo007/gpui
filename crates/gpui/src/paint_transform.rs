//! 不参与布局和命中的等比绘制变换。
use crate::{Bounds, Pixels, Point, ScaledPixels, point, px, size};
mod element;
pub use element::PaintTransformed;

/// 无效的绘制变换；值必须有限，比例为正，透明度位于0–1。
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("绘制变换必须为有限正比例、有限坐标和0–1透明度")]
pub struct InvalidPaintTransform;

/// 保持布局和命中矩形的绘制作用域；在prepaint与paint中成对使用。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaintTransform {
    scale: f32,
    offset: Point<Pixels>,
    opacity: f32,
}
impl Default for PaintTransform {
    fn default() -> Self {
        Self {
            scale: 1.,
            offset: point(px(0.), px(0.)),
            opacity: 1.,
        }
    }
}
impl PaintTransform {
    /// 创建围绕center缩放、随后平移的作用域；不改变系统DPI。
    pub fn new(
        center: Point<Pixels>,
        scale: f32,
        translation: Point<Pixels>,
        opacity: f32,
    ) -> Result<Self, InvalidPaintTransform> {
        if ![
            center.x.0,
            center.y.0,
            scale,
            translation.x.0,
            translation.y.0,
            opacity,
        ]
        .iter()
        .all(|v| v.is_finite())
            || scale <= 0.
            || !(0. ..=1.).contains(&opacity)
        {
            return Err(InvalidPaintTransform);
        }
        Self::from_parts(scale, translation + center * (1. - scale), opacity)
    }
    fn from_parts(
        scale: f32,
        offset: Point<Pixels>,
        opacity: f32,
    ) -> Result<Self, InvalidPaintTransform> {
        if ![scale, offset.x.0, offset.y.0, opacity]
            .iter()
            .all(|v| v.is_finite())
            || scale <= 0.
        {
            return Err(InvalidPaintTransform);
        }
        Ok(Self {
            scale,
            offset,
            opacity,
        })
    }
    pub(crate) fn compose(self, child: Self) -> Result<Self, InvalidPaintTransform> {
        Self::from_parts(
            self.scale * child.scale,
            self.offset + child.offset * self.scale,
            self.opacity * child.opacity,
        )
    }
    pub(crate) fn opacity(self) -> f32 {
        self.opacity
    }
    pub(crate) fn changes_geometry(self) -> bool {
        self.scale != 1. || self.offset != point(px(0.), px(0.))
    }
    pub(crate) fn inverse_bounds(self, b: Bounds<Pixels>) -> Bounds<Pixels> {
        Bounds {
            origin: (b.origin - self.offset) / self.scale,
            size: b.size / self.scale,
        }
    }
    pub(crate) fn scaled(self, dpi: f32) -> ScaledPaintTransform {
        ScaledPaintTransform {
            scale: self.scale,
            offset: self.offset.scale(dpi),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ScaledPaintTransform {
    pub scale: f32,
    pub offset: Point<ScaledPixels>,
}
impl Default for ScaledPaintTransform {
    fn default() -> Self {
        Self {
            scale: 1.,
            offset: point(ScaledPixels(0.), ScaledPixels(0.)),
        }
    }
}
impl ScaledPaintTransform {
    pub(crate) fn is_finite(self) -> bool {
        [self.scale, self.offset.x.0, self.offset.y.0]
            .iter()
            .all(|v| v.is_finite())
    }
    pub(crate) fn compose(self, child: Self) -> Self {
        Self {
            scale: self.scale * child.scale,
            offset: self.offset + child.offset * self.scale,
        }
    }
    pub(crate) fn point(self, p: Point<ScaledPixels>) -> Point<ScaledPixels> {
        p * self.scale + self.offset
    }
    pub(crate) fn bounds(self, b: Bounds<ScaledPixels>) -> Bounds<ScaledPixels> {
        if self == Self::default() {
            return b;
        }
        Bounds {
            origin: self.point(b.origin),
            size: size(b.size.width * self.scale, b.size.height * self.scale),
        }
    }
    pub(crate) fn matrix(self) -> crate::TransformationMatrix {
        crate::TransformationMatrix {
            rotation_scale: [[self.scale, 0.], [0., self.scale]],
            translation: [self.offset.x.0, self.offset.y.0],
        }
    }
}
