//! Local time. Exports are in UTC; people remember their evenings in local time.

use chrono::{DateTime, Duration, NaiveDateTime};
use std::cell::Cell;

#[cfg(target_arch = "wasm32")]
fn offset_minutes(unix: i64) -> i32 {
    unsafe extern "C" {
        /// Minutes to add to UTC at this moment in the visitor's time zone.
        safe fn sb_tz_offset(unix: f64) -> i32;
    }
    sb_tz_offset(unix as f64)
}

#[cfg(not(target_arch = "wasm32"))]
fn offset_minutes(unix: i64) -> i32 {
    use chrono::{Local, Offset, TimeZone};
    Local.timestamp_opt(unix, 0).single().map_or(0, |t| t.offset().fix().local_minus_utc() / 60)
}

/// Unix seconds to local wall-clock time.
pub fn local(unix: i64) -> Option<NaiveDateTime> {
    // Offsets only change on quarter hours, and neighbours usually share one.
    thread_local!(static LAST: Cell<(i64, i32)> = const { Cell::new((i64::MIN, 0)) });
    let slot = unix.div_euclid(900);
    let (cached, mut off) = LAST.get();
    if cached != slot {
        off = offset_minutes(unix);
        LAST.set((slot, off));
    }
    DateTime::from_timestamp(unix, 0)?.naive_utc().checked_add_signed(Duration::minutes(off as i64))
}

#[cfg(not(target_arch = "wasm32"))]
pub fn now() -> i64 {
    macroquad::miniquad::date::now() as i64
}
