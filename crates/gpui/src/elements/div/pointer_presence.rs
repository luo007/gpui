use super::InteractiveElementState;
use crate::{App, Hitbox, Window};
use std::{cell::RefCell, rc::Rc};

type Observer = Rc<dyn Fn(&bool, &mut Window, &mut App)>;

#[derive(Default)]
pub(crate) struct State {
    present: bool,
}

fn update(
    state: &Rc<RefCell<State>>,
    observer: &Observer,
    present: bool,
    window: &mut Window,
    cx: &mut App,
) {
    let changed = {
        let mut state = state.borrow_mut();
        let changed = state.present != present;
        state.present = present;
        changed
    };
    if changed {
        observer(&present, window, cx);
    }
}

fn present(hitbox: &Hitbox, window: &mut Window, cx: &App) -> bool {
    !cx.has_active_drag() && window.raw_pointer_presence(hitbox.id)
}

pub(super) fn register(
    observer: Box<dyn Fn(&bool, &mut Window, &mut App)>,
    hitbox: &Hitbox,
    element_state: &mut InteractiveElementState,
    window: &mut Window,
    _cx: &mut App,
) {
    let state = element_state
        .pointer_presence_state
        .get_or_insert_with(Default::default)
        .clone();
    let observer: Observer = Rc::from(observer);
    let hitbox = hitbox.clone();
    // 元数据同时用于真实输入和帧后核对，并随缓存paint区间重放。
    window.on_pointer_presence_frame(Rc::new(move |window, cx| {
        update(&state, &observer, present(&hitbox, window, cx), window, cx);
    }));
}
