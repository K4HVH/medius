//! The opaque `MediusDevice` handle and every command, query, and lifecycle function.

use std::ffi::CStr;
use std::os::raw::{c_char, c_void};
use std::time::Duration;

use medius::Device;
use medius::{MoveTiming, PendingMotion, UpdateProgress, UpdateTarget};

use crate::convert::{
    action_from_c, blanket_from_c, clip_triggers_to_c, emit_pace_from_c, input_to_medius,
    led_mode_from_c, led_target_from_c, lock_target_to_medius, motion_from_c, move_timing_from_c,
    opt_slice, output_target_from_c, output_value_from_c, patch_from_c, pending_motion_from_c,
    reboot_target_from_c, rewrite_rule_from_c, setup_from_c, transform_from_c,
};
use crate::ctypes::*;
use crate::error::{MediusStatus, clear_error, fail, guard, guard_status, record, status_of};
use crate::helpers::{
    medius_motion_accel, medius_motion_finger, medius_motion_gyro, medius_motion_stick,
    medius_motion_trigger,
};

/// An open connection to one medius box; create with `medius_device_open`/`_find` and free with `medius_device_free`.
pub struct MediusDevice {
    pub(crate) inner: Device,
}

impl MediusDevice {
    pub(crate) fn boxed(inner: Device) -> *mut MediusDevice {
        Box::into_raw(Box::new(MediusDevice { inner }))
    }

    /// Wrap a `Device` that is already open in a C handle, for a Rust library that exports a C API
    /// built on this one. Pass `device.clone()` to keep using it from Rust: both share the
    /// connection. Free the handle with `medius_device_free`.
    #[must_use = "the handle owns the connection until medius_device_free"]
    pub fn into_raw(device: Device) -> *mut MediusDevice {
        Self::boxed(device)
    }
}

fn with_device(
    dev: *mut MediusDevice,
    f: impl FnOnce(&Device) -> Result<(), medius::Error>,
) -> MediusStatus {
    guard_status(|| {
        if dev.is_null() {
            return fail(MediusStatus::ErrInvalidArg, "null device handle");
        }
        let d = unsafe { &(*dev).inner };
        status_of(f(d))
    })
}

fn query<T, M: From<T>>(
    dev: *mut MediusDevice,
    out: *mut M,
    f: impl FnOnce(&Device) -> Result<T, medius::Error>,
) -> MediusStatus {
    guard_status(|| {
        if dev.is_null() || out.is_null() {
            return fail(MediusStatus::ErrInvalidArg, "null pointer");
        }
        let d = unsafe { &(*dev).inner };
        match f(d) {
            Ok(v) => {
                unsafe { *out = M::from(v) };
                clear_error();
                MediusStatus::Ok
            }
            Err(e) => record(&e),
        }
    })
}

/// Open the box at serial `path` (NUL-terminated UTF-8), handshake, and write the owned handle to `*out`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_open(
    path: *const c_char,
    out: *mut *mut MediusDevice,
) -> MediusStatus {
    guard_status(|| {
        if path.is_null() || out.is_null() {
            return fail(MediusStatus::ErrInvalidArg, "null pointer");
        }
        let Ok(s) = (unsafe { CStr::from_ptr(path) }).to_str() else {
            return fail(MediusStatus::ErrInvalidArg, "path is not valid UTF-8");
        };
        match Device::open(s) {
            Ok(dev) => {
                unsafe { *out = MediusDevice::boxed(dev) };
                clear_error();
                MediusStatus::Ok
            }
            Err(e) => record(&e),
        }
    })
}

/// Open the box at serial `path` to update it, on any control protocol from 5 on.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_open_for_update(
    path: *const c_char,
    out: *mut *mut MediusDevice,
) -> MediusStatus {
    guard_status(|| {
        if path.is_null() || out.is_null() {
            return fail(MediusStatus::ErrInvalidArg, "null pointer");
        }
        let Ok(s) = (unsafe { CStr::from_ptr(path) }).to_str() else {
            return fail(MediusStatus::ErrInvalidArg, "path is not valid UTF-8");
        };
        match Device::open_for_update(s) {
            Ok(dev) => {
                unsafe { *out = MediusDevice::boxed(dev) };
                clear_error();
                MediusStatus::Ok
            }
            Err(e) => record(&e),
        }
    })
}

/// Whether this handle reaches only the update path; false for a null handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_is_update_only(dev: *const MediusDevice) -> bool {
    guard(false, || {
        if dev.is_null() {
            return false;
        }
        unsafe { &(*dev).inner }.is_update_only()
    })
}

/// Discover the first medius box by USB id, open it, handshake, and write the handle to `*out`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_find(out: *mut *mut MediusDevice) -> MediusStatus {
    guard_status(|| {
        if out.is_null() {
            return fail(MediusStatus::ErrInvalidArg, "null pointer");
        }
        match Device::find() {
            Ok(dev) => {
                unsafe { *out = MediusDevice::boxed(dev) };
                clear_error();
                MediusStatus::Ok
            }
            Err(e) => record(&e),
        }
    })
}

/// Clone a handle to the same reference-counted connection; free each clone.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_clone(dev: *const MediusDevice) -> *mut MediusDevice {
    guard(std::ptr::null_mut(), || {
        if dev.is_null() {
            return std::ptr::null_mut();
        }
        MediusDevice::boxed(unsafe { (*dev).inner.clone() })
    })
}

/// Free a device handle (null is a no-op). Freeing the last clone joins the background threads.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_free(dev: *mut MediusDevice) {
    guard((), || {
        if !dev.is_null() {
            drop(unsafe { Box::from_raw(dev) });
        }
    });
}

/// Enumerate medius serial ports into `out` (up to `cap`); writes the total to `*out_total` and returns the number written.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_find_ports(
    out: *mut MediusPortInfo,
    cap: usize,
    out_total: *mut usize,
) -> usize {
    guard(0, || {
        let ports: Vec<MediusPortInfo> = medius::find_medius()
            .iter()
            .filter_map(crate::convert::port_to_medius)
            .collect();
        let total = ports.len();
        if !out_total.is_null() {
            unsafe { *out_total = total };
        }
        if out.is_null() {
            return 0;
        }
        let n = total.min(cap);
        for (i, port) in ports.iter().take(n).enumerate() {
            unsafe { *out.add(i) = *port };
        }
        n
    })
}

/// Enumerate every connected box no other process holds into `out`; writes the total to `*out_total` and returns the number written.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_list(
    out: *mut MediusBoxInfo,
    cap: usize,
    out_total: *mut usize,
) -> usize {
    guard(0, || {
        let boxes: Vec<MediusBoxInfo> = Device::list()
            .iter()
            .filter_map(crate::convert::box_to_medius)
            .collect();
        let total = boxes.len();
        if !out_total.is_null() {
            unsafe { *out_total = total };
        }
        if out.is_null() {
            return 0;
        }
        let n = total.min(cap);
        for (i, bx) in boxes.iter().take(n).enumerate() {
            unsafe { *out.add(i) = *bx };
        }
        n
    })
}

/// Open the box whose identity matches `id` (device-chip MAC hex or CH343 serial).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_open_by_id(
    id: *const c_char,
    out: *mut *mut MediusDevice,
) -> MediusStatus {
    guard_status(|| {
        if id.is_null() || out.is_null() {
            return fail(MediusStatus::ErrInvalidArg, "null pointer");
        }
        let Ok(s) = (unsafe { CStr::from_ptr(id) }).to_str() else {
            return fail(MediusStatus::ErrInvalidArg, "id is not valid UTF-8");
        };
        match Device::open_by_id(s) {
            Ok(dev) => {
                unsafe { *out = MediusDevice::boxed(dev) };
                clear_error();
                MediusStatus::Ok
            }
            Err(e) => record(&e),
        }
    })
}

/// Open the first box whose clone is a mouse, handshake, and write the handle to `*out`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_find_mouse_box(out: *mut *mut MediusDevice) -> MediusStatus {
    guard_status(|| {
        if out.is_null() {
            return fail(MediusStatus::ErrInvalidArg, "null pointer");
        }
        match Device::find_mouse_box() {
            Ok(dev) => {
                unsafe { *out = MediusDevice::boxed(dev) };
                clear_error();
                MediusStatus::Ok
            }
            Err(e) => record(&e),
        }
    })
}

/// Open the first box whose clone is a keyboard, handshake, and write the handle to `*out`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_find_keyboard_box(
    out: *mut *mut MediusDevice,
) -> MediusStatus {
    guard_status(|| {
        if out.is_null() {
            return fail(MediusStatus::ErrInvalidArg, "null pointer");
        }
        match Device::find_keyboard_box() {
            Ok(dev) => {
                unsafe { *out = MediusDevice::boxed(dev) };
                clear_error();
                MediusStatus::Ok
            }
            Err(e) => record(&e),
        }
    })
}

/// Open the first box whose clone is a controller, handshake, and write the handle to `*out`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_find_pad_box(out: *mut *mut MediusDevice) -> MediusStatus {
    guard_status(|| {
        if out.is_null() {
            return fail(MediusStatus::ErrInvalidArg, "null pointer");
        }
        match Device::find_pad_box() {
            Ok(dev) => {
                unsafe { *out = MediusDevice::boxed(dev) };
                clear_error();
                MediusStatus::Ok
            }
            Err(e) => record(&e),
        }
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_move_rel(
    dev: *mut MediusDevice,
    dx: i16,
    dy: i16,
) -> MediusStatus {
    with_device(dev, |d| d.move_rel(dx, dy))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_wheel(dev: *mut MediusDevice, delta: i16) -> MediusStatus {
    with_device(dev, |d| d.wheel(delta))
}

/// A cursor move that bypasses movement riding, emitted on the next mouse report.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_move_rel_now(
    dev: *mut MediusDevice,
    dx: i16,
    dy: i16,
) -> MediusStatus {
    with_device(dev, |d| d.move_rel_now(dx, dy))
}

/// A wheel move that bypasses movement riding.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_wheel_now(
    dev: *mut MediusDevice,
    delta: i16,
) -> MediusStatus {
    with_device(dev, |d| d.wheel_now(delta))
}

/// An AC Pan (horizontal-scroll) move; full `i16`, no clamp.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_pan(dev: *mut MediusDevice, delta: i16) -> MediusStatus {
    with_device(dev, |d| d.pan(delta))
}

/// An AC Pan move that bypasses movement riding.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_pan_now(dev: *mut MediusDevice, delta: i16) -> MediusStatus {
    with_device(dev, |d| d.pan_now(delta))
}

/// Emit the motion held for a ride now, ignoring the ride window.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_flush_motion(dev: *mut MediusDevice) -> MediusStatus {
    with_device(dev, |d| d.flush_motion())
}

/// Drop the motion held for a ride.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_discard_motion(dev: *mut MediusDevice) -> MediusStatus {
    with_device(dev, |d| d.discard_motion())
}

fn with_motion(dev: *mut MediusDevice, motion: MediusMotion, timing: MoveTiming) -> MediusStatus {
    let Some(motion) = motion_from_c(motion) else {
        return fail(
            MediusStatus::ErrInvalidArg,
            "invalid stick, trigger or finger",
        );
    };
    with_device(dev, |d| d.move_axis(motion, timing, PendingMotion::Keep))
}

/// Offset added to both axes of a stick until its next move, with right and down positive; the sum is clamped
/// to -32768 to 32767, and 0, 0 lets go. `stick` takes a `MEDIUS_PAD_STICK_*` constant.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_move_stick(
    dev: *mut MediusDevice,
    stick: u8,
    x: i32,
    y: i32,
) -> MediusStatus {
    with_motion(dev, medius_motion_stick(stick, x, y), MoveTiming::Ride)
}

/// `medius_device_move_stick`, emitted whole in the next report.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_move_stick_now(
    dev: *mut MediusDevice,
    stick: u8,
    x: i32,
    y: i32,
) -> MediusStatus {
    with_motion(dev, medius_motion_stick(stick, x, y), MoveTiming::Now)
}

/// Pull added to a trigger until its next move; the sum is clamped to 0 to 65535, and 0 lets go. `trigger`
/// takes a `MEDIUS_PAD_TRIGGER_*` constant.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_move_trigger(
    dev: *mut MediusDevice,
    trigger: u8,
    value: i32,
) -> MediusStatus {
    with_motion(dev, medius_motion_trigger(trigger, value), MoveTiming::Ride)
}

/// `medius_device_move_trigger`, emitted whole in the next report.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_move_trigger_now(
    dev: *mut MediusDevice,
    trigger: u8,
    value: i32,
) -> MediusStatus {
    with_motion(dev, medius_motion_trigger(trigger, value), MoveTiming::Now)
}

/// Thousandths of a degree a second added to each gyro axis until the next move; 0, 0, 0 lets go.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_move_gyro(
    dev: *mut MediusDevice,
    x: i32,
    y: i32,
    z: i32,
) -> MediusStatus {
    with_motion(dev, medius_motion_gyro(x, y, z), MoveTiming::Ride)
}

/// `medius_device_move_gyro`, emitted whole in the next report.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_move_gyro_now(
    dev: *mut MediusDevice,
    x: i32,
    y: i32,
    z: i32,
) -> MediusStatus {
    with_motion(dev, medius_motion_gyro(x, y, z), MoveTiming::Now)
}

/// Millionths of g added to each accelerometer axis until the next move; 0, 0, 0 lets go.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_move_accel(
    dev: *mut MediusDevice,
    x: i32,
    y: i32,
    z: i32,
) -> MediusStatus {
    with_motion(dev, medius_motion_accel(x, y, z), MoveTiming::Ride)
}

/// `medius_device_move_accel`, emitted whole in the next report.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_move_accel_now(
    dev: *mut MediusDevice,
    x: i32,
    y: i32,
    z: i32,
) -> MediusStatus {
    with_motion(dev, medius_motion_accel(x, y, z), MoveTiming::Now)
}

/// Position of an injected finger, 0 to 65535 from the touchpad's top left corner; `medius_device_press` puts
/// it down there, or at the centre with no position set. `finger` takes a `MEDIUS_PAD_TOUCH_*` constant.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_move_finger(
    dev: *mut MediusDevice,
    finger: u8,
    x: u16,
    y: u16,
) -> MediusStatus {
    with_motion(dev, medius_motion_finger(finger, x, y), MoveTiming::Ride)
}

/// `medius_device_move_finger`, emitted whole in the next report.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_move_finger_now(
    dev: *mut MediusDevice,
    finger: u8,
    x: u16,
    y: u16,
) -> MediusStatus {
    with_motion(dev, medius_motion_finger(finger, x, y), MoveTiming::Now)
}

/// Drive any `MediusMotion`, choosing when it's emitted and what happens to motion already held for a ride.
/// `motion.kind` takes a `MEDIUS_MOTION_KIND_*` constant, `timing` a `MEDIUS_MOVE_TIMING_*` one and `pending`
/// a `MEDIUS_PENDING_MOTION_*` one; any other value is `MEDIUS_STATUS_ERR_INVALID_ARG`. A control the clone
/// lacks is ignored with no reply; `MediusCaps` says what it has.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_move_axis(
    dev: *mut MediusDevice,
    motion: MediusMotion,
    timing: u8,
    pending: u8,
) -> MediusStatus {
    guard_status(|| {
        if dev.is_null() {
            return fail(MediusStatus::ErrInvalidArg, "null device handle");
        }
        let (Some(motion), Some(timing), Some(pending)) = (
            motion_from_c(motion),
            move_timing_from_c(timing),
            pending_motion_from_c(pending),
        ) else {
            return fail(
                MediusStatus::ErrInvalidArg,
                "invalid motion, timing or pending",
            );
        };
        status_of(unsafe { &(*dev).inner }.move_axis(motion, timing, pending))
    })
}

fn with_input(
    dev: *mut MediusDevice,
    input: MediusUsage,
    f: impl FnOnce(&Device, medius::Usage) -> Result<(), medius::Error>,
) -> MediusStatus {
    guard_status(|| {
        if dev.is_null() {
            return fail(MediusStatus::ErrInvalidArg, "null device handle");
        }
        let Some(u) = input_to_medius(input) else {
            return fail(MediusStatus::ErrInvalidArg, "invalid input value");
        };
        let d = unsafe { &(*dev).inner };
        status_of(f(d, u))
    })
}

/// Drive one momentary usage (button, key, media, controller button or finger) with an explicit action.
/// `action` takes a `MEDIUS_ACTION_*` constant; any other value is `MEDIUS_STATUS_ERR_INVALID_ARG`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_inject(
    dev: *mut MediusDevice,
    input: MediusUsage,
    action: u8,
) -> MediusStatus {
    let Some(action) = action_from_c(action) else {
        return fail(MediusStatus::ErrInvalidArg, "invalid injection action");
    };
    with_input(dev, input, |d, u| d.inject(u, action))
}

/// Press a usage (`MEDIUS_ACTION_PRESS`). A finger goes down where `medius_device_move_finger` set it, or at
/// the touchpad's centre.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_press(
    dev: *mut MediusDevice,
    input: MediusUsage,
) -> MediusStatus {
    with_input(dev, input, |d, u| d.press(u))
}

/// Soft-release a usage: clear an injected press, leaving a hold on the real device intact. To end a
/// `medius_device_output`, use `medius_device_release_output`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_soft_release(
    dev: *mut MediusDevice,
    input: MediusUsage,
) -> MediusStatus {
    with_input(dev, input, |d, u| d.release(u))
}

/// Force-release a usage: mask a hold on the real device too.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_force_release(
    dev: *mut MediusDevice,
    input: MediusUsage,
) -> MediusStatus {
    with_input(dev, input, |d, u| d.force_release(u))
}

/// Set a motor, trigger effect or light until `medius_device_release_output`; reverts on control-PC silence.
///
/// | Target | Value |
/// |---|---|
/// | `medius_output_target_pad_motor` | `medius_output_value_level`, 0 to 65535 |
/// | `medius_output_target_pad_trigger` | `medius_output_value_effect` |
/// | `MEDIUS_PAD_LIGHT_COLOUR` | `medius_output_value_colour` |
/// | `MEDIUS_PAD_LIGHT_PLAYER` | `medius_output_value_level`, a mask of 0 to 255, one bit a light. A controller that lights one at a time shows the lowest set |
/// | `MEDIUS_PAD_LIGHT_MUTE` | `medius_output_value_level`: 0 off, 1 on, 2 pulsing |
/// | `MEDIUS_PAD_LIGHT_GUIDE` | `medius_output_value_level`, a brightness of 0 to 255 |
/// | `medius_output_target_key_light` | `medius_output_value_on` |
///
/// A value of another kind or outside its range is `MEDIUS_STATUS_ERR_INVALID_ARG`, and
/// `medius_last_error_message` says what the target takes. A `kind` or id no constant names is the same
/// status. An output the device lacks is ignored with no reply; `MediusCaps` says what it has.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_output(
    dev: *mut MediusDevice,
    target: MediusOutputTarget,
    value: MediusOutputValue,
) -> MediusStatus {
    let (Some(target), Some(value)) = (output_target_from_c(target), output_value_from_c(value))
    else {
        return fail(
            MediusStatus::ErrInvalidArg,
            "invalid output target or value",
        );
    };
    with_device(dev, |d| d.output(target, value))
}

/// End a `medius_device_output`: the device is back to what the game set.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_release_output(
    dev: *mut MediusDevice,
    target: MediusOutputTarget,
) -> MediusStatus {
    let Some(target) = output_target_from_c(target) else {
        return fail(MediusStatus::ErrInvalidArg, "invalid output target");
    };
    with_device(dev, |d| d.release(target))
}

fn with_lock_target(
    dev: *mut MediusDevice,
    target: MediusLockTarget,
    dir: u8,
    f: impl FnOnce(&Device, medius::LockTarget, medius::Direction) -> Result<(), medius::Error>,
) -> MediusStatus {
    guard_status(|| {
        if dev.is_null() {
            return fail(MediusStatus::ErrInvalidArg, "null device handle");
        }
        let Some(t) = lock_target_to_medius(target) else {
            return fail(MediusStatus::ErrInvalidArg, "invalid lock target");
        };
        let Some(dir) = medius::Direction::from_u8(dir) else {
            return fail(MediusStatus::ErrInvalidArg, "invalid direction");
        };
        let d = unsafe { &(*dev).inner };
        status_of(f(d, t, dir))
    })
}

fn with_blanket(
    dev: *mut MediusDevice,
    what: u8,
    dir: u8,
    f: impl FnOnce(&Device, medius::Blanket, medius::Direction) -> Result<(), medius::Error>,
) -> MediusStatus {
    guard_status(|| {
        if dev.is_null() {
            return fail(MediusStatus::ErrInvalidArg, "null device handle");
        }
        let Some(what) = blanket_from_c(what) else {
            return fail(MediusStatus::ErrInvalidArg, "invalid blanket group");
        };
        let Some(dir) = medius::Direction::from_u8(dir) else {
            return fail(MediusStatus::ErrInvalidArg, "invalid direction");
        };
        let d = unsafe { &(*dev).inner };
        status_of(f(d, what, dir))
    })
}

/// Weigh native input on a target and direction; `scale` is the percent of the native value kept. A button,
/// key, finger or keyboard light is blocked under 100 and passes at 100 or more, and a media usage is weighed
/// whole. On an output, the scale weighs what the game set: a motor's level, each sample of a
/// haptic, an effect's strength, each of red, green and blue, or the guide light's brightness. The player
/// and mute lights are off under 100.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_scale(
    dev: *mut MediusDevice,
    target: MediusLockTarget,
    dir: u8,
    scale: i16,
) -> MediusStatus {
    with_lock_target(dev, target, dir, |d, t, dir| d.scale(t, dir, scale))
}

/// Weigh a whole group, as `medius_device_scale` weighs one control. On `MEDIUS_BLANKET_PAD_TOUCH`,
/// `MEDIUS_DIRECTION_WITH`, `_AGAINST` or a negative scale weighs the fingers' positions alone.
/// `what` takes a `MEDIUS_BLANKET_*` constant and `dir` a `MEDIUS_DIRECTION_*` one; any other value is
/// `MEDIUS_STATUS_ERR_INVALID_ARG`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_scale_all(
    dev: *mut MediusDevice,
    what: u8,
    dir: u8,
    scale: i16,
) -> MediusStatus {
    with_blanket(dev, what, dir, |d, what, dir| d.scale_all(what, dir, scale))
}

/// Lock a target in a direction.
/// `dir` takes a `MEDIUS_DIRECTION_*` constant; any other value is `MEDIUS_STATUS_ERR_INVALID_ARG`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_lock(
    dev: *mut MediusDevice,
    target: MediusLockTarget,
    dir: u8,
) -> MediusStatus {
    with_lock_target(dev, target, dir, |d, t, dir| d.lock(t, dir))
}

/// Release a lock set by `medius_device_lock`. `dir` takes a `MEDIUS_DIRECTION_*` constant; any other
/// value is `MEDIUS_STATUS_ERR_INVALID_ARG`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_unlock(
    dev: *mut MediusDevice,
    target: MediusLockTarget,
    dir: u8,
) -> MediusStatus {
    with_lock_target(dev, target, dir, |d, t, dir| d.unlock(t, dir))
}

/// Lock a whole group, as `medius_device_scale_all` weighs one.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_lock_all(
    dev: *mut MediusDevice,
    what: u8,
    dir: u8,
) -> MediusStatus {
    with_blanket(dev, what, dir, |d, what, dir| d.lock_all(what, dir))
}

/// Release a blanket lock set by `medius_device_lock_all`. `what` takes a `MEDIUS_BLANKET_*` constant
/// and `dir` a `MEDIUS_DIRECTION_*` one; any other value is `MEDIUS_STATUS_ERR_INVALID_ARG`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_unlock_all(
    dev: *mut MediusDevice,
    what: u8,
    dir: u8,
) -> MediusStatus {
    with_blanket(dev, what, dir, |d, what, dir| d.unlock_all(what, dir))
}

/// Drive a status LED. `target` takes a `MEDIUS_LED_TARGET_*` constant and `mode` a
/// `MEDIUS_LED_MODE_*` one; any other value is `MEDIUS_STATUS_ERR_INVALID_ARG`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_led(
    dev: *mut MediusDevice,
    target: u8,
    mode: u8,
    level: u8,
) -> MediusStatus {
    let (Some(target), Some(mode)) = (led_target_from_c(target), led_mode_from_c(mode)) else {
        return fail(MediusStatus::ErrInvalidArg, "invalid LED target or mode");
    };
    with_device(dev, |d| d.led(target, mode, level))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_reset(dev: *mut MediusDevice) -> MediusStatus {
    with_device(dev, |d| d.reset())
}

/// `RESET` with the NVS flag: the `medius_device_reset` release, then the box erases its persistent
/// store and reboots with defaults and its MAC-derived name. Erases the box name, every option and
/// everything learned about devices seen, descriptor patch sets included. The control port stays
/// enumerated during the reboot, so queries time out with the link up: poll one until it replies.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_factory_reset(dev: *mut MediusDevice) -> MediusStatus {
    with_device(dev, |d| d.factory_reset())
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_reapply(dev: *mut MediusDevice) -> MediusStatus {
    with_device(dev, |d| d.reapply())
}

/// Rescan by VID/PID, reopen this box, and re-apply held state. A release, unlock or removal that failed
/// to send is sent first. If the box replies on another control protocol, returns
/// `MEDIUS_STATUS_ERR_BAD_PROTO_VER` and stays disconnected.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_reconnect(dev: *mut MediusDevice) -> MediusStatus {
    with_device(dev, |d| d.reconnect())
}

/// Reboot a chip. `target` takes a `MEDIUS_REBOOT_TARGET_*` constant; any other value is
/// `MEDIUS_STATUS_ERR_INVALID_ARG`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_reboot(dev: *mut MediusDevice, target: u8) -> MediusStatus {
    let Some(target) = reboot_target_from_c(target) else {
        return fail(MediusStatus::ErrInvalidArg, "invalid reboot target");
    };
    with_device(dev, |d| d.reboot(target))
}

/// `OPTION(IMPERFECT)`: opt into cloning devices the box cannot clone faithfully, or back to
/// faithful-only. If a toggle changes the served patch set, the clone is presented again. That
/// releases the session like a device replug: once the new clone is up the library re-sends its
/// held state, and `medius_clip_lost` reports a dropped clip.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_allow_imperfect_clones(
    dev: *mut MediusDevice,
    allow: bool,
) -> MediusStatus {
    with_device(dev, |d| d.allow_imperfect_clones(allow))
}

/// `RAW` (§3.14): put `bytes[0..len]` verbatim on the clone's bare endpoint number `ep_num` (0-15)
/// in `dir`, fire-and-forget. `dir` is `MEDIUS_DIRECTION_POSITIVE` (IN, to the game PC) or
/// `MEDIUS_DIRECTION_NEGATIVE` (OUT, to the real device); any other is
/// `MEDIUS_STATUS_ERR_RAW_DIRECTION` (`MEDIUS_STATUS_ERR_RELATIVE_DIRECTION` for the
/// bearing-relative pair). Needs `medius_device_allow_imperfect_clones`: with the opt-in off the
/// box drops the frame with no reply, and this still returns `MEDIUS_STATUS_OK`.
/// `medius_device_query_imperfect` reports the state.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_raw(
    dev: *mut MediusDevice,
    ep_num: u8,
    dir: u8,
    bytes: *const u8,
    len: usize,
) -> MediusStatus {
    guard_status(|| {
        if dev.is_null() {
            return fail(MediusStatus::ErrInvalidArg, "null device handle");
        }
        let Some(dir) = medius::Direction::from_u8(dir) else {
            return fail(MediusStatus::ErrInvalidArg, "invalid direction");
        };
        let Some(slice) = (unsafe { opt_slice(bytes, len) }) else {
            return fail(MediusStatus::ErrInvalidArg, "null bytes with len > 0");
        };
        status_of(unsafe { &(*dev).inner }.raw(ep_num, dir, slice))
    })
}

/// `TRANSFER`: run one control transfer against the real device; `MEDIUS_STATUS_OK` means the box replied.
#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn medius_device_transfer(
    dev: *mut MediusDevice,
    ep: u8,
    setup: MediusSetup,
    out_data: *const u8,
    out_len: usize,
    reply: *mut u8,
    reply_cap: usize,
    out: *mut MediusTransferOutcome,
) -> MediusStatus {
    guard_status(|| unsafe {
        transfer_into(
            dev,
            ep,
            setup,
            out_data,
            out_len,
            medius::DEFAULT_TRANSFER_TIMEOUT,
            reply,
            reply_cap,
            out,
        )
    })
}

/// `medius_device_transfer` with the box's wait on the real device set to `timeout_ms`.
#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn medius_device_transfer_timeout(
    dev: *mut MediusDevice,
    ep: u8,
    setup: MediusSetup,
    out_data: *const u8,
    out_len: usize,
    timeout_ms: u32,
    reply: *mut u8,
    reply_cap: usize,
    out: *mut MediusTransferOutcome,
) -> MediusStatus {
    guard_status(|| unsafe {
        transfer_into(
            dev,
            ep,
            setup,
            out_data,
            out_len,
            Duration::from_millis(timeout_ms.into()),
            reply,
            reply_cap,
            out,
        )
    })
}

#[allow(clippy::too_many_arguments)]
unsafe fn transfer_into(
    dev: *mut MediusDevice,
    ep: u8,
    setup: MediusSetup,
    out_data: *const u8,
    out_len: usize,
    timeout: Duration,
    reply: *mut u8,
    reply_cap: usize,
    out: *mut MediusTransferOutcome,
) -> MediusStatus {
    if dev.is_null() || out.is_null() {
        return fail(MediusStatus::ErrInvalidArg, "null pointer");
    }
    if reply.is_null() && reply_cap > 0 {
        return fail(MediusStatus::ErrInvalidArg, "null reply with reply_cap > 0");
    }
    let Some(data) = (unsafe { opt_slice(out_data, out_len) }) else {
        return fail(
            MediusStatus::ErrInvalidArg,
            "null out_data with out_len > 0",
        );
    };
    match unsafe { &(*dev).inner }.transfer_timeout(ep, setup_from_c(setup), data, timeout) {
        Ok(outcome) => {
            let n = outcome.data.len().min(reply_cap);
            if n > 0 {
                unsafe { std::ptr::copy_nonoverlapping(outcome.data.as_ptr(), reply, n) };
            }
            unsafe { *out = (&outcome).into() };
            clear_error();
            MediusStatus::Ok
        }
        Err(e) => record(&e),
    }
}

fn with_rewrite_rule(
    dev: *mut MediusDevice,
    rule: *const MediusRewriteRule,
    f: impl FnOnce(&Device, medius::RewriteRule) -> Result<(), medius::Error>,
) -> MediusStatus {
    guard_status(|| {
        if dev.is_null() || rule.is_null() {
            return fail(MediusStatus::ErrInvalidArg, "null pointer");
        }
        let Some(r) = rewrite_rule_from_c(unsafe { &*rule }) else {
            return fail(
                MediusStatus::ErrInvalidArg,
                "invalid rewrite class, action or direction",
            );
        };
        // The arrays hold `MEDIUS_MAX_REWRITE_MATCH` bytes, so a longer key is refused here for set
        // and remove alike. An unequal pair goes to the crate, which checks mask length first.
        let len = r.match_bytes.len();
        if len == r.mask.len() && len > MEDIUS_MAX_REWRITE_MATCH {
            return record(&medius::Error::RewriteMatchTooLong {
                len,
                limit: MEDIUS_MAX_REWRITE_MATCH,
            });
        }
        status_of(f(unsafe { &(*dev).inner }, r))
    })
}

/// `REWRITE` (§3.14): add or overwrite one rewrite rule; gated on the imperfect-clone opt-in.
/// `rule->class_` takes a `MEDIUS_REWRITE_CLASS_*` constant, `rule->action` a
/// `MEDIUS_REWRITE_ACTION_*` one and `rule->direction` a `MEDIUS_DIRECTION_*` one; any other value is
/// `MEDIUS_STATUS_ERR_INVALID_ARG`.
///
/// `match_len` must equal `mask_len` (`MEDIUS_STATUS_ERR_REWRITE_MASK_LENGTH`) and be
/// <= `MEDIUS_MAX_REWRITE_MATCH` (`..._REWRITE_MATCH_TOO_LONG`). The action must suit the class
/// (`..._REWRITE_ACTION_CLASS`), the direction must not be bearing-relative
/// (`..._RELATIVE_DIRECTION`), and the payload must fit the box's head
/// (`..._REWRITE_PAYLOAD_TOO_LARGE`). A new rule beyond `MEDIUS_MAX_REWRITE_ENTRIES` gives
/// `..._REWRITE_TABLE_FULL`. A payload larger than what the other held rules leave of
/// `MEDIUS_REWRITE_PAYLOAD_POOL` gives `..._REWRITE_POOL_FULL`. `medius_device_query_rewrite`
/// confirms what the box holds.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_set_rewrite(
    dev: *mut MediusDevice,
    rule: *const MediusRewriteRule,
) -> MediusStatus {
    with_rewrite_rule(dev, rule, |d, r| d.set_rewrite(&r))
}

/// `REWRITE` remove (§3.14): drop the rule keyed by `rule`'s `(class, id, direction, match, mask)`,
/// ignoring its action and payload; a no-op on the box if no such rule is held.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_remove_rewrite(
    dev: *mut MediusDevice,
    rule: *const MediusRewriteRule,
) -> MediusStatus {
    with_rewrite_rule(dev, rule, |d, r| d.remove_rewrite(&r))
}

/// `REWRITE` clear (§3.14): drop the whole rewrite table. Clears the crate's held rules whatever
/// the opt-in.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_clear_rewrite(dev: *mut MediusDevice) -> MediusStatus {
    with_device(dev, |d| d.clear_rewrite())
}

/// `QUERY(REWRITE)` into `*out`: the table summary, a row per rule without its bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_query_rewrite(
    dev: *mut MediusDevice,
    out: *mut MediusRewriteTable,
) -> MediusStatus {
    query(dev, out, |d| d.query_rewrite())
}

/// `QUERY(REWRITE_ENTRY, index)` into `*out`: one rule in full, as `medius_device_set_rewrite` takes it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_query_rewrite_entry(
    dev: *mut MediusDevice,
    index: u8,
    out: *mut MediusRewriteRule,
) -> MediusStatus {
    query(dev, out, |d| d.query_rewrite_entry(index))
}

fn with_patch(
    dev: *mut MediusDevice,
    patch: *const MediusPatch,
    f: impl FnOnce(&Device, medius::Patch) -> Result<(), medius::Error>,
) -> MediusStatus {
    guard_status(|| {
        if dev.is_null() || patch.is_null() {
            return fail(MediusStatus::ErrInvalidArg, "null pointer");
        }
        let Some(p) = patch_from_c(unsafe { &*patch }) else {
            return fail(MediusStatus::ErrInvalidArg, "invalid patch section");
        };
        status_of(f(unsafe { &(*dev).inner }, p))
    })
}

/// `PATCH` (§3.14): store one descriptor patch, keyed by `(section, cfg, index, offset)`; `len` 0
/// removes the patch at that key. The box stores a patch with the opt-in on or off. The clone
/// serves it only with the opt-in on, from its next presentation: `medius_device_apply_patch`, the
/// opt-in turning on, or the real device attaching. `patch->section` takes a
/// `MEDIUS_PATCH_SECTION_*` constant; any other value is `MEDIUS_STATUS_ERR_INVALID_ARG`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_set_patch(
    dev: *mut MediusDevice,
    patch: *const MediusPatch,
) -> MediusStatus {
    with_patch(dev, patch, |d, p| d.set_patch(&p))
}

/// `PATCH` APPLY (§3.14): re-present the clone with the stored patch set (one replug to the game
/// PC). With the imperfect-clone opt-in off this is `MEDIUS_STATUS_ERR_IMPERFECT_REQUIRED`. The box
/// re-presents only if the stored set differs from the served one. Applying an emptied set serves
/// the descriptors unpatched; an unchanged refused set stays as is. Re-presenting releases the
/// session like a device replug: once the new clone is up the library re-sends its held state, and
/// `medius_clip_lost` reports a dropped clip.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_apply_patch(dev: *mut MediusDevice) -> MediusStatus {
    with_device(dev, |d| d.apply_patch())
}

/// `PATCH` CLEAR (§3.14): erase the real device's stored set (with no device attached, the last
/// attached device's). A clone serving patches re-presents unpatched (one replug to the game PC).
/// That releases the session as `medius_device_apply_patch` does, and the library re-sends held
/// state the same way.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_clear_patch(dev: *mut MediusDevice) -> MediusStatus {
    with_device(dev, |d| d.clear_patch())
}

/// `QUERY(PATCHES)` into `*out`: the stored patch set and its apply state, a row per patch.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_query_patches(
    dev: *mut MediusDevice,
    out: *mut MediusPatchSet,
) -> MediusStatus {
    query(dev, out, |d| d.query_patches())
}

/// `QUERY(PATCH_ENTRY, index)` into `*out`: one patch in full, as `medius_device_set_patch` takes it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_query_patch_entry(
    dev: *mut MediusDevice,
    index: u8,
    out: *mut MediusPatch,
) -> MediusStatus {
    query(dev, out, |d| d.query_patch_entry(index))
}

// Transforms: one control given to another on the semantic path, not gated on the imperfect-clone
// opt-in.

fn with_transform(
    dev: *mut MediusDevice,
    transform: *const MediusTransform,
    f: impl FnOnce(&Device, medius::Transform) -> Result<(), medius::Error>,
) -> MediusStatus {
    guard_status(|| {
        if dev.is_null() || transform.is_null() {
            return fail(MediusStatus::ErrInvalidArg, "null pointer");
        }
        let Some(t) = transform_from_c(unsafe { &*transform }) else {
            return fail(
                MediusStatus::ErrInvalidArg,
                "invalid transform op, source or dest",
            );
        };
        status_of(f(unsafe { &(*dev).inner }, t))
    })
}

/// `TRANSFORM`: add or overwrite one transform, fire-and-forget. Build it with
/// `medius_transform_remap`, `_copy` or `_swap`.
///
/// Every transform reads the native value, after `medius_device_scale`, and what several give one control
/// adds up. An entry is keyed by its source, dest and level's sign, and a second with that key overwrites its
/// op, level and amount.
///
/// Refused before anything is sent:
///
/// - a usage no device has: `MEDIUS_STATUS_ERR_INVALID_ARG`;
/// - one control as both ends, a transform to a haptic, or a swap with one:
///   `MEDIUS_STATUS_ERR_TRANSFORM_OP_FIELDS`;
/// - a `level` or `amount` of 0 where the transform needs one, or one set where it takes none:
///   `MEDIUS_STATUS_ERR_TRANSFORM_VALUE`;
/// - an entry beyond `MEDIUS_MAX_TRANSFORM_ENTRIES`: `MEDIUS_STATUS_ERR_TRANSFORM_TABLE_FULL`.
///
/// The box ignores a control the clone lacks with no reply: `medius_device_query_transforms` confirms what it
/// holds.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_transform(
    dev: *mut MediusDevice,
    transform: *const MediusTransform,
) -> MediusStatus {
    with_transform(dev, transform, |d, t| d.transform(&t))
}

/// `TRANSFORM` remove: drop every transform with `transform`'s source and dest, whatever its op and
/// amount. With a `level` other than 0, drop only the one on that side of 0. A no-op on the box if it holds
/// none.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_untransform(
    dev: *mut MediusDevice,
    transform: *const MediusTransform,
) -> MediusStatus {
    with_transform(dev, transform, |d, t| d.untransform(&t))
}

/// `TRANSFORM` clear: drop the whole transform table.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_clear_transforms(dev: *mut MediusDevice) -> MediusStatus {
    with_device(dev, |d| d.clear_transforms())
}

/// Exchange two controls: `medius_device_transform` of `medius_transform_swap`. A pair that needs a level or
/// an amount goes through `medius_device_transform`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_transform_swap(
    dev: *mut MediusDevice,
    a: MediusLockTarget,
    b: MediusLockTarget,
) -> MediusStatus {
    let (Some(a), Some(b)) = (lock_target_to_medius(a), lock_target_to_medius(b)) else {
        return fail(MediusStatus::ErrInvalidArg, "invalid transform control");
    };
    with_device(dev, |d| d.transform_swap(a, b))
}

/// Give `dest` the `source` control, which then reads as untouched: `medius_device_transform` of
/// `medius_transform_remap`. A pair that needs a level or an amount goes through `medius_device_transform`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_transform_remap(
    dev: *mut MediusDevice,
    source: MediusLockTarget,
    dest: MediusLockTarget,
) -> MediusStatus {
    let (Some(source), Some(dest)) = (lock_target_to_medius(source), lock_target_to_medius(dest))
    else {
        return fail(
            MediusStatus::ErrInvalidArg,
            "invalid transform source or dest",
        );
    };
    with_device(dev, |d| d.transform_remap(source, dest))
}

/// Give `dest` the `source` control, which stays: `medius_device_transform` of `medius_transform_copy`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_transform_copy(
    dev: *mut MediusDevice,
    source: MediusLockTarget,
    dest: MediusLockTarget,
) -> MediusStatus {
    let (Some(source), Some(dest)) = (lock_target_to_medius(source), lock_target_to_medius(dest))
    else {
        return fail(
            MediusStatus::ErrInvalidArg,
            "invalid transform source or dest",
        );
    };
    with_device(dev, |d| d.transform_copy(source, dest))
}

/// `QUERY(TRANSFORMS)` into `*out`: the transform table, a row per entry.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_query_transforms(
    dev: *mut MediusDevice,
    out: *mut MediusTransforms,
) -> MediusStatus {
    query(dev, out, |d| d.query_transforms())
}

/// Set movement riding. When `enabled`, injected motion rides a native cursor report within `window_ms`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_set_movement_riding(
    dev: *mut MediusDevice,
    enabled: bool,
    window_ms: u32,
) -> MediusStatus {
    let window = enabled.then(|| Duration::from_millis(window_ms as u64));
    with_device(dev, |d| d.set_movement_riding(window))
}

/// Set injected-motion pacing and the forced poll rate.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_set_emit_pace(
    dev: *mut MediusDevice,
    mode: u8,
    hz: u16,
    force_hz: u16,
) -> MediusStatus {
    let Some(pace) = emit_pace_from_c(mode, hz) else {
        return fail(MediusStatus::ErrInvalidArg, "invalid emit pacing mode");
    };
    with_device(dev, |d| {
        d.set_emit_pace(pace, (force_hz != 0).then_some(force_hz))
    })
}

/// Set the box's persistent name (`name`, NUL-terminated UTF-8); an empty string clears it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_set_name(
    dev: *mut MediusDevice,
    name: *const c_char,
) -> MediusStatus {
    guard_status(|| {
        if dev.is_null() || name.is_null() {
            return fail(MediusStatus::ErrInvalidArg, "null pointer");
        }
        let Ok(s) = (unsafe { CStr::from_ptr(name) }).to_str() else {
            return fail(MediusStatus::ErrInvalidArg, "name is not valid UTF-8");
        };
        let d = unsafe { &(*dev).inner };
        status_of(d.set_name(s))
    })
}

/// Clear the box's custom name, reverting to the synthesised `Medius-XXXX` default.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_clear_name(dev: *mut MediusDevice) -> MediusStatus {
    with_device(dev, |d| d.clear_name())
}

/// Set the bearing: what `MEDIUS_DIRECTION_WITH` / `_AGAINST` are measured against. `window_ms` is how
/// long the last injected delta's direction stays the bearing; 0 turns it off, leaving the relative
/// directions inert whatever their scale. The box boots at `MEDIUS_BEARING_WINDOW_DEFAULT_MS`.
///
/// `mode` takes a `MEDIUS_BEARING_MODE_*` constant; any other value is
/// `MEDIUS_STATUS_ERR_INVALID_ARG`. Both fields share one frame and persist together, so a window
/// change carries the mode.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_set_bearing(
    dev: *mut MediusDevice,
    window_ms: u16,
    mode: u8,
) -> MediusStatus {
    guard_status(|| {
        if dev.is_null() {
            return fail(MediusStatus::ErrInvalidArg, "null device handle");
        }
        let Some(mode) = medius::BearingMode::from_u8(mode) else {
            return fail(MediusStatus::ErrInvalidArg, "invalid bearing mode");
        };
        let window = (window_ms != 0).then(|| Duration::from_millis(window_ms as u64));
        status_of(unsafe { &(*dev).inner }.set_bearing(window, mode))
    })
}

/// Set the render texture, and whether the model renders native motion instead of relaying it.
/// `mode` takes a `MEDIUS_RENDER_MODE_*` constant; any other value is
/// `MEDIUS_STATUS_ERR_INVALID_ARG`. Rendering adds latency; `full` adds it to native motion too.
/// `full` is off by default.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_set_render(
    dev: *mut MediusDevice,
    mode: u8,
    full: bool,
) -> MediusStatus {
    let Some(mode) = medius::RenderMode::from_u8(mode) else {
        return fail(MediusStatus::ErrInvalidArg, "invalid render mode");
    };
    with_device(dev, |d| d.set_render(mode, full))
}

/// Set the percent of the host's command interval an injected delta is released across. 0 puts
/// the whole delta on the next emitted report, 100 spreads it across one command interval, and >100
/// overlaps. A command loop at the native report rate keeps each command whole, on one report. A stick,
/// trigger, motion sensor or finger moved to a new value gets there in a straight line over the same time.
/// Until the box learns the host's command period from `MOVE` arrivals, each delta is emitted whole, as is any move sent with
/// `MEDIUS_MOVE_TIMING_NOW`, `MEDIUS_PENDING_MOTION_FLUSH` or `MEDIUS_PENDING_MOTION_DISCARD`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_set_spread(
    dev: *mut MediusDevice,
    percent: u16,
) -> MediusStatus {
    with_device(dev, |d| d.set_spread(percent))
}

/// Set how the box polls the real device. On (the default), it polls the real device in step with
/// the PC's reads. Off, it polls the real device every frame without waiting for the PC, on fixed
/// 1 ms frames. Turn it off if clicks arrive late.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_set_exact_polling(
    dev: *mut MediusDevice,
    on: bool,
) -> MediusStatus {
    with_device(dev, |d| d.set_exact_polling(on))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_query_version(
    dev: *mut MediusDevice,
    out: *mut MediusVersion,
) -> MediusStatus {
    query(dev, out, |d| d.query_version())
}

/// Both chips' firmware versions and slot state.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_firmware_info(
    dev: *mut MediusDevice,
    out: *mut MediusFirmwareInfo,
) -> MediusStatus {
    query(dev, out, |d| d.firmware_info())
}

/// Write `len` bytes into `target`'s spare slot (0 = device chip, 1 = host chip). The image stays
/// inert until `medius_device_activate_firmware`. `progress`, if non-null, gets bytes sent and the
/// total.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_stage_firmware(
    dev: *mut MediusDevice,
    target: u8,
    image: *const u8,
    len: usize,
    progress: Option<unsafe extern "C" fn(*mut c_void, usize, usize)>,
    user: *mut c_void,
) -> MediusStatus {
    let Some(tgt) = UpdateTarget::from_u8(target) else {
        return fail(MediusStatus::ErrInvalidArg, "target must be 0 or 1");
    };
    if image.is_null() || len == 0 {
        return fail(MediusStatus::ErrInvalidArg, "image is empty");
    }
    let bytes = unsafe { std::slice::from_raw_parts(image, len) };
    let user_addr = user as usize;
    with_device(dev, |d| {
        let mut cb = |p: UpdateProgress| {
            if let Some(f) = progress {
                unsafe { f(user_addr as *mut c_void, p.sent, p.total) };
            }
        };
        d.stage_firmware(tgt, bytes, &mut cb).map(|_| ())
    })
}

/// Drop whatever is staged or in flight for one target; the clone comes back without a reboot.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_abort_update(
    dev: *mut MediusDevice,
    target: u8,
) -> MediusStatus {
    let Some(tgt) = UpdateTarget::from_u8(target) else {
        return fail(MediusStatus::ErrInvalidArg, "target must be 0 or 1");
    };
    with_device(dev, |d| d.abort_update(tgt))
}

/// Commit every staged image and reboot into it. With a host image staged, blocks until the host chip
/// is back.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_activate_firmware(dev: *mut MediusDevice) -> MediusStatus {
    with_device(dev, |d| d.activate_firmware())
}

/// Stage `len` bytes into `target`'s spare slot (0 = device chip, 1 = host chip) and activate them.
/// For the host chip, blocks until it is back. A refused activate aborts the staged image, so a later
/// activate cannot boot it. `progress`, if non-null, gets bytes sent and the total, on the calling
/// thread.
///
/// # Safety
/// `dev` must be a live device handle; `image` must point to `len` readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_update_firmware(
    dev: *mut MediusDevice,
    target: u8,
    image: *const u8,
    len: usize,
    progress: Option<unsafe extern "C" fn(*mut c_void, usize, usize)>,
    user: *mut c_void,
) -> MediusStatus {
    let Some(tgt) = UpdateTarget::from_u8(target) else {
        return fail(MediusStatus::ErrInvalidArg, "target must be 0 or 1");
    };
    if image.is_null() || len == 0 {
        return fail(MediusStatus::ErrInvalidArg, "image is empty");
    }
    let bytes = unsafe { std::slice::from_raw_parts(image, len) };
    let user_addr = user as usize;
    with_device(dev, |d| {
        let mut cb = |p: UpdateProgress| {
            if let Some(f) = progress {
                unsafe { f(user_addr as *mut c_void, p.sent, p.total) };
            }
        };
        d.update_firmware(tgt, bytes, &mut cb)
    })
}

/// Block until neither chip is on probation and write both chips' firmware state to `*out`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_wait_firmware_confirmed(
    dev: *mut MediusDevice,
    out: *mut MediusFirmwareInfo,
) -> MediusStatus {
    query(dev, out, |d| d.wait_firmware_confirmed())
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_query_health(
    dev: *mut MediusDevice,
    out: *mut MediusHealth,
) -> MediusStatus {
    query(dev, out, |d| d.query_health())
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_device_info(
    dev: *mut MediusDevice,
    out: *mut MediusDeviceInfo,
) -> MediusStatus {
    query(dev, out, |d| d.device_info())
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_caps(
    dev: *mut MediusDevice,
    out: *mut MediusCaps,
) -> MediusStatus {
    query(dev, out, |d| d.caps())
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_query_rate(
    dev: *mut MediusDevice,
    out: *mut MediusRate,
) -> MediusStatus {
    query(dev, out, |d| d.query_rate())
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_query_stats(
    dev: *mut MediusDevice,
    out: *mut MediusStats,
) -> MediusStatus {
    query(dev, out, |d| d.query_stats())
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_query_locks(
    dev: *mut MediusDevice,
    out: *mut MediusLocks,
) -> MediusStatus {
    query(dev, out, |d| d.query_locks())
}

/// `QUERY(CLIP_TRIGGERS)`: the clip triggers the box holds, in the order they were bound, each in the shape
/// `medius_clip_bind` takes. If one number or bus event fires several, the box runs them in that order. A
/// wildcard-class trigger another program bound is left out.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_query_clip_triggers(
    dev: *mut MediusDevice,
    out: *mut MediusClipTriggers,
) -> MediusStatus {
    guard_status(|| {
        if dev.is_null() || out.is_null() {
            return fail(MediusStatus::ErrInvalidArg, "null pointer");
        }
        match unsafe { &(*dev).inner }.query_clip_triggers() {
            Ok(triggers) => {
                unsafe { clip_triggers_to_c(&triggers, out) };
                clear_error();
                MediusStatus::Ok
            }
            Err(e) => record(&e),
        }
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_query_catch(
    dev: *mut MediusDevice,
    out: *mut MediusCatchState,
) -> MediusStatus {
    query(dev, out, |d| d.query_catch())
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_query_imperfect(
    dev: *mut MediusDevice,
    out: *mut MediusImperfectStatus,
) -> MediusStatus {
    query(dev, out, |d| d.query_imperfect())
}

/// Query the movement-riding window into `*out_enabled` and `*out_window_ms` (0 when off).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_query_movement_riding(
    dev: *mut MediusDevice,
    out_enabled: *mut bool,
    out_window_ms: *mut u32,
) -> MediusStatus {
    guard_status(|| {
        if dev.is_null() || out_enabled.is_null() || out_window_ms.is_null() {
            return fail(MediusStatus::ErrInvalidArg, "null pointer");
        }
        let d = unsafe { &(*dev).inner };
        match d.query_movement_riding() {
            Ok(window) => {
                let (enabled, ms) = match window {
                    Some(dur) => (true, dur_ms(dur)),
                    None => (false, 0),
                };
                unsafe {
                    *out_enabled = enabled;
                    *out_window_ms = ms;
                }
                clear_error();
                MediusStatus::Ok
            }
            Err(e) => record(&e),
        }
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_query_emit_pace(
    dev: *mut MediusDevice,
    out: *mut MediusEmitPaceStatus,
) -> MediusStatus {
    query(dev, out, |d| d.query_emit_pace())
}

/// Query the bearing into `*out`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_query_bearing(
    dev: *mut MediusDevice,
    out: *mut MediusBearing,
) -> MediusStatus {
    query(dev, out, |d| d.query_bearing())
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_query_render(
    dev: *mut MediusDevice,
    out: *mut MediusRenderStatus,
) -> MediusStatus {
    query(dev, out, |d| d.query_render())
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_query_spread(
    dev: *mut MediusDevice,
    out: *mut MediusSpreadStatus,
) -> MediusStatus {
    query(dev, out, |d| d.query_spread())
}

/// Query whether the box polls the real device in step with the PC's reads into `*out`; false polls
/// it every frame without waiting for the PC.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_query_exact_polling(
    dev: *mut MediusDevice,
    out: *mut bool,
) -> MediusStatus {
    query(dev, out, |d| d.query_exact_polling())
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_counters(
    dev: *mut MediusDevice,
    out: *mut MediusCountersSnapshot,
) -> MediusStatus {
    guard_status(|| {
        if dev.is_null() || out.is_null() {
            return fail(MediusStatus::ErrInvalidArg, "null pointer");
        }
        let d = unsafe { &(*dev).inner };
        unsafe { *out = d.counters().into() };
        clear_error();
        MediusStatus::Ok
    })
}

fn dur_ms(d: Duration) -> u32 {
    d.as_millis().min(u32::MAX as u128) as u32
}

/// Default query reply timeout, in milliseconds.
#[unsafe(no_mangle)]
pub extern "C" fn medius_default_query_timeout_ms() -> u32 {
    dur_ms(medius::DEFAULT_QUERY_TIMEOUT)
}

/// Default wait on the real device for `medius_device_transfer`, in milliseconds.
#[unsafe(no_mangle)]
pub extern "C" fn medius_default_transfer_timeout_ms() -> u32 {
    dur_ms(medius::DEFAULT_TRANSFER_TIMEOUT)
}

/// Default keepalive cadence for held overrides, in milliseconds.
#[unsafe(no_mangle)]
pub extern "C" fn medius_default_keepalive_cadence_ms() -> u32 {
    dur_ms(medius::DEFAULT_KEEPALIVE_CADENCE)
}

/// The C ABI version this header declares, bumped on any breaking change. Compare with
/// `medius_abi_version()` once at start-up.
pub const MEDIUS_ABI_VERSION: u32 = 13;

/// The loaded library's C ABI version, bumped on any breaking header change. Compare with
/// `MEDIUS_ABI_VERSION` once at start-up. On a mismatch call nothing else: the header's struct
/// layouts differ from the library's. Rebuild against the header shipped with that library.
#[unsafe(no_mangle)]
pub extern "C" fn medius_abi_version() -> u32 {
    MEDIUS_ABI_VERSION
}

/// The medius-capi crate version as a static NUL-terminated string.
#[unsafe(no_mangle)]
pub extern "C" fn medius_version_string() -> *const c_char {
    concat!(env!("CARGO_PKG_VERSION"), "\0").as_ptr() as *const c_char
}
