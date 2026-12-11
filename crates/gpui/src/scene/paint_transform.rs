use super::*;
use crate::paint_transform::ScaledPaintTransform;

impl Primitive {
    pub(super) fn apply_paint_transform(&mut self, t: ScaledPaintTransform) {
        if t == ScaledPaintTransform::default() {
            return;
        }
        match self {
            Primitive::Quad(q) => {
                q.bounds = t.bounds(q.bounds);
                q.content_mask.bounds = t.bounds(q.content_mask.bounds);
                q.corner_radii = q.corner_radii.map(|v| *v * t.scale);
                q.border_widths = q.border_widths.map(|v| *v * t.scale);
            }
            Primitive::Shadow(s) => {
                s.bounds = t.bounds(s.bounds);
                s.content_mask.bounds = t.bounds(s.content_mask.bounds);
                s.blur_radius *= t.scale;
                s.corner_radii = s.corner_radii.map(|v| *v * t.scale);
                s.shape_bounds = t.bounds(s.shape_bounds);
                s.shape_corner_radii = s.shape_corner_radii.map(|v| *v * t.scale);
            }
            Primitive::Underline(u) => {
                u.bounds = t.bounds(u.bounds);
                u.content_mask.bounds = t.bounds(u.content_mask.bounds);
                u.thickness *= t.scale;
            }
            Primitive::Path(p) => {
                let mut tiles = p.tiles.transformed(t);
                p.paint.bounds = tiles.bounds();
                p.paint.content_mask.bounds = t.bounds(p.paint.content_mask.bounds);
                tiles.retain_visible(p.paint.content_mask.bounds);
                p.bounds = tiles.painted_bounds();
                p.tiles = Rc::new(tiles);
            }
            Primitive::MonochromeSprite(s) => {
                // 图标原有旋转/缩放先执行；外层作用域只组合一次，atlas纹理不重采样。
                s.transformation = t.matrix().compose(s.transformation);
                s.content_mask.bounds = t.bounds(s.content_mask.bounds);
            }
            Primitive::SubpixelSprite(s) => {
                s.transformation = t.matrix().compose(s.transformation);
                s.content_mask.bounds = t.bounds(s.content_mask.bounds);
            }
            Primitive::PolychromeSprite(s) => {
                s.bounds = t.bounds(s.bounds);
                s.content_mask.bounds = t.bounds(s.content_mask.bounds);
                s.corner_radii = s.corner_radii.map(|v| *v * t.scale);
            }
            Primitive::Surface(s) => {
                s.bounds = t.bounds(s.bounds);
                s.content_mask.bounds = t.bounds(s.content_mask.bounds);
            }
            Primitive::NativeView(v) => {
                v.bounds = t.bounds(v.bounds);
                v.content_mask.bounds = t.bounds(v.content_mask.bounds);
            }
        }
    }
}
