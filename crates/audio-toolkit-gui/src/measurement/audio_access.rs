use super::MeasurementWorkspace;
use crate::capture::{Devices, Setup};
use gpui::{App, Context, EntityId, Global};

/// Hardware discovery can briefly open devices. Fake audio can run during a scan.
#[derive(Default)]
pub(super) struct AudioAccess {
    owner: Option<EntityId>,
    hardware: bool,
    scans: usize,
}

impl Global for AudioAccess {}

impl AudioAccess {
    pub(super) fn scanning_hardware(setup: Setup, cx: &App) -> bool {
        matches!(setup.devices, Devices::Hardware(_)) && cx.global::<Self>().scans != 0
    }

    pub(super) fn can_scan(cx: &App) -> bool {
        !cx.global::<Self>().hardware
    }

    pub(super) fn scan_started(cx: &mut App) {
        cx.global_mut::<Self>().scans += 1;
    }

    pub(super) fn scan_finished(cx: &mut App) {
        cx.global_mut::<Self>().scans -= 1;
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
        access.hardware = matches!(setup.devices, Devices::Hardware(_));
        Some(job)
    }

    pub(super) fn release(cx: &mut App) {
        let access = cx.global_mut::<Self>();
        access.owner = None;
        access.hardware = false;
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
