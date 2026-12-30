#[repr(C)]
struct SystemPowerStatus {
    ac_line: u8,
    battery_flag: u8,
    battery_percent: u8,
    reserved: u8,
    battery_life: u32,
    battery_full_life: u32,
}

#[link(name = "kernel32")]
extern "system" {
    fn GetSystemPowerStatus(status: *mut SystemPowerStatus) -> i32;
}

pub fn battery_level() -> f32 {
    let mut status = SystemPowerStatus {
        ac_line: 0,
        battery_flag: 0,
        battery_percent: 255,
        reserved: 0,
        battery_life: 0,
        battery_full_life: 0,
    };
    let ok = unsafe { GetSystemPowerStatus(&mut status) };
    if ok == 0 {
        return 1.0;
    }
    rust_shell_core::battery_fill_ratio(status.battery_percent)
}
