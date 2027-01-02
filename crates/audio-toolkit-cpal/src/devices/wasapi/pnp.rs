//! Read Plug and Play metadata only. CPAL owns enumeration and audio I/O.
use windows::{
    core::{IInspectable, Interface, RuntimeType, GUID, HSTRING},
    Devices::Enumeration::{DeviceInformation, DeviceInformationKind},
    Foundation::{
        Collections::{IIterable, IMapView},
        DateTime, IReference,
    },
    Win32::Devices::DeviceAndDriverInstallation::{GUID_BUS_TYPE_USB, GUID_DEVCLASS_MEDIA},
};

use super::Properties;

const PRESENT: &str = "System.Devices.Present";
const CONTAINER: &str = "System.Devices.ContainerId";
const PARENT: &str = "System.Devices.Parent";
const CLASS: &str = "System.Devices.ClassGuid";
const LOCAL: &str = "System.Devices.InLocalMachineContainer";
// WinRT accepts the device property key as "{GUID} PID" for properties
// without a canonical name (DEVPKEY_Device_BusTypeGuid and LastArrivalDate).
const BUS: &str = "{A45C254E-DF1C-4EFD-8020-67D146A850E0} 21";
const ARRIVAL: &str = "{83DA6326-97A6-4088-9453-A1923F573B29} 102";

pub(super) fn properties(endpoint: &str) -> Option<Properties> {
    read(endpoint, DeviceNode::query)
}

fn read(
    endpoint: &str,
    query: impl Fn(&HSTRING, &[&str]) -> Option<DeviceNode>,
) -> Option<Properties> {
    if endpoint.is_empty() || endpoint.contains('\0') {
        return None;
    }
    // Use the entire opaque CPAL ID. Only follow the connection parent,
    // never a shared hub or the container's other devices.
    let path = HSTRING::from(format!(r"SWD\MMDEVAPI\{endpoint}"));
    let node = query(&path, &[PRESENT, CONTAINER, PARENT])?;
    // A cached device ID can still resolve after disconnect.
    if !node.get::<bool>(PRESENT)? {
        return None;
    }
    let parent: HSTRING = node.get(PARENT)?;
    if parent.is_empty() || parent.contains(&0) {
        return None;
    }
    let adapter = query(&parent, &[PRESENT, CONTAINER, CLASS, BUS, LOCAL, ARRIVAL])?;
    if !adapter.get::<bool>(PRESENT)? {
        return None;
    }
    let arrival: DateTime = adapter.get(ARRIVAL)?;

    Some(Properties {
        container: node.get::<GUID>(CONTAINER)?.to_u128(),
        parent_container: adapter.get::<GUID>(CONTAINER)?.to_u128(),
        usb_media: adapter.get::<GUID>(CLASS)? == GUID_DEVCLASS_MEDIA
            && adapter.get::<GUID>(BUS)? == GUID_BUS_TYPE_USB,
        local: adapter.get(LOCAL)?,
        arrival: arrival.universal_time.try_into().ok()?,
        parent: String::try_from(parent).ok()?,
    })
}

struct DeviceNode(IMapView<HSTRING, IInspectable>);

impl DeviceNode {
    fn query(id: &HSTRING, keys: &[&str]) -> Option<Self> {
        let names: Vec<_> = keys.iter().copied().map(HSTRING::from).collect();
        let requested = IIterable::<HSTRING>::from(names);
        // Only wait on the discovery or stream preparation worker.
        let device = DeviceInformation::CreateFromIdAsyncWithKindAndAdditionalProperties(
            id,
            &requested,
            DeviceInformationKind::Device,
        )
        .ok()?
        .join()
        .ok()?;
        Some(Self(device.Properties().ok()?))
    }

    fn get<T: RuntimeType + 'static>(&self, name: &str) -> Option<T> {
        self.0
            .Lookup(&HSTRING::from(name))
            .ok()?
            .cast::<IReference<T>>()
            .ok()?
            .Value()
            .ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::devices::{Host, RouteError};
    use audio_toolkit_measurement::RequiredChannels;
    use cpal::DeviceDirection;
    use windows::Foundation::{Collections::PropertySet, PropertyValue};

    #[test]
    fn only_present_devices_with_typed_winrt_properties_can_form_a_route() {
        let route = |present, arrival: IInspectable| {
            let query = |id: &HSTRING, keys: &[&str]| {
                let values = PropertySet::new().unwrap();
                for &key in keys {
                    let value = match key {
                        PRESENT => {
                            PropertyValue::CreateBoolean(id != "adapter-1" || present).unwrap()
                        }
                        CONTAINER => PropertyValue::CreateGuid(GUID::from_u128(1)).unwrap(),
                        PARENT if id == r"SWD\MMDEVAPI\mic" => {
                            PropertyValue::CreateString(&"adapter-1".into()).unwrap()
                        }
                        CLASS => PropertyValue::CreateGuid(GUID_DEVCLASS_MEDIA).unwrap(),
                        BUS => PropertyValue::CreateGuid(GUID_BUS_TYPE_USB).unwrap(),
                        LOCAL => PropertyValue::CreateBoolean(false).unwrap(),
                        ARRIVAL => arrival.clone(),
                        _ => return None,
                    };
                    values.Insert(&HSTRING::from(key), &value).unwrap();
                }
                Some(DeviceNode(values.GetView().unwrap()))
            };
            let mut host = Host::wasapi_fixture(42);
            host.devices[0].wasapi =
                read("mic", query).and_then(|p| p.endpoint(DeviceDirection::Input));
            host.route(
                "mic",
                "speakers",
                48_000,
                RequiredChannels {
                    highest_input: 0,
                    highest_output: 0,
                },
            )
        };
        let time = PropertyValue::CreateDateTime(DateTime { universal_time: 42 }).unwrap();

        let verified = route(true, time.clone());
        let disconnected = route(false, time);
        let mistyped = route(true, PropertyValue::CreateUInt64(42).unwrap());

        assert!(verified.is_ok());
        assert_eq!(disconnected, Err(RouteError::UnverifiedWasapi));
        assert_eq!(mistyped, Err(RouteError::UnverifiedWasapi));
    }
}
