//! The portal as a USB device: its descriptors and the requests a PC sends to control it.

use super::device::Portal;

pub const VENDOR_ID: u16 = 0x1430;
pub const PRODUCT_ID: u16 = 0x0150;

const DEVICE: [u8; 18] = [
    18, 1, 0x00, 0x02, 0, 0, 0, 64, 0x30, 0x14, 0x50, 0x01, 0x00, 0x01, 1, 2, 0, 1,
];
/// One vendor-defined HID collection with 32-byte input and output reports.
const HID_REPORT: [u8; 29] = [
    0x06, 0x00, 0xff, 0x09, 0x01, 0xa1, 0x01, 0x19, 0x01, 0x29, 0x40, 0x15, 0x00, 0x26, 0xff, 0x00,
    0x75, 0x08, 0x95, 0x20, 0x81, 0x00, 0x19, 0x01, 0x29, 0xff, 0x91, 0x00, 0xc0,
];
const HID: [u8; 9] = [9, 0x21, 0x11, 0x01, 0, 1, 0x22, HID_REPORT.len() as u8, 0];
const LANGUAGES: [u8; 4] = [4, 3, 0x09, 0x04];

/// The request code Windows uses to ask for the Microsoft OS descriptors.
const VENDOR_REQUEST: u8 = 0x20;

fn configuration() -> Vec<u8> {
    let parts: [&[u8]; 5] = [
        &[9, 2, 41, 0, 1, 1, 0, 0x80, 250],
        // Dolphin ignores the portal unless this says HID (class 3).
        &[9, 4, 0, 0, 2, 3, 0, 0, 0],
        &HID,
        &[7, 5, 0x81, 3, 64, 0, 1],
        &[7, 5, 0x02, 3, 64, 0, 1],
    ];
    parts.concat()
}

fn utf16(text: &str) -> Vec<u8> {
    text.encode_utf16().flat_map(u16::to_le_bytes).collect()
}

fn string(text: &str) -> Vec<u8> {
    let text = utf16(text);
    [&[text.len() as u8 + 2, 3], &text[..]].concat()
}

/// Microsoft OS 1.0 descriptors. They make Windows use its own WinUSB driver for the
/// portal, so users don't have to replace the driver with a tool like Zadig.
fn microsoft_os_string() -> Vec<u8> {
    [&[18, 3], &utf16("MSFT100")[..], &[VENDOR_REQUEST, 0]].concat()
}

fn microsoft_compatible_id() -> Vec<u8> {
    let mut descriptor = vec![40, 0, 0, 0, 0x00, 0x01, 4, 0, 1];
    descriptor.extend([0; 7]);
    descriptor.extend([0, 1]);
    descriptor.extend(b"WINUSB\0\0");
    descriptor.extend([0; 14]);
    descriptor
}

fn microsoft_properties() -> Vec<u8> {
    let name = utf16("DeviceInterfaceGUIDs\0");
    let data = utf16("{5C1B6E0B-7E5A-4B7E-9C0B-51A7A0C41E50}\0\0");
    let property_length = 14 + name.len() + data.len();
    let mut descriptor = Vec::new();
    descriptor.extend((10 + property_length as u32).to_le_bytes());
    descriptor.extend([0x00, 0x01, 5, 0, 1, 0]);
    descriptor.extend((property_length as u32).to_le_bytes());
    descriptor.extend(7u32.to_le_bytes()); // REG_MULTI_SZ
    descriptor.extend((name.len() as u16).to_le_bytes());
    descriptor.extend(name);
    descriptor.extend((data.len() as u32).to_le_bytes());
    descriptor.extend(data);
    descriptor
}

/// Handles a control request. Returns the data to send back, which is empty for a request
/// that only delivers something, or `None` to refuse it.
pub fn control(portal: &mut Portal, setup: [u8; 8], data: &[u8]) -> Option<Vec<u8>> {
    let [request_type, request, value_low, value_high, index, ..] = setup;
    let done = Some(Vec::new());
    match (request_type, request) {
        (0x80, 6) => match (value_high, value_low) {
            (1, _) => Some(DEVICE.to_vec()),
            (2, _) => Some(configuration()),
            (3, 0) => Some(LANGUAGES.to_vec()),
            (3, 1) => Some(string("Skylauncher")),
            (3, 2) => Some(string("Skylauncher Portal")),
            (3, 0xee) => Some(microsoft_os_string()),
            _ => None,
        },
        (0x81, 6) => match value_high {
            0x21 => Some(HID.to_vec()),
            0x22 => Some(HID_REPORT.to_vec()),
            _ => None,
        },
        (0xc0 | 0xc1, VENDOR_REQUEST) => match index {
            4 => Some(microsoft_compatible_id()),
            5 => Some(microsoft_properties()),
            _ => None,
        },
        // Status, configuration and interface.
        (0x80..=0x82, 0) => Some(vec![0, 0]),
        (0x80, 8) => Some(vec![1]),
        (0x81, 10) => Some(vec![0]),
        // Set address, configuration, interface, clear a halted endpoint, idle, protocol.
        (0x00, 5 | 9) | (0x01, 11) | (0x02, 1) | (0x21, 10 | 11) => done,
        // A HID output report is how games send the portal its commands.
        (0x21, 9) => portal.command(data).and(done),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn get(request_type: u8, request: u8, value: u16, index: u8) -> Option<Vec<u8>> {
        let [low, high] = value.to_le_bytes();
        control(
            &mut Portal::default(),
            [request_type, request, low, high, index, 0, 0xff, 0],
            &[],
        )
    }

    fn u16_at(bytes: &[u8], at: usize) -> usize {
        u16::from_le_bytes([bytes[at], bytes[at + 1]]).into()
    }

    fn u32_at(bytes: &[u8], at: usize) -> usize {
        u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize
    }

    #[test]
    fn the_device_is_a_portal_of_power() {
        let device = get(0x80, 6, 0x100, 0).unwrap();
        assert_eq!(device.len(), usize::from(device[0]));
        assert_eq!(u16_at(&device, 8), usize::from(VENDOR_ID));
        assert_eq!(u16_at(&device, 10), usize::from(PRODUCT_ID));
    }

    #[test]
    fn the_configuration_adds_up() {
        let configuration = get(0x80, 6, 0x200, 0).unwrap();
        assert_eq!(u16_at(&configuration, 2), configuration.len());
        let mut parts = Vec::new();
        let mut rest = &configuration[..];
        while let Some(&length) = rest.first() {
            let (part, after) = rest.split_at(length.into());
            parts.push(part);
            rest = after;
        }
        assert_eq!(parts.len(), 5);
        assert_eq!(parts[1][5], 3, "Dolphin only accepts HID interfaces");
        let report = get(0x81, 6, 0x2200, 0).unwrap();
        assert_eq!(u16_at(parts[2], 7), report.len());
        assert_eq!(get(0x81, 6, 0x2100, 0).unwrap(), parts[2]);
    }

    #[test]
    fn windows_is_told_to_use_winusb() {
        let os_string = get(0x80, 6, 0x3ee, 0).unwrap();
        assert_eq!((os_string.len(), os_string[0]), (18, 18));
        let request = os_string[16];

        let id = get(0xc0, request, 0, 4).unwrap();
        assert_eq!((id.len(), u32_at(&id, 0)), (40, 40));
        assert_eq!(&id[18..26], b"WINUSB\0\0");

        let properties = get(0xc1, request, 0, 5).unwrap();
        assert_eq!(u32_at(&properties, 0), properties.len());
        assert_eq!(u32_at(&properties, 10), properties.len() - 10);
        let name_length = u16_at(&properties, 18);
        let data_length = u32_at(&properties, 20 + name_length);
        assert_eq!(24 + name_length + data_length, properties.len());
    }

    #[test]
    fn names_and_unknown_requests() {
        let name = get(0x80, 6, 0x302, 0).unwrap();
        assert_eq!(usize::from(name[0]), name.len());
        assert_eq!(name[2..], utf16("Skylauncher Portal"));
        assert_eq!(get(0x80, 6, 0x309, 0), None);
        assert_eq!(get(0x80, 6, 0x600, 0), None);
        assert_eq!(get(0x40, 1, 0, 0), None);
        assert_eq!(get(0x00, 9, 1, 0), Some(Vec::new()));
    }
}
