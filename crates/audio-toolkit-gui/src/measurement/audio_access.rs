use super::MeasurementWorkspace;
use crate::capture::{Devices, Setup};
use gpui::{App, Context, EntityId, Global};

/// Hardware discovery can briefly open devices. Fake audio can run during a scan.
#[derive(Default)]
pub(super) struct AudioAccess {
    owner: Option<EntityId>,
    hardware_capture: bool,
    scanning: bool,
}

impl Global for AudioAccess {}

impl AudioAccess {
    pub(super) fn scanning_hardware(setup: Setup, cx: &App) -> bool {
        matches!(setup.devices, Devices::Hardware(_)) && cx.global::<Self>().scanning
    }

    pub(super) fn can_scan(cx: &App) -> bool {
        let access = cx.global::<Self>();
        !access.hardware_capture && !access.scanning
    }

    pub(super) fn scan_started(cx: &mut App) {
        cx.global_mut::<Self>().scanning = true;
    }

    pub(super) fn scan_finished(cx: &mut App) {
        cx.global_mut::<Self>().scanning = false;
    }

    pub(super) fn unavailable(setup: Setup, cx: &App) -> bool {
        cx.global::<Self>().owner.is_some() || Self::scanning_hardware(setup, cx)
    }

    pub(super) fn start<T>(
        setup: Setup,
        cx: &mut Context<MeasurementWorkspace>,
        prepare: impl FnOnce() -> Option<T>,
    ) -> Option<T> {
        if Self::unavailable(setup, cx) {
            return None;
        }
        let job = prepare()?;
        let owner = cx.entity_id();
        let access = cx.global_mut::<Self>();
        access.owner = Some(owner);
        access.hardware_capture = matches!(setup.devices, Devices::Hardware(_));
        Some(job)
    }

    pub(super) fn release(cx: &mut App) {
        let access = cx.global_mut::<Self>();
        access.owner = None;
        access.hardware_capture = false;
    }

    /// Keep Stop and Escape available until this window's sweep has ended.
    pub(super) async fn wait_for_capture(window: gpui::AnyWindowHandle, cx: &mut gpui::AsyncApp) {
        while let Some((changed, subscription)) = cx.update(|cx| {
            let owner = cx.global::<Self>().owner?;
            let id = window
                .read::<MeasurementWorkspace, _, _>(cx, |view, _| view.entity_id())
                .ok()?;
            if owner != id {
                return None;
            }
            let (signal, changed) = futures_channel::oneshot::channel::<()>();
            let mut signal = Some(signal);
            let subscription = cx.observe_global::<Self>(move |_| drop(signal.take()));
            Some((changed, subscription))
        }) {
            let _ = changed.await;
            drop(subscription);
        }
    }

    pub(super) fn other_project(cx: &Context<MeasurementWorkspace>) -> Option<String> {
        let owner = cx.global::<Self>().owner?;
        if owner == cx.entity_id() {
            return None;
        }
        cx.global::<crate::ProjectWindows>()
            .labels
            .get(&owner)
            .cloned()
    }
}
