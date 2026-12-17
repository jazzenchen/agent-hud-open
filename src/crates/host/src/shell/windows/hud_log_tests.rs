use super::*;
use chrono::TimeZone;

#[test]
fn a_line_is_the_time_the_event_and_its_details_on_one_line() {
    let time = chrono::Utc.with_ymd_and_hms(2026, 12, 17, 8, 5, 9).unwrap();
    assert_eq!(
        line(time, "suspend", ""),
        "2026-12-17T08:05:09.000Z suspend\n"
    );
    assert_eq!(
        line(time, "webview-process-failed", "kind=gpu\r\nprocess=\"x\""),
        "2026-12-17T08:05:09.000Z webview-process-failed kind=gpu  process=\"x\"\n"
    );
}

#[test]
fn a_full_log_moves_aside_and_a_new_one_starts() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join(FILE);
    let earlier = temp.path().join("hud-windows.1.log");
    append(&path, "one\n", 10).unwrap();
    append(&path, "two\n", 10).unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), "one\ntwo\n");
    assert!(!earlier.exists());
    append(&path, "three\n", 10).unwrap();
    assert_eq!(fs::read_to_string(&earlier).unwrap(), "one\ntwo\n");
    assert_eq!(fs::read_to_string(&path).unwrap(), "three\n");
    append(&path, "four\n", 10).unwrap();
    assert_eq!(fs::read_to_string(&earlier).unwrap(), "three\n");
    assert_eq!(fs::read_to_string(&path).unwrap(), "four\n");
}

#[test]
fn screens_are_named_as_windows_names_them_without_its_prefix() {
    assert_eq!(screen_name(r"\\.\DISPLAY12"), "display12");
    assert_eq!(screen_name("monitor"), "monitor");
}

#[test]
fn display_sleep_and_power_messages_make_their_events() {
    let none = LPARAM(0);
    let changed = unsafe {
        describe(
            WM_DISPLAYCHANGE,
            WPARAM(32),
            LPARAM(((1080 << 16) | 1920) as isize),
        )
    };
    assert_eq!(
        changed,
        Some(("display-change", "resolution=1920x1080 bits=32".into()))
    );
    let suspend = unsafe { describe(WM_POWERBROADCAST, WPARAM(PBT_APMSUSPEND as usize), none) };
    assert_eq!(suspend, Some(("suspend", String::new())));
    let resume = WPARAM(PBT_APMRESUMEAUTOMATIC as usize);
    assert_eq!(
        unsafe { describe(WM_POWERBROADCAST, resume, none) },
        Some(("resume", "automatic".into()))
    );
    assert_eq!(
        unsafe { describe(WM_POWERBROADCAST, WPARAM(10), none) },
        None
    );
    assert_eq!(unsafe { describe(0x0010, WPARAM(0), none) }, None);
}

/// A POWERBROADCAST_SETTING with four bytes of data, as Windows sends it.
#[repr(C)]
struct Setting {
    head: POWERBROADCAST_SETTING,
    rest: [u8; 3],
}

fn power_change(guid: windows::core::GUID, value: u32) -> Option<(&'static str, String)> {
    let mut setting = Setting {
        head: POWERBROADCAST_SETTING {
            PowerSetting: guid,
            DataLength: 4,
            Data: [0],
        },
        rest: [0; 3],
    };
    unsafe {
        std::ptr::write_unaligned(setting.head.Data.as_mut_ptr().cast::<u32>(), value);
        describe(
            WM_POWERBROADCAST,
            WPARAM(PBT_POWERSETTINGCHANGE as usize),
            LPARAM(&setting as *const Setting as isize),
        )
    }
}

#[test]
fn the_display_state_and_the_power_source_are_named() {
    assert_eq!(
        power_change(GUID_CONSOLE_DISPLAY_STATE, 0),
        Some(("display-state", "off".into()))
    );
    assert_eq!(
        power_change(GUID_CONSOLE_DISPLAY_STATE, 2),
        Some(("display-state", "dimmed".into()))
    );
    assert_eq!(
        power_change(GUID_ACDC_POWER_SOURCE, 1),
        Some(("power-source", "battery".into()))
    );
    assert_eq!(
        power_change(GUID_ACDC_POWER_SOURCE, 7),
        Some(("power-source", "7".into()))
    );
    assert_eq!(power_change(windows::core::GUID::zeroed(), 1), None);
}
