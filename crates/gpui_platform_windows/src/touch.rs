use gpui::{
    Modifiers, PinchEvent, Pixels, PlatformInput, Point, TouchEvent, TouchId, TouchPhase, px,
};

#[derive(Clone, Debug)]
struct ActiveTouch {
    pointer_id: u32,
    touch_id: TouchId,
    position: Point<Pixels>,
    suppressed_after_pinch: bool,
}

#[derive(Clone, Copy, Debug)]
struct ActivePinch {
    ids: [u32; 2],
    last_distance: f32,
    last_center: Point<Pixels>,
}

/// 跟踪 Windows 触摸屏 `PT_TOUCH` 指针生命周期，输出单指 `TouchEvent` 或双指 `PinchEvent`。
#[derive(Default)]
pub(crate) struct WindowsTouchState {
    next_id: u64,
    active: Vec<ActiveTouch>,
    pinch: Option<ActivePinch>,
}

impl WindowsTouchState {
    pub(crate) fn is_tracked(&self, pointer_id: u32) -> bool {
        self.active
            .iter()
            .any(|entry| entry.pointer_id == pointer_id)
    }

    pub(crate) fn on_down(
        &mut self,
        pointer_id: u32,
        position: Point<Pixels>,
        force: Option<f32>,
        modifiers: Modifiers,
    ) -> Vec<PlatformInput> {
        if let Some(existing) = self
            .active
            .iter_mut()
            .find(|entry| entry.pointer_id == pointer_id)
        {
            existing.position = position;
            return Vec::new();
        }
        let Some(next) = self.next_id.checked_add(1) else {
            return Vec::new();
        };
        self.next_id = next;
        let touch_id = TouchId(next);
        self.active.push(ActiveTouch {
            pointer_id,
            touch_id,
            position,
            suppressed_after_pinch: false,
        });

        let mut events = Vec::new();
        if self.active.len() == 1 && self.pinch.is_none() {
            events.push(PlatformInput::Touch(TouchEvent {
                id: touch_id,
                phase: TouchPhase::Started,
                position,
                predicted_position: None,
                timestamp: None,
                force,
            }));
        } else if self.active.len() == 2 && self.pinch.is_none() {
            let first = &mut self.active[0];
            if !first.suppressed_after_pinch {
                events.push(PlatformInput::Touch(TouchEvent {
                    id: first.touch_id,
                    phase: TouchPhase::Cancelled,
                    position: first.position,
                    predicted_position: None,
                    timestamp: None,
                    force: None,
                }));
                first.suppressed_after_pinch = true;
            }
            self.active[1].suppressed_after_pinch = true;
            let (center, distance) =
                pinch_geometry(self.active[0].position, self.active[1].position);
            self.pinch = Some(ActivePinch {
                ids: [self.active[0].pointer_id, self.active[1].pointer_id],
                last_distance: distance.max(1.0),
                last_center: center,
            });
            events.push(PlatformInput::Pinch(PinchEvent {
                position: center,
                delta: 0.0,
                modifiers,
                phase: TouchPhase::Started,
            }));
        }
        events
    }

    pub(crate) fn on_update(
        &mut self,
        pointer_id: u32,
        position: Point<Pixels>,
        force: Option<f32>,
        modifiers: Modifiers,
    ) -> Vec<PlatformInput> {
        let Some(index) = self
            .active
            .iter()
            .position(|entry| entry.pointer_id == pointer_id)
        else {
            return Vec::new();
        };
        let prev_position = self.active[index].position;
        self.active[index].position = position;

        if let Some(mut pinch) = self.pinch {
            if !pinch.ids.contains(&pointer_id) {
                return Vec::new();
            }
            let Some(first) = self
                .active
                .iter()
                .find(|entry| entry.pointer_id == pinch.ids[0])
            else {
                return Vec::new();
            };
            let Some(second) = self
                .active
                .iter()
                .find(|entry| entry.pointer_id == pinch.ids[1])
            else {
                return Vec::new();
            };
            let (center, distance) = pinch_geometry(first.position, second.position);
            if distance >= 8.0 && pinch.last_distance >= 8.0 {
                let delta = (distance / pinch.last_distance) - 1.0;
                if delta.abs() > 1e-4 {
                    pinch.last_distance = distance;
                    pinch.last_center = center;
                    self.pinch = Some(pinch);
                    return vec![PlatformInput::Pinch(PinchEvent {
                        position: center,
                        delta,
                        modifiers,
                        phase: TouchPhase::Moved,
                    })];
                }
            } else if distance >= 8.0 && pinch.last_distance < 8.0 {
                pinch.last_distance = distance;
                pinch.last_center = center;
                self.pinch = Some(pinch);
            }
            return Vec::new();
        }

        if index == 0 && !self.active[0].suppressed_after_pinch && position != prev_position {
            return vec![PlatformInput::Touch(TouchEvent {
                id: self.active[0].touch_id,
                phase: TouchPhase::Moved,
                position,
                predicted_position: None,
                timestamp: None,
                force,
            })];
        }
        Vec::new()
    }

    pub(crate) fn on_up(
        &mut self,
        pointer_id: u32,
        position: Point<Pixels>,
        force: Option<f32>,
        modifiers: Modifiers,
    ) -> Vec<PlatformInput> {
        self.finish_pointer(pointer_id, position, force, modifiers, TouchPhase::Ended)
    }

    pub(crate) fn on_cancel(
        &mut self,
        pointer_id: u32,
        modifiers: Modifiers,
    ) -> Vec<PlatformInput> {
        let Some(pos) = self
            .active
            .iter()
            .find(|entry| entry.pointer_id == pointer_id)
            .map(|entry| entry.position)
        else {
            return Vec::new();
        };
        self.finish_pointer(pointer_id, pos, None, modifiers, TouchPhase::Cancelled)
    }

    pub(crate) fn clear_all(&mut self, modifiers: Modifiers) -> Vec<PlatformInput> {
        let mut events = Vec::new();
        if let Some(pinch) = self.pinch.take() {
            events.push(PlatformInput::Pinch(PinchEvent {
                position: pinch.last_center,
                delta: 0.0,
                modifiers,
                phase: TouchPhase::Ended,
            }));
        } else if let Some(first) = self.active.first()
            && !first.suppressed_after_pinch
        {
            events.push(PlatformInput::Touch(TouchEvent {
                id: first.touch_id,
                phase: TouchPhase::Cancelled,
                position: first.position,
                predicted_position: None,
                timestamp: None,
                force: None,
            }));
        }
        self.active.clear();
        events
    }

    fn finish_pointer(
        &mut self,
        pointer_id: u32,
        position: Point<Pixels>,
        force: Option<f32>,
        modifiers: Modifiers,
        touch_phase: TouchPhase,
    ) -> Vec<PlatformInput> {
        let Some(index) = self
            .active
            .iter()
            .position(|entry| entry.pointer_id == pointer_id)
        else {
            return Vec::new();
        };
        let removed = self.active.remove(index);
        let was_primary = index == 0;

        if let Some(pinch) = self.pinch
            && pinch.ids.contains(&pointer_id)
        {
            self.pinch = None;
            for entry in &mut self.active {
                entry.suppressed_after_pinch = true;
            }
            return vec![PlatformInput::Pinch(PinchEvent {
                position: pinch.last_center,
                delta: 0.0,
                modifiers,
                phase: TouchPhase::Ended,
            })];
        }

        if self.pinch.is_none() && was_primary && !removed.suppressed_after_pinch {
            return vec![PlatformInput::Touch(TouchEvent {
                id: removed.touch_id,
                phase: touch_phase,
                position,
                predicted_position: None,
                timestamp: None,
                force: (touch_phase == TouchPhase::Ended)
                    .then_some(force)
                    .flatten(),
            })];
        }

        Vec::new()
    }
}

fn pinch_geometry(a: Point<Pixels>, b: Point<Pixels>) -> (Point<Pixels>, f32) {
    let ax = f32::from(a.x);
    let ay = f32::from(a.y);
    let bx = f32::from(b.x);
    let by = f32::from(b.y);
    let center = Point::new(px((ax + bx) * 0.5), px((ay + by) * 0.5));
    let distance = (bx - ax).hypot(by - ay);
    (center, distance)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::point;

    #[test]
    fn single_finger_lifecycle_emits_touch_events() {
        let mut state = WindowsTouchState::default();
        let mods = Modifiers::default();

        let started = state.on_down(11, point(px(10.), px(20.)), Some(0.5), mods);
        assert!(matches!(
            started.as_slice(),
            [PlatformInput::Touch(TouchEvent {
                phase: TouchPhase::Started,
                ..
            })]
        ));
        assert!(state.is_tracked(11));

        let moved = state.on_update(11, point(px(15.), px(45.)), Some(0.5), mods);
        assert!(matches!(
            moved.as_slice(),
            [PlatformInput::Touch(TouchEvent {
                phase: TouchPhase::Moved,
                ..
            })]
        ));

        let ended = state.on_up(11, point(px(15.), px(45.)), Some(0.5), mods);
        assert!(matches!(
            ended.as_slice(),
            [PlatformInput::Touch(TouchEvent {
                phase: TouchPhase::Ended,
                ..
            })]
        ));
        assert!(!state.is_tracked(11));
    }

    #[test]
    fn two_finger_pinch_cancels_primary_and_suppresses_residual_lift() {
        let mut state = WindowsTouchState::default();
        let mods = Modifiers::default();

        assert_eq!(
            state
                .on_down(1, point(px(100.), px(100.)), None, mods)
                .len(),
            1
        );
        let second = state.on_down(2, point(px(200.), px(100.)), None, mods);
        assert_eq!(second.len(), 2);
        assert!(matches!(
            &second[0],
            PlatformInput::Touch(TouchEvent {
                phase: TouchPhase::Cancelled,
                ..
            })
        ));
        assert!(matches!(
            &second[1],
            PlatformInput::Pinch(PinchEvent { phase: TouchPhase::Started, delta, .. }) if *delta == 0.0
        ));

        // 间距从 100 扩展到 150 -> delta = +0.5
        let zoom_in = state.on_update(2, point(px(250.), px(100.)), None, mods);
        assert_eq!(zoom_in.len(), 1);
        match &zoom_in[0] {
            PlatformInput::Pinch(pinch) => {
                assert_eq!(pinch.phase, TouchPhase::Moved);
                assert!((pinch.delta - 0.5).abs() < 1e-4, "delta={}", pinch.delta);
            }
            other => panic!("unexpected input: {other:?}"),
        }

        // 间距从 150 缩小到 120 -> delta = -0.2
        let zoom_out = state.on_update(2, point(px(220.), px(100.)), None, mods);
        assert_eq!(zoom_out.len(), 1);
        match &zoom_out[0] {
            PlatformInput::Pinch(pinch) => {
                assert_eq!(pinch.phase, TouchPhase::Moved);
                assert!((pinch.delta - (-0.2)).abs() < 1e-4, "delta={}", pinch.delta);
            }
            other => panic!("unexpected input: {other:?}"),
        }

        // 抬起第二根手指结束捏合，剩余第一根手指移动/抬起不得再触发单指 Touch 事件
        let pinch_end = state.on_up(2, point(px(220.), px(100.)), None, mods);
        assert!(matches!(
            pinch_end.as_slice(),
            [PlatformInput::Pinch(PinchEvent {
                phase: TouchPhase::Ended,
                ..
            })]
        ));
        assert!(
            state
                .on_update(1, point(px(110.), px(105.)), None, mods)
                .is_empty()
        );
        assert!(
            state
                .on_up(1, point(px(110.), px(105.)), None, mods)
                .is_empty()
        );
        assert!(!state.is_tracked(1));
    }

    #[test]
    fn cancel_and_clear_all_reset_active_touches() {
        let mut state = WindowsTouchState::default();
        let mods = Modifiers::default();

        state.on_down(5, point(px(10.), px(10.)), None, mods);
        let cancelled = state.on_cancel(5, mods);
        assert!(matches!(
            cancelled.as_slice(),
            [PlatformInput::Touch(TouchEvent {
                phase: TouchPhase::Cancelled,
                ..
            })]
        ));
        assert!(!state.is_tracked(5));

        state.on_down(6, point(px(10.), px(10.)), None, mods);
        state.on_down(7, point(px(50.), px(10.)), None, mods);
        let cleared = state.clear_all(mods);
        assert!(matches!(
            cleared.as_slice(),
            [PlatformInput::Pinch(PinchEvent {
                phase: TouchPhase::Ended,
                ..
            })]
        ));
        assert!(!state.is_tracked(6));
        assert!(!state.is_tracked(7));
    }
}
