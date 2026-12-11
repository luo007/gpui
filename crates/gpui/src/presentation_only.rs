use crate::{
    AnyElement, App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, IntoElement,
    LayoutId, Pixels, Window,
};

/// 保留子树的布局、实体和绘制，但在退出呈现时停止该子树的输入登记。
///
/// `id`在打开和关闭期间须保持相同；触发器应置于本边界之外。
pub struct PresentationOnly {
    id: ElementId,
    only: bool,
    input_epoch: u64,
    child: AnyElement,
}

impl PresentationOnly {
    /// 用稳定ID包裹子树；`only=true`时保留绘制并取消该子树的待释放输入。
    pub fn new(id: impl Into<ElementId>, only: bool, child: impl IntoElement) -> Self {
        Self {
            id: id.into(),
            only,
            input_epoch: 0,
            child: child.into_any_element(),
        }
    }

    /// 逻辑关闭时递增，取消未经过退出绘制就重开的旧Div待释放输入。
    /// 保留元素ID、业务实体和滚动；具体业务拖动仍由所属控件负责取消。
    pub fn input_epoch(mut self, epoch: u64) -> Self {
        self.input_epoch = epoch;
        self
    }
}

impl Element for PresentationOnly {
    type RequestLayoutState = ();
    type PrepaintState = ();
    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }
    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }
    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        window.cancel_exiting_presentation_drag(id, self.only, cx);
        let layout = window.with_presentation_scope(id, self.only, self.input_epoch, |w| {
            self.child.request_layout(w, cx)
        });
        (layout, ())
    }
    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        window.cancel_exiting_presentation_drag(id, self.only, cx);
        window.with_presentation_scope(id, self.only, self.input_epoch, |w| {
            self.child.prepaint(w, cx)
        });
    }
    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        window
            .with_presentation_scope(id, self.only, self.input_epoch, |w| self.child.paint(w, cx));
    }
}
