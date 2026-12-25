//! The opaque catch- and log-stream handles and their receive functions.

use std::time::Duration;

use crate::convert::{catch_filter_from_c, clock_domain_from_c, input_event_to_c, usage_to_c};
use crate::ctypes::*;
use crate::device::MediusDevice;
use crate::error::{MediusStatus, clear_error, fail, guard, guard_status, record};

/// A live CATCH event stream; create with `medius_device_catch_events`, free with `medius_event_stream_free`.
pub struct MediusEventStream {
    pub(crate) inner: medius::EventStream,
}

/// An opaque LOG stream; create with `medius_device_logs`, free with `medius_log_stream_free`.
pub struct MediusLogStream {
    pub(crate) inner: medius::LogStream,
}

/// Subscribe to the catch stream for `filters[0..n]` (built with the `medius_catch_filter_*` helpers), writing the handle to `*out`.
///
/// A stream starts with the box's state (the starting state): a held-usage snapshot for each class it
/// watches, its `direction` `MEDIUS_DIRECTION_BOTH`, and the current sticks, triggers, fingers and outputs
/// it watches, whatever direction the filters name. An output the game hasn't set gives nothing. For a class another stream already watches, the
/// state is the class's last event, with that event's stamp. The state comes again after a reconnect or a
/// session release, because the stream misses what changes during one.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_catch_events(
    dev: *mut MediusDevice,
    filters: *const MediusCatchFilter,
    n: usize,
    out: *mut *mut MediusEventStream,
) -> MediusStatus {
    guard_status(|| {
        if dev.is_null() || out.is_null() {
            return fail(MediusStatus::ErrInvalidArg, "null pointer");
        }
        // An empty list may come with a null pointer; it still gets `ErrEmptySubscription`.
        if n == 0 {
            return record(&medius::Error::EmptySubscription);
        }
        if filters.is_null() {
            return fail(MediusStatus::ErrInvalidArg, "null pointer");
        }
        let slice = unsafe { std::slice::from_raw_parts(filters, n) };
        // Refuse the whole call: dropping the offender would narrow the subscription with no
        // signal, which reads as the box producing no events.
        let mut parsed = Vec::with_capacity(n);
        for f in slice {
            match catch_filter_from_c(*f) {
                Some(f) => parsed.push(f),
                None => {
                    return fail(
                        MediusStatus::ErrInvalidArg,
                        "catch filter names no known class or direction",
                    );
                }
            }
        }
        let d = unsafe { &(*dev).inner };
        match d.catch_events(parsed) {
            Ok(stream) => {
                unsafe { *out = Box::into_raw(Box::new(MediusEventStream { inner: stream })) };
                clear_error();
                MediusStatus::Ok
            }
            Err(e) => record(&e),
        }
    })
}

/// Clone an event-stream handle onto the same subscription (shared queue); null in returns null out.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_event_stream_clone(
    stream: *const MediusEventStream,
) -> *mut MediusEventStream {
    guard(std::ptr::null_mut(), || {
        if stream.is_null() {
            return std::ptr::null_mut();
        }
        Box::into_raw(Box::new(MediusEventStream {
            inner: unsafe { (*stream).inner.clone() },
        }))
    })
}

/// Free an event-stream handle. Null is a no-op.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_event_stream_free(stream: *mut MediusEventStream) {
    guard((), || {
        if !stream.is_null() {
            drop(unsafe { Box::from_raw(stream) });
        }
    });
}

/// End the subscription for this handle and every clone of it. Every blocked receive returns at
/// once, as does every later one; queued events are dropped. Free the handle once no thread is
/// using it. Null is a no-op.
///
/// # Safety
/// `stream` must be a live handle from `medius_device_catch_events` or a clone, or null. Other
/// threads may be receiving on it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_event_stream_close(stream: *mut MediusEventStream) {
    guard((), || {
        if !stream.is_null() {
            unsafe { (*stream).inner.close() };
        }
    });
}

/// Block until the next event, writing it to `*out`; `MEDIUS_STATUS_ERR_DISCONNECTED` on close.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_event_stream_recv(
    stream: *mut MediusEventStream,
    out: *mut MediusCatchEvent,
) -> MediusStatus {
    guard_status(|| {
        if stream.is_null() || out.is_null() {
            return fail(MediusStatus::ErrInvalidArg, "null pointer");
        }
        let s = unsafe { &(*stream).inner };
        match s.recv() {
            Ok(ev) => {
                unsafe { *out = ev.into() };
                clear_error();
                MediusStatus::Ok
            }
            Err(e) => record(&e),
        }
    })
}

/// The next buffered event, written to `*out`; returns false if none is queued (never blocks).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_event_stream_try_recv(
    stream: *mut MediusEventStream,
    out: *mut MediusCatchEvent,
) -> bool {
    guard(false, || {
        if stream.is_null() || out.is_null() {
            return false;
        }
        let s = unsafe { &(*stream).inner };
        match s.try_recv() {
            Some(ev) => {
                unsafe { *out = ev.into() };
                true
            }
            None => false,
        }
    })
}

/// Block up to `timeout_ms` for the next event, written to `*out`; returns false on timeout or close.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_event_stream_recv_timeout(
    stream: *mut MediusEventStream,
    timeout_ms: u64,
    out: *mut MediusCatchEvent,
) -> bool {
    guard(false, || {
        if stream.is_null() || out.is_null() {
            return false;
        }
        let s = unsafe { &(*stream).inner };
        match s.recv_timeout(Duration::from_millis(timeout_ms)) {
            Some(ev) => {
                unsafe { *out = ev.into() };
                true
            }
            None => false,
        }
    })
}

/// Events this stream dropped because the consumer fell behind (host-side back-pressure).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_event_stream_dropped(stream: *mut MediusEventStream) -> u64 {
    guard(0, || {
        if stream.is_null() {
            return 0;
        }
        unsafe { (*stream).inner.dropped() }
    })
}

fn fail_bool(message: &str) -> bool {
    fail(MediusStatus::ErrInvalidArg, message);
    false
}

// The caller's clock and ours share no origin: feed the arrival in on our scale and shift the
// result back onto theirs.
unsafe fn timeline_observe(
    t: *mut MediusTimeline,
    ts_us: u32,
    clock: u8,
    now_ns: u64,
    out: *mut MediusStamped,
) -> bool {
    let Some(clock) = clock_domain_from_c(clock) else {
        return fail_bool("event names no known clock domain");
    };
    let tl = unsafe { &mut *t };
    let base = tl.origin;
    let Some(arrival) = base.checked_add(Duration::from_nanos(now_ns)) else {
        return fail_bool("now_ns is too large to be a monotonic reading");
    };
    let st = tl.inner.observe_stamp(ts_us, clock, arrival);
    let host_ns = st
        .host
        .saturating_duration_since(base)
        .as_nanos()
        .min(u64::MAX as u128) as u64;
    unsafe {
        *out = MediusStamped {
            host_ns,
            box_us: st.box_us,
            excess_ns: st.excess.as_nanos().min(u64::MAX as u128) as u64,
        }
    };
    true
}

/// A live decoded-input stream; create with `medius_device_input_events`, free with
/// `medius_input_stream_free`. Not clonable: it holds the per-class held sets it diffs.
pub struct MediusInputStream {
    pub(crate) inner: medius::InputStream,
}

/// Subscribe to decoded input edges for `filters[0..n]`, writing the handle to `*out`. What is held when the
/// stream starts gives no press: a receive adds it to `medius_input_stream_held`, and its release is an
/// event. A usage that went down or came up while the link was dropped gives one event once the link is back.
///
/// Every filter must name an input class and cover both edges of a usage or both signs of an axis; build them
/// with `medius_catch_filter_watch*` or `medius_catch_filter_all_input`. A traffic class, a keyboard's
/// lights, what the game sends a controller, the everything filter, or a filter narrowed to one edge or sign
/// is refused.
///
/// # Safety
/// `filters` must point to `n` readable `MediusCatchFilter`; `dev` and `out` must be non-null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_input_events(
    dev: *mut MediusDevice,
    filters: *const MediusCatchFilter,
    n: usize,
    out: *mut *mut MediusInputStream,
) -> MediusStatus {
    guard_status(|| {
        if dev.is_null() || out.is_null() {
            return fail(MediusStatus::ErrInvalidArg, "null pointer");
        }
        // An empty list may come with a null pointer; it still gets `ErrEmptySubscription`.
        if n == 0 {
            return record(&medius::Error::EmptySubscription);
        }
        if filters.is_null() {
            return fail(MediusStatus::ErrInvalidArg, "null pointer");
        }
        let slice = unsafe { std::slice::from_raw_parts(filters, n) };
        let mut parsed = Vec::with_capacity(n);
        for f in slice {
            match catch_filter_from_c(*f) {
                Some(f) => parsed.push(f),
                None => {
                    return fail(
                        MediusStatus::ErrInvalidArg,
                        "catch filter names no known class or direction",
                    );
                }
            }
        }
        let d = unsafe { &(*dev).inner };
        match d.input_events(parsed) {
            Ok(stream) => {
                unsafe { *out = Box::into_raw(Box::new(MediusInputStream { inner: stream })) };
                clear_error();
                MediusStatus::Ok
            }
            Err(e) => record(&e),
        }
    })
}

/// Free an input-stream handle. Null is a no-op.
///
/// # Safety
/// `stream` must come from `medius_device_input_events` and not be used afterwards.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_input_stream_free(stream: *mut MediusInputStream) {
    guard((), || {
        if !stream.is_null() {
            drop(unsafe { Box::from_raw(stream) });
        }
    });
}

/// End the subscription. Every blocked receive returns at once, as does every later one; queued
/// events are dropped. Free the handle once no thread is using it. Null is a no-op.
///
/// # Safety
/// `stream` must be a live handle from `medius_device_input_events`, or null. Other threads may be
/// receiving on it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_input_stream_close(stream: *mut MediusInputStream) {
    guard((), || {
        if !stream.is_null() {
            unsafe { (*stream).inner.close() };
        }
    });
}

/// Block until the next input event, writing it to `*out`; `MEDIUS_STATUS_ERR_DISCONNECTED` on close.
///
/// # Safety
/// `stream` and `out` must be non-null and valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_input_stream_recv(
    stream: *mut MediusInputStream,
    out: *mut MediusInputEvent,
) -> MediusStatus {
    guard_status(|| {
        if stream.is_null() || out.is_null() {
            return fail(MediusStatus::ErrInvalidArg, "null pointer");
        }
        let s = unsafe { &(*stream).inner };
        match s.recv() {
            Ok(ev) => {
                unsafe { *out = input_event_to_c(ev) };
                clear_error();
                MediusStatus::Ok
            }
            Err(e) => record(&e),
        }
    })
}

/// The next decoded event, written to `*out`; returns false if none is queued or another thread is
/// receiving (never blocks).
///
/// # Safety
/// `stream` and `out` must be non-null and valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_input_stream_try_recv(
    stream: *mut MediusInputStream,
    out: *mut MediusInputEvent,
) -> bool {
    guard(false, || {
        if stream.is_null() || out.is_null() {
            return false;
        }
        let s = unsafe { &(*stream).inner };
        match s.try_recv() {
            Some(ev) => {
                unsafe { *out = input_event_to_c(ev) };
                true
            }
            None => false,
        }
    })
}

/// Block up to `timeout_ms` for the next input event; returns false on timeout or close.
///
/// # Safety
/// `stream` and `out` must be non-null and valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_input_stream_recv_timeout(
    stream: *mut MediusInputStream,
    timeout_ms: u64,
    out: *mut MediusInputEvent,
) -> bool {
    guard(false, || {
        if stream.is_null() || out.is_null() {
            return false;
        }
        let s = unsafe { &(*stream).inner };
        match s.recv_timeout(Duration::from_millis(timeout_ms)) {
            Some(ev) => {
                unsafe { *out = input_event_to_c(ev) };
                true
            }
            None => false,
        }
    })
}

/// Events the underlying subscription dropped because the consumer fell behind.
///
/// # Safety
/// `stream` must be a live handle, or null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_input_stream_dropped(stream: *mut MediusInputStream) -> u64 {
    guard(0, || {
        if stream.is_null() {
            return 0;
        }
        unsafe { (*stream).inner.dropped() }
    })
}

/// Write the usages of `class` this stream holds to `out[0..cap]` and return how many are held; if
/// more than `cap`, only `cap` were written. `class` takes a `MEDIUS_CLASS_*` constant; any other
/// value reads as 0.
///
/// # Safety
/// `out` must point to space for `cap` `MediusUsage`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_input_stream_held(
    stream: *mut MediusInputStream,
    class: u8,
    out: *mut MediusUsage,
    cap: usize,
) -> usize {
    guard(0, || {
        let Some(class) = medius::Class::from_u8(class) else {
            return 0;
        };
        if stream.is_null() {
            return 0;
        }
        let held = unsafe { (*stream).inner.held(class) };
        if !out.is_null() {
            for (i, u) in held.iter().take(cap).enumerate() {
                unsafe { *out.add(i) = usage_to_c(*u) };
            }
        }
        held.len()
    })
}

/// A host-side clock mapping; create with `medius_timeline_new`, free with `medius_timeline_free`.
///
/// A catch stamp is microseconds on a chip that booted before this process: it wraps every ~71.6
/// minutes and is unrelated to any clock here. Feed every event in as it arrives, in order, with
/// the caller's monotonic `now_ns`.
pub struct MediusTimeline {
    inner: medius::Timeline,
    origin: std::time::Instant,
}

/// A fresh timeline. Free with `medius_timeline_free`.
#[unsafe(no_mangle)]
pub extern "C" fn medius_timeline_new() -> *mut MediusTimeline {
    guard(std::ptr::null_mut(), || {
        Box::into_raw(Box::new(MediusTimeline {
            inner: medius::Timeline::new(),
            origin: std::time::Instant::now(),
        }))
    })
}

/// Free a timeline. Null is a no-op.
///
/// # Safety
/// `t` must come from `medius_timeline_new` and not be used afterwards.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_timeline_free(t: *mut MediusTimeline) {
    guard((), || {
        if !t.is_null() {
            drop(unsafe { Box::from_raw(t) });
        }
    });
}

/// Place `ev` on the caller's clock, writing the result to `*out`; returns false on a null argument.
///
/// `now_ns` is the caller's monotonic reading when the event arrived, in nanoseconds from any fixed
/// origin; `MediusStamped::host_ns` comes back on that scale.
///
/// # Safety
/// `t`, `ev` and `out` must be non-null and valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_timeline_observe(
    t: *mut MediusTimeline,
    ev: *const MediusCatchEvent,
    now_ns: u64,
    out: *mut MediusStamped,
) -> bool {
    guard(false, || {
        if t.is_null() || ev.is_null() || out.is_null() {
            return false;
        }
        // Read `clock` as a byte: materialising a `MediusClockDomain` from caller-filled memory is
        // undefined before the check below runs.
        let ts_us = unsafe { (*ev).ts_us };
        let clock = unsafe { *(&raw const (*ev).clock).cast::<u8>() };
        unsafe { timeline_observe(t, ts_us, clock, now_ns, out) }
    })
}

/// Place a decoded input event on the caller's clock: `medius_timeline_observe` for input streams.
/// Both share one timeline, so events from both streams order together.
///
/// # Safety
/// `t`, `ev` and `out` must be non-null and valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_timeline_observe_input(
    t: *mut MediusTimeline,
    ev: *const MediusInputEvent,
    now_ns: u64,
    out: *mut MediusStamped,
) -> bool {
    guard(false, || {
        if t.is_null() || ev.is_null() || out.is_null() {
            return false;
        }
        let ts_us = unsafe { (*ev).ts_us };
        let clock = unsafe { *(&raw const (*ev).clock).cast::<u8>() };
        unsafe { timeline_observe(t, ts_us, clock, now_ns, out) }
    })
}

/// Forget one domain's rollover count and measured floor, for a chip that rebooted. `domain` takes a
/// `MEDIUS_CLOCK_DOMAIN_*` constant; any other value is a no-op.
///
/// # Safety
/// `t` must be a live handle, or null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_timeline_reset(t: *mut MediusTimeline, domain: u8) {
    guard((), || {
        if let (false, Some(domain)) = (t.is_null(), clock_domain_from_c(domain)) {
            unsafe { (*t).inner.reset(domain) };
        }
    });
}

/// Events observed for a domain. The floor is a minimum over these: a handful is a loose estimate.
/// `domain` takes a `MEDIUS_CLOCK_DOMAIN_*` constant; any other value reads as 0.
///
/// # Safety
/// `t` must be a live handle, or null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_timeline_samples(t: *mut MediusTimeline, domain: u8) -> u64 {
    guard(0, || {
        let Some(domain) = clock_domain_from_c(domain) else {
            return 0;
        };
        if t.is_null() {
            return 0;
        }
        unsafe { (*t).inner.samples(domain) }
    })
}

/// Whether this stream is still open, a dropped link included.
///
/// `medius_event_stream_recv_timeout` and `_try_recv` return `false` both for "nothing yet" and for
/// "nothing ever again"; this tells them apart.
///
/// # Safety
/// `stream` must be a live handle, or null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_event_stream_is_connected(stream: *mut MediusEventStream) -> bool {
    guard(false, || {
        if stream.is_null() {
            return false;
        }
        unsafe { (*stream).inner.is_connected() }
    })
}

/// Whether this input stream is still open. See `medius_event_stream_is_connected`.
///
/// # Safety
/// `stream` must be a live handle, or null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_input_stream_is_connected(stream: *mut MediusInputStream) -> bool {
    guard(false, || {
        if stream.is_null() {
            return false;
        }
        unsafe { (*stream).inner.is_connected() }
    })
}

/// Open the device LOG stream, writing the handle to `*out`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_logs(
    dev: *mut MediusDevice,
    out: *mut *mut MediusLogStream,
) -> MediusStatus {
    guard_status(|| {
        if dev.is_null() || out.is_null() {
            return fail(MediusStatus::ErrInvalidArg, "null pointer");
        }
        let d = unsafe { &(*dev).inner };
        let stream = d.logs();
        unsafe { *out = Box::into_raw(Box::new(MediusLogStream { inner: stream })) };
        clear_error();
        MediusStatus::Ok
    })
}

/// Clone a log-stream handle: another handle to the same LOG channel. Null in -> null out.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_log_stream_clone(
    stream: *const MediusLogStream,
) -> *mut MediusLogStream {
    guard(std::ptr::null_mut(), || {
        if stream.is_null() {
            return std::ptr::null_mut();
        }
        Box::into_raw(Box::new(MediusLogStream {
            inner: unsafe { (*stream).inner.clone() },
        }))
    })
}

/// Free a log-stream handle. Null is a no-op.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_log_stream_free(stream: *mut MediusLogStream) {
    guard((), || {
        if !stream.is_null() {
            drop(unsafe { Box::from_raw(stream) });
        }
    });
}

/// End this LOG stream and every clone of it. Every blocked receive returns at once, as does every
/// later one. Other LOG streams keep reading. Free the handle once no thread is using it. Null is a
/// no-op.
///
/// # Safety
/// `stream` must be a live handle from `medius_device_logs` or a clone, or null. Other threads may
/// be receiving on it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_log_stream_close(stream: *mut MediusLogStream) {
    guard((), || {
        if !stream.is_null() {
            unsafe { (*stream).inner.close() };
        }
    });
}

/// Block until the next LOG line, writing it to `*out`; `MEDIUS_STATUS_ERR_DISCONNECTED` on close.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_log_stream_recv(
    stream: *mut MediusLogStream,
    out: *mut MediusLogLine,
) -> MediusStatus {
    guard_status(|| {
        if stream.is_null() || out.is_null() {
            return fail(MediusStatus::ErrInvalidArg, "null pointer");
        }
        let s = unsafe { &(*stream).inner };
        match s.recv() {
            Ok(line) => {
                unsafe { *out = (&line).into() };
                clear_error();
                MediusStatus::Ok
            }
            Err(e) => record(&e),
        }
    })
}

/// The next buffered LOG line, written to `*out`; returns false if none is queued (never blocks).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_log_stream_try_recv(
    stream: *mut MediusLogStream,
    out: *mut MediusLogLine,
) -> bool {
    guard(false, || {
        if stream.is_null() || out.is_null() {
            return false;
        }
        let s = unsafe { &(*stream).inner };
        match s.try_recv() {
            Some(line) => {
                unsafe { *out = (&line).into() };
                true
            }
            None => false,
        }
    })
}

/// Whether this LOG stream is still open. See `medius_event_stream_is_connected`.
///
/// # Safety
/// `stream` must be a live handle, or null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_log_stream_is_connected(stream: *mut MediusLogStream) -> bool {
    guard(false, || {
        if stream.is_null() {
            return false;
        }
        unsafe { (*stream).inner.is_connected() }
    })
}

/// Block up to `timeout_ms` for the next LOG line, written to `*out`; false on timeout or close.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_log_stream_recv_timeout(
    stream: *mut MediusLogStream,
    timeout_ms: u64,
    out: *mut MediusLogLine,
) -> bool {
    guard(false, || {
        if stream.is_null() || out.is_null() {
            return false;
        }
        let s = unsafe { &(*stream).inner };
        match s.recv_timeout(Duration::from_millis(timeout_ms)) {
            Some(line) => {
                unsafe { *out = (&line).into() };
                true
            }
            None => false,
        }
    })
}
