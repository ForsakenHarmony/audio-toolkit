#[cfg(test)]
mod tests;

#[cfg(windows)]
mod pnp;

use super::{Device, RouteError};
use cpal::DeviceDirection;

/// Evidence from the Windows device tree for one CPAL endpoint.
#[derive(Debug)]
pub struct WasapiEndpoint {
    direction: DeviceDirection,
    interface: Interface,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct Interface {
    container: u128,
    parent: String,
    arrival: u64,
}

pub(super) fn pair(input: &Device, output: &Device) -> Result<Interface, RouteError> {
    if input.id == output.id {
        return Err(RouteError::Loopback);
    }
    let (Some(input), Some(output)) = (&input.wasapi, &output.wasapi) else {
        return Err(RouteError::UnverifiedWasapi);
    };
    if input.direction == DeviceDirection::Output {
        return Err(RouteError::Loopback);
    }
    if input.direction != DeviceDirection::Input || output.direction != DeviceDirection::Output {
        return Err(RouteError::UnverifiedWasapi);
    }
    if input.interface.container != output.interface.container {
        return Err(RouteError::DifferentInterfaces);
    }
    if input.interface != output.interface {
        return Err(RouteError::UnverifiedWasapi);
    }
    Ok(input.interface.clone())
}

pub(super) fn identify(id: &cpal::DeviceId, direction: DeviceDirection) -> Option<WasapiEndpoint> {
    #[cfg(windows)]
    if id.host() == cpal::HostId::Wasapi {
        return pnp::properties(id.id())?.endpoint(direction);
    }
    #[cfg(not(windows))]
    let _ = (id, direction);
    None
}

#[cfg(any(windows, test))]
struct Properties {
    container: u128,
    parent_container: u128,
    usb_media: bool,
    local: bool,
    parent: String,
    arrival: u64,
}

#[cfg(any(windows, test))]
impl Properties {
    fn endpoint(self, direction: DeviceDirection) -> Option<WasapiEndpoint> {
        if self.container == 0
            || self.container != self.parent_container
            || !self.usb_media
            || self.local
            || self.parent.is_empty()
            || self.arrival == 0
        {
            return None;
        }
        Some(WasapiEndpoint {
            direction,
            interface: Interface {
                container: self.container,
                parent: self.parent,
                arrival: self.arrival,
            },
        })
    }
}

// CPAL 0.18.2 advertises one exact rate per WASAPI layout, including
// playback rates that would require automatic conversion.
#[cfg(any(windows, test))]
pub(super) fn playback_layouts(
    mix_rate: u32,
    layouts: impl Iterator<Item = cpal::SupportedStreamConfigRange>,
) -> Vec<cpal::SupportedStreamConfigRange> {
    layouts
        .filter(|layout| {
            layout.min_sample_rate() == mix_rate && layout.max_sample_rate() == mix_rate
        })
        .collect()
}
