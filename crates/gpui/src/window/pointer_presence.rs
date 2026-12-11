use super::{HitTest, HitboxId, Window};
use crate::{App, MouseDownEvent, MouseExitEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point};
use std::{any::Any, rc::Rc};

pub(super) type FrameObserver = Rc<dyn Fn(&mut Window, &mut App)>;

struct HitTestCache {
    epoch: u64,
    position: Point<Pixels>,
    result: HitTest,
}

#[derive(Default)]
pub(super) struct WindowState {
    epoch: u64,
    exited: bool,
    hit_test: Option<HitTestCache>,
}
impl WindowState {
    pub(super) fn invalidate(&mut self) {
        self.hit_test = None;
    }
}

impl Window {
    pub(crate) fn on_pointer_presence_frame(&mut self, observer: FrameObserver) {
        if !self.is_presentation_only() {
            self.next_frame.pointer_presence_observers.push(observer);
        }
    }

    pub(super) fn commit_pointer_presence_frame(&mut self, cx: &mut App) {
        self.raw_pointer.epoch = self.raw_pointer.epoch.wrapping_add(1);
        self.raw_pointer.invalidate();
        if self.rendered_frame.pointer_presence_observers.is_empty() {
            return;
        }
        let epoch = self.raw_pointer.epoch;
        // 安全离开绘制借用后执行；旧帧即使复用相同元素ID也不能补发通知。
        self.defer(cx, move |window, cx| {
            window.update_pointer_presence(epoch, cx);
        });
    }

    fn update_pointer_presence(&mut self, epoch: u64, cx: &mut App) {
        let count = self.rendered_frame.pointer_presence_observers.len();
        for index in 0..count {
            if self.raw_pointer.epoch != epoch {
                break;
            }
            let Some(observer) = self
                .rendered_frame
                .pointer_presence_observers
                .get(index)
                .cloned()
            else {
                break;
            };
            observer(self, cx);
        }
    }

    pub(super) fn dispatch_pointer_presence(&mut self, event: &dyn Any, cx: &mut App) {
        if event.is::<MouseExitEvent>() {
            self.raw_pointer.exited = true;
        } else if event.is::<MouseMoveEvent>()
            || event.is::<MouseDownEvent>()
            || event.is::<MouseUpEvent>()
        {
            self.raw_pointer.exited = false;
        }
        // 直接观察真实输入，不伪造MouseMove，也不受业务监听的停止传播影响。
        self.update_pointer_presence(self.raw_pointer.epoch, cx);
    }

    pub(crate) fn raw_pointer_presence(&mut self, hitbox: HitboxId) -> bool {
        if self.raw_pointer.exited {
            return false;
        }
        let epoch = self.raw_pointer.epoch;
        let position = self.mouse_position;
        let stale = self
            .raw_pointer
            .hit_test
            .as_ref()
            .is_none_or(|cached| cached.epoch != epoch || cached.position != position);
        if stale {
            // 只按已提交帧和实际坐标扫描一次，不应用capture或键盘模态的hover捷径。
            let result = self.rendered_frame.hit_test(position);
            self.raw_pointer.hit_test = Some(HitTestCache {
                epoch,
                position,
                result,
            });
        }
        self.raw_pointer.hit_test.as_ref().is_some_and(|cached| {
            cached
                .result
                .ids
                .iter()
                .take(cached.result.hover_hitbox_count)
                .any(|id| *id == hitbox)
        })
    }
}
