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
        return Some(WasapiEndpoint {
            direction,
            interface: pnp::interface(id.id())?,
        });
    }
    #[cfg(not(windows))]
    let _ = (id, direction);
    None
}
