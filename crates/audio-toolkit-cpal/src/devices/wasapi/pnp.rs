//! Read Plug and Play metadata only. CPAL owns enumeration and audio I/O.
use windows::{
    core::{GUID, HSTRING},
    Win32::{
        Devices::{
            DeviceAndDriverInstallation::{
                CM_Get_DevNode_PropertyW, CM_Get_Device_IDW, CM_Get_Parent, CM_Locate_DevNodeW,
                CM_LOCATE_DEVNODE_NORMAL, CR_SUCCESS, GUID_BUS_TYPE_USB, GUID_DEVCLASS_MEDIA,
                MAX_DEVICE_ID_LEN,
            },
            Properties::{
                DEVPKEY_Device_BusTypeGuid, DEVPKEY_Device_ClassGuid, DEVPKEY_Device_ContainerId,
                DEVPKEY_Device_InLocalMachineContainer, DEVPKEY_Device_LastArrivalDate,
                DEVPROPTYPE, DEVPROP_TYPE_BOOLEAN, DEVPROP_TYPE_FILETIME, DEVPROP_TYPE_GUID,
            },
        },
        Foundation::DEVPROPKEY,
    },
};

use super::Properties;

pub(super) fn properties(endpoint: &str) -> Option<Properties> {
    if endpoint.is_empty() || endpoint.contains('\0') {
        return None;
    }
    // Use the entire opaque CPAL ID to locate the present endpoint. Never
    // compare pieces of two endpoint IDs or walk up to a shared hub.
    let path = HSTRING::from(format!(r"SWD\MMDEVAPI\{endpoint}"));
    let mut node = 0;
    let mut parent = 0;
    let mut id = [0; MAX_DEVICE_ID_LEN as usize];
    // SAFETY: path is NUL terminated. All out parameters are live and writable.
    unsafe {
        if CM_Locate_DevNodeW(&mut node, &path, CM_LOCATE_DEVNODE_NORMAL) != CR_SUCCESS
            || CM_Get_Parent(&mut parent, node, 0) != CR_SUCCESS
            || CM_Get_Device_IDW(parent, &mut id, 0) != CR_SUCCESS
        {
            return None;
        }
    }

    Some(Properties {
        container: guid(node, &DEVPKEY_Device_ContainerId)?.to_u128(),
        parent_container: guid(parent, &DEVPKEY_Device_ContainerId)?.to_u128(),
        usb_media: guid(parent, &DEVPKEY_Device_ClassGuid)? == GUID_DEVCLASS_MEDIA
            && guid(parent, &DEVPKEY_Device_BusTypeGuid)? == GUID_BUS_TYPE_USB,
        local: property(
            parent,
            &DEVPKEY_Device_InLocalMachineContainer,
            DEVPROP_TYPE_BOOLEAN,
        )? != [0],
        arrival: u64::from_le_bytes(property(
            parent,
            &DEVPKEY_Device_LastArrivalDate,
            DEVPROP_TYPE_FILETIME,
        )?),
        parent: String::from_utf16(&id[..id.iter().position(|&c| c == 0)?]).ok()?,
    })
}

fn guid(node: u32, key: &DEVPROPKEY) -> Option<GUID> {
    let bytes: [u8; 16] = property(node, key, DEVPROP_TYPE_GUID)?;
    // SAFETY: a Windows GUID consists of 16 bytes with no invalid bit patterns.
    Some(unsafe { std::mem::transmute::<[u8; 16], GUID>(bytes) })
}

fn property<const N: usize>(node: u32, key: &DEVPROPKEY, expected: DEVPROPTYPE) -> Option<[u8; N]> {
    let mut bytes = [0; N];
    let mut size = N as u32;
    let mut kind = DEVPROPTYPE::default();
    // SAFETY: the size in bytes matches the writable buffer. No pointer escapes.
    let status = unsafe {
        CM_Get_DevNode_PropertyW(node, key, &mut kind, Some(bytes.as_mut_ptr()), &mut size, 0)
    };
    (status == CR_SUCCESS && kind == expected && size as usize == N).then_some(bytes)
}
