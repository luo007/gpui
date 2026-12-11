use super::*;

#[derive(Clone, Default, PartialEq)]
pub(crate) struct PresentationContext {
    pub(super) only: bool,
    owners: SmallVec<[GlobalElementId; 2]>,
    input_epochs: SmallVec<[(GlobalElementId, u64); 2]>,
}

impl Window {
    pub(crate) fn is_presentation_only(&self) -> bool {
        self.presentation_context.only
    }

    pub(crate) fn presentation_context(&self) -> PresentationContext {
        self.presentation_context.clone()
    }

    pub(crate) fn presentation_input_epochs(&self) -> &SmallVec<[(GlobalElementId, u64); 2]> {
        &self.presentation_context.input_epochs
    }

    pub(crate) fn with_presentation_scope<R>(
        &mut self,
        id: Option<&GlobalElementId>,
        only: bool,
        input_epoch: u64,
        f: impl FnOnce(&mut Self) -> R,
    ) -> R {
        let mut context = self.presentation_context.clone();
        context.only |= only;
        if let Some(id) = id {
            if only && self.capture_presentation_owners.contains(id) {
                self.release_pointer();
            }
            context.owners.push(id.clone());
            context.input_epochs.push((id.clone(), input_epoch));
        }
        self.with_presentation_context(context, f)
    }

    pub(super) fn with_presentation_context<R>(
        &mut self,
        context: PresentationContext,
        f: impl FnOnce(&mut Self) -> R,
    ) -> R {
        if !context.only {
            self.next_frame
                .presentation_owners
                .extend(context.owners.iter().cloned());
        }
        let previous = mem::replace(&mut self.presentation_context, context);
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(self)));
        self.presentation_context = previous;
        match result {
            Ok(value) => value,
            Err(panic) => std::panic::resume_unwind(panic),
        }
    }

    pub(super) fn record_presentation_hitbox(&mut self, id: HitboxId) {
        if !self.presentation_context.owners.is_empty() {
            self.next_frame
                .hitbox_presentation_owners
                .insert(id, self.presentation_context.owners.clone());
        }
    }

    pub(crate) fn record_presentation_drag(&mut self, hitbox: HitboxId, drag: EntityId) {
        self.presentation_drag = self
            .rendered_frame
            .hitbox_presentation_owners
            .get(&hitbox)
            .filter(|owners| !owners.is_empty())
            .map(|owners| (drag, owners.clone()));
    }

    pub(crate) fn cancel_exiting_presentation_drag(
        &mut self,
        id: Option<&GlobalElementId>,
        only: bool,
        cx: &mut App,
    ) {
        if only
            && id.is_some_and(|id| {
                self.presentation_drag
                    .as_ref()
                    .is_some_and(|(_, owners)| owners.contains(id))
            })
        {
            self.cancel_owned_presentation_drag(cx);
        }
    }

    fn cancel_owned_presentation_drag(&mut self, cx: &mut App) {
        if let Some((drag_id, _)) = self.presentation_drag.take() {
            // 后续其他表面或窗口已开始新拖动时，旧归属记录不能取消新业务。
            if cx
                .active_drag
                .as_ref()
                .is_some_and(|drag| drag.view.entity_id() == drag_id)
            {
                cx.stop_active_drag(self);
            }
        }
    }

    pub(super) fn release_unmounted_presentation_capture(&mut self, cx: &mut App) {
        if self
            .capture_presentation_owners
            .iter()
            .any(|id| !self.next_frame.presentation_owners.contains(id))
        {
            self.release_pointer();
        }
        if self.presentation_drag.as_ref().is_some_and(|(_, owners)| {
            owners
                .iter()
                .any(|id| !self.next_frame.presentation_owners.contains(id))
        }) {
            self.cancel_owned_presentation_drag(cx);
        }
    }
}
