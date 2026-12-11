use super::{InvalidPaintTransform, PaintTransform};
use crate::{
    AnyElement, App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, IntoElement,
    LayoutId, Pixels, Point, Window, point, px,
};

/// 在元素实际中心应用绘制变换；沿用子元素的布局及命中。
pub struct PaintTransformed {
    child: AnyElement,
    scale: f32,
    translation: Point<Pixels>,
    opacity: f32,
}
impl PaintTransformed {
    /// 装饰性变换无效时仍保留同一个业务控件，按恒等变换呈现。
    pub fn new_or_identity(
        child: impl IntoElement,
        scale: f32,
        translation: Point<Pixels>,
        opacity: f32,
    ) -> Self {
        let valid = PaintTransform::new(point(px(0.), px(0.)), scale, translation, opacity).is_ok();
        Self {
            child: child.into_any_element(),
            scale: if valid { scale } else { 1. },
            translation: if valid {
                translation
            } else {
                point(px(0.), px(0.))
            },
            opacity: if valid { opacity } else { 1. },
        }
    }
    /// 参数在构造时校验，中心在prepaint时按真正布局确定。
    pub fn new(
        child: impl IntoElement,
        scale: f32,
        translation: Point<Pixels>,
        opacity: f32,
    ) -> Result<Self, InvalidPaintTransform> {
        PaintTransform::new(point(px(0.), px(0.)), scale, translation, opacity)?;
        Ok(Self {
            child: child.into_any_element(),
            scale,
            translation,
            opacity,
        })
    }
}
impl Element for PaintTransformed {
    type RequestLayoutState = ();
    type PrepaintState = PaintTransform;
    fn id(&self) -> Option<ElementId> {
        None
    }
    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }
    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.child.request_layout(window, cx), ())
    }
    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> PaintTransform {
        let local =
            PaintTransform::new(bounds.center(), self.scale, self.translation, self.opacity)
                .unwrap_or_default();
        if window
            .with_paint_transform(local, |w| {
                self.child.prepaint(w, cx);
            })
            .is_ok()
        {
            local
        } else {
            self.child.prepaint(window, cx);
            PaintTransform::default()
        }
    }
    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        local: &mut PaintTransform,
        window: &mut Window,
        cx: &mut App,
    ) {
        if window
            .with_paint_transform(*local, |w| self.child.paint(w, cx))
            .is_err()
        {
            self.child.paint(window, cx);
        }
    }
}
