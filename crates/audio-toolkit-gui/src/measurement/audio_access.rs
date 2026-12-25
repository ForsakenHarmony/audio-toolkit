use super::MeasurementWorkspace;
use gpui::{App, Context, Global, WeakEntity};

/// Reserve audio for one project until its worker has closed the stream.
pub(super) struct AudioAccess(Option<WeakEntity<MeasurementWorkspace>>);

impl Global for AudioAccess {}

impl AudioAccess {
    pub(super) fn in_use(cx: &App) -> bool {
        cx.try_global::<Self>()
            .is_some_and(|access| access.0.is_some())
    }

    pub(super) fn start<T>(
        cx: &mut Context<MeasurementWorkspace>,
        prepare: impl FnOnce() -> Option<T>,
    ) -> Option<T> {
        if Self::in_use(cx) {
            return None;
        }
        let job = prepare()?;
        let owner = cx.weak_entity();
        cx.set_global(Self(Some(owner)));
        Some(job)
    }

    pub(super) fn release(cx: &mut App) {
        cx.set_global(Self(None));
    }

    pub(super) fn other_project(cx: &Context<MeasurementWorkspace>) -> Option<String> {
        let owner = cx.try_global::<Self>()?.0.as_ref()?;
        if owner.entity_id() == cx.entity_id() {
            return None;
        }
        owner
            .read_with(cx, |view, _| {
                view.workspace.project_label().map(str::to_owned)
            })
            .ok()
            .flatten()
    }
}
