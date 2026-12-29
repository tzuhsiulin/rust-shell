//! Taskbar clock and date text. Runtime fills these from the local time zone.

/// 24-hour clock used on the taskbar.
pub fn format_taskbar_time(hour: u16, minute: u16) -> String {
    format!("{hour:02}:{minute:02}")
}

/// zh-TW short date: year/month/day with zero-padded month and day.
pub fn format_taskbar_date(year: u16, month: u16, day: u16) -> String {
    format!("{year}/{month:02}/{day:02}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_local_zh_tw_clock_and_date() {
        assert_eq!(format_taskbar_time(17, 8), "17:08");
        assert_eq!(format_taskbar_date(2026, 12, 29), "2026/12/29");
        assert_eq!(format_taskbar_time(0, 5), "00:05");
    }
}
