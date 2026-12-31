//! The time where the user is, which the standard library doesn't know.

use crate::presence::Now;

/// The number of a date's day, counted from 1970-01-01. Counted from the date, not from the seconds: the clock of a
/// place jumps twice a year.
fn days(year: i64, month: u32, day: u32) -> i64 {
    // Years that begin in March have the leap day at their end.
    let year = if month <= 2 { year - 1 } else { year };
    let month = i64::from((month + 9) % 12);
    let before_year = year * 365 + year.div_euclid(4) - year.div_euclid(100) + year.div_euclid(400);
    before_year + (153 * month + 2) / 5 + i64::from(day) - 1 - 719_468
}

#[cfg(windows)]
#[allow(dead_code)]
pub fn now() -> Now {
    let mut t = windows_sys::Win32::Foundation::SYSTEMTIME::default();
    // SAFETY: it only writes into the structure it is given.
    unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t) };
    let (month, day) = (u32::from(t.wMonth), u32::from(t.wDay));
    Now { month, day, hour: u32::from(t.wHour), days: days(i64::from(t.wYear), month, day) }
}

#[cfg(unix)]
#[allow(dead_code)]
pub fn now() -> Now {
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
    let (month, day) = (t.mon as u32 + 1, t.mday as u32);
    Now { month, day, hour: t.hour as u32, days: days(i64::from(t.year) + 1900, month, day) }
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
    }
}
