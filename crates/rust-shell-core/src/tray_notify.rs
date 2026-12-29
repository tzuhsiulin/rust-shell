//! Parse `Shell_NotifyIcon` `WM_COPYDATA` payloads.
//!
//! Explorer wraps `NOTIFYICONDATA` as `{ dwMagic, dwMessage, nid }`. Payloads
//! shorter than 16 bytes are dropped. Offsets follow the 64-bit layout used by
//! the Windows shell.

pub const TRAY_COPYDATA_MAGIC: u32 = 0x3475_3423;
pub const NIM_ADD: u32 = 0;
pub const NIM_MODIFY: u32 = 1;
pub const NIM_DELETE: u32 = 2;
pub const NIF_MESSAGE: u32 = 0x0000_0001;
pub const NIF_ICON: u32 = 0x0000_0002;
pub const NIF_TIP: u32 = 0x0000_0004;

const NID_OFFSET: usize = 8;
const HWND_OFFSET_64: usize = NID_OFFSET + 8;
const ID_OFFSET_64: usize = NID_OFFSET + 16;
const FLAGS_OFFSET_64: usize = NID_OFFSET + 20;
const CALLBACK_OFFSET_64: usize = NID_OFFSET + 24;
const ICON_OFFSET_64: usize = NID_OFFSET + 32;
const TIP_OFFSET_64: usize = NID_OFFSET + 40;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayNotify {
    pub message: u32,
    pub hwnd: isize,
    pub id: u32,
    pub flags: u32,
    pub callback: u32,
    pub icon: isize,
    pub tip: String,
}

pub fn parse_tray_copydata(bytes: &[u8]) -> Option<TrayNotify> {
    if bytes.len() < 16 {
        return None;
    }
    let magic = read_u32(bytes, 0)?;
    let message = read_u32(bytes, 4)?;
    if magic != TRAY_COPYDATA_MAGIC && message > NIM_DELETE {
        return None;
    }
    if message > NIM_DELETE {
        return None;
    }
    let hwnd = read_isize_64(bytes, HWND_OFFSET_64).unwrap_or(0);
    let id = read_u32(bytes, ID_OFFSET_64).unwrap_or(0);
    let flags = read_u32(bytes, FLAGS_OFFSET_64).unwrap_or(0);
    let callback = if flags & NIF_MESSAGE != 0 || bytes.len() >= CALLBACK_OFFSET_64 + 4 {
        read_u32(bytes, CALLBACK_OFFSET_64).unwrap_or(0)
    } else {
        0
    };
    let icon = if flags & NIF_ICON != 0 || bytes.len() >= ICON_OFFSET_64 + 8 {
        read_isize_64(bytes, ICON_OFFSET_64).unwrap_or(0)
    } else {
        0
    };
    let tip = if flags & NIF_TIP != 0 || bytes.len() > TIP_OFFSET_64 {
        read_utf16_z(bytes, TIP_OFFSET_64, 128)
    } else {
        String::new()
    };
    Some(TrayNotify {
        message,
        hwnd,
        id,
        flags,
        callback,
        icon,
        tip,
    })
}

fn read_u32(bytes: &[u8], offset: usize) -> Option<u32> {
    let slice = bytes.get(offset..offset + 4)?;
    Some(u32::from_le_bytes(slice.try_into().ok()?))
}

fn read_isize_64(bytes: &[u8], offset: usize) -> Option<isize> {
    let slice = bytes.get(offset..offset + 8)?;
    Some(isize::from_le_bytes(slice.try_into().ok()?))
}

fn read_utf16_z(bytes: &[u8], offset: usize, max_chars: usize) -> String {
    let mut units = Vec::new();
    for index in 0..max_chars {
        let start = offset + index * 2;
        let Some(pair) = bytes.get(start..start + 2) else {
            break;
        };
        let unit = u16::from_le_bytes([pair[0], pair[1]]);
        if unit == 0 {
            break;
        }
        units.push(unit);
    }
    String::from_utf16_lossy(&units)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_payload() -> Vec<u8> {
        let mut bytes = vec![0u8; 80];
        bytes[0..4].copy_from_slice(&TRAY_COPYDATA_MAGIC.to_le_bytes());
        bytes[4..8].copy_from_slice(&NIM_ADD.to_le_bytes());
        bytes[8..12].copy_from_slice(&956u32.to_le_bytes());
        bytes[HWND_OFFSET_64..HWND_OFFSET_64 + 8].copy_from_slice(&0x1234isize.to_le_bytes());
        bytes[ID_OFFSET_64..ID_OFFSET_64 + 4].copy_from_slice(&7u32.to_le_bytes());
        bytes[FLAGS_OFFSET_64..FLAGS_OFFSET_64 + 4]
            .copy_from_slice(&(NIF_MESSAGE | NIF_ICON | NIF_TIP).to_le_bytes());
        bytes[CALLBACK_OFFSET_64..CALLBACK_OFFSET_64 + 4].copy_from_slice(&0x8001u32.to_le_bytes());
        bytes[ICON_OFFSET_64..ICON_OFFSET_64 + 8].copy_from_slice(&0x55isize.to_le_bytes());
        let tip: Vec<u16> = "Volume".encode_utf16().chain(std::iter::once(0)).collect();
        for (index, unit) in tip.iter().enumerate() {
            let start = TIP_OFFSET_64 + index * 2;
            bytes[start..start + 2].copy_from_slice(&unit.to_le_bytes());
        }
        bytes
    }

    #[test]
    fn short_payloads_are_dropped() {
        assert!(parse_tray_copydata(&[0; 15]).is_none());
    }

    #[test]
    fn parses_hwnd_callback_icon_and_tip() {
        let parsed = parse_tray_copydata(&sample_payload()).expect("payload");
        assert_eq!(parsed.message, NIM_ADD);
        assert_eq!(parsed.hwnd, 0x1234);
        assert_eq!(parsed.id, 7);
        assert_eq!(parsed.callback, 0x8001);
        assert_eq!(parsed.icon, 0x55);
        assert_eq!(parsed.tip, "Volume");
    }
}
