//! The time where the user is, which the standard library doesn't know.

use crate::presence::Now;

/// The number of a date's day, counted from 1970-01-01. Counted from the date, not from the seconds: the clock of a
/// place jumps twice a year.
pub fn days(year: i64, month: u32, day: u32) -> i64 {
    // Years that begin in March have the leap day at their end.
    let year = if month <= 2 { year - 1 } else { year };
    let month = i64::from((month + 9) % 12);
    let before_year = year * 365 + year.div_euclid(4) - year.div_euclid(100) + year.div_euclid(400);
    before_year + (153 * month + 2) / 5 + i64::from(day) - 1 - 719_468
}

pub fn now() -> Now {
    let [year, month, day, hour, _] = read();
    Now { month, day, hour, days: days(i64::from(year), month, day) }
}

/// The date and time as people read it: "2027-01-31 18:05".
pub fn stamp() -> String {
    let [year, month, day, hour, minute] = read();
    format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}")
}

/// Year, month, day, hour and minute.
#[cfg(windows)]
fn read() -> [u32; 5] {
    let mut t = windows_sys::Win32::Foundation::SYSTEMTIME::default();
    // SAFETY: it only writes into the structure it is given.
    unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t) };
    [t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute].map(u32::from)
}

#[cfg(unix)]
fn read() -> [u32; 5] {
    use std::ffi::{c_char, c_int, c_long};

    /// `struct tm`, laid out alike in macOS and Linux.
    #[repr(C)]
    struct Tm {
        sec: c_int,
        min: c_int,
        hour: c_int,
        mday: c_int,
        mon: c_int,
        year: c_int,
        wday: c_int,
        yday: c_int,
        isdst: c_int,
        gmtoff: c_long,
        zone: *const c_char,
    }

    unsafe extern "C" {
        // `time_t` is a `long` on every system the app is built for.
        fn localtime_r(time: *const c_long, result: *mut Tm) -> *mut Tm;
    }

    let time = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as c_long);
    // SAFETY: all of `Tm` may be zero, and `localtime_r` only writes into it.
    let mut t: Tm = unsafe { std::mem::zeroed() };
    unsafe { localtime_r(&time, &mut t) };
    [t.year + 1900, t.mon + 1, t.mday, t.hour, t.min].map(|n| n as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_days_across_months_and_years() {
        assert_eq!(days(1970, 1, 1), 0);
        assert_eq!(days(2000, 3, 1), 11_017);
        assert_eq!(days(2027, 1, 1) - days(2026, 12, 31), 1);
        assert_eq!(days(2028, 3, 1) - days(2028, 2, 28), 2);
    }

    #[test]
    fn knows_the_time() {
        let t = now();
        assert!((1..=12).contains(&t.month) && (1..=31).contains(&t.day) && t.hour < 24 && t.days > 20_000, "{t:?}");
        let s = stamp();
        assert!(s.len() == 16 && s.starts_with("20") && &s[10..11] == " " && &s[13..14] == ":", "{s}");
    }
}
