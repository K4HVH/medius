//! Buffered clip playback: the opaque clip frame, entry builder and handle, and their functions.

use medius::{ClipBuilder, ClipFrame, ClipHandle, Motion};

use crate::convert::{
    action_from_c, clip_packet_trigger_from_c, clip_packet_unbind_from_c, clip_settings_to_c,
    clip_source_from_c, clip_status_to_c, clip_trigger_from_c, edge_from_c, input_to_medius,
    motion_from_c, opt_slice, output_target_from_c, output_value_from_c, setup_from_c,
};
use crate::ctypes::*;
use crate::device::MediusDevice;
use crate::error::{MediusStatus, clear_error, fail, guard, guard_status, record, status_of};
use crate::helpers::{
    medius_motion_accel, medius_motion_finger, medius_motion_gyro, medius_motion_stick,
    medius_motion_trigger,
};

/// An opaque clip frame: everything the box does on one tick.
pub struct MediusClipFrame {
    pub(crate) inner: ClipFrame,
}

/// An opaque builder for a clip entry stream.
pub struct MediusClipBuilder {
    pub(crate) inner: ClipBuilder,
}

/// A handle to one box's buffered-clip playback (owns the append-sequence counter, one per session).
pub struct MediusClip {
    pub(crate) inner: ClipHandle,
}

fn with_frame(f: *mut MediusClipFrame, op: impl FnOnce(ClipFrame) -> ClipFrame) -> MediusStatus {
    guard_status(|| {
        if f.is_null() {
            return fail(MediusStatus::ErrInvalidArg, "null clip frame");
        }
        let inner = unsafe { &mut (*f).inner };
        *inner = op(std::mem::take(inner));
        clear_error();
        MediusStatus::Ok
    })
}

fn with_builder(b: *mut MediusClipBuilder, f: impl FnOnce(&mut ClipBuilder)) -> MediusStatus {
    guard_status(|| {
        if b.is_null() {
            return fail(MediusStatus::ErrInvalidArg, "null clip builder");
        }
        f(unsafe { &mut (*b).inner });
        clear_error();
        MediusStatus::Ok
    })
}

fn with_clip(
    clip: *mut MediusClip,
    f: impl FnOnce(&ClipHandle) -> Result<(), medius::Error>,
) -> MediusStatus {
    guard_status(|| {
        if clip.is_null() {
            return fail(MediusStatus::ErrInvalidArg, "null clip handle");
        }
        status_of(f(unsafe { &(*clip).inner }))
    })
}

/// A new empty clip frame, owned by the caller; free with `medius_clip_frame_free`.
#[unsafe(no_mangle)]
pub extern "C" fn medius_clip_frame_new() -> *mut MediusClipFrame {
    Box::into_raw(Box::new(MediusClipFrame {
        inner: ClipFrame::new(),
    }))
}

/// Free a clip frame. Null is a no-op.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_clip_frame_free(f: *mut MediusClipFrame) {
    guard((), || {
        if !f.is_null() {
            drop(unsafe { Box::from_raw(f) });
        }
    });
}

/// Clear the frame to reuse it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_clip_frame_clear(f: *mut MediusClipFrame) -> MediusStatus {
    with_frame(f, |_| ClipFrame::new())
}

/// Set the frame's cursor motion (`dx`/`dy`).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_clip_frame_move(
    f: *mut MediusClipFrame,
    dx: i16,
    dy: i16,
) -> MediusStatus {
    with_frame(f, |cf| cf.move_by(dx, dy))
}

/// Set the frame's wheel motion.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_clip_frame_wheel(f: *mut MediusClipFrame, dz: i16) -> MediusStatus {
    with_frame(f, |cf| cf.wheel(dz))
}

/// Set the frame's pan (horizontal scroll) motion.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_clip_frame_pan(f: *mut MediusClipFrame, dpan: i16) -> MediusStatus {
    with_frame(f, |cf| cf.pan(dpan))
}

fn frame_edge(f: *mut MediusClipFrame, usage: MediusUsage, action: medius::Action) -> MediusStatus {
    let Some(u) = input_to_medius(usage) else {
        return fail(MediusStatus::ErrInvalidArg, "invalid clip usage");
    };
    with_frame(f, |cf| cf.edge(u, action))
}

/// Add an edge on any usage with an explicit `action`. `action` takes a `MEDIUS_ACTION_*` constant;
/// any other value is `MEDIUS_STATUS_ERR_INVALID_ARG`. `medius_clip_append` refuses a frame with
/// more than `MEDIUS_CLIP_EDGES_MAX` edges (`MEDIUS_STATUS_ERR_CLIP_FRAME_COUNT`).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_clip_frame_edge(
    f: *mut MediusClipFrame,
    usage: MediusUsage,
    action: u8,
) -> MediusStatus {
    let Some(action) = action_from_c(action) else {
        return fail(MediusStatus::ErrInvalidArg, "invalid clip edge action");
    };
    frame_edge(f, usage, action)
}

/// Add an edge pressing a usage.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_clip_frame_press(
    f: *mut MediusClipFrame,
    usage: MediusUsage,
) -> MediusStatus {
    frame_edge(f, usage, medius::Action::Press)
}

/// Add an edge soft-releasing a usage: clears the injected press; a hold on the real device stays.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_clip_frame_release(
    f: *mut MediusClipFrame,
    usage: MediusUsage,
) -> MediusStatus {
    frame_edge(f, usage, medius::Action::SoftRelease)
}

/// Add an edge force-releasing a usage, masking a hold on the real device too.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_clip_frame_force_release(
    f: *mut MediusClipFrame,
    usage: MediusUsage,
) -> MediusStatus {
    frame_edge(f, usage, medius::Action::ForceRelease)
}

/// Add a raw report as `medius_device_raw` sends one: `bytes[0..len]` verbatim on endpoint number
/// `ep_num` in `dir`. `dir` takes a `MEDIUS_DIRECTION_*` constant; any other value is
/// `MEDIUS_STATUS_ERR_INVALID_ARG`. `medius_clip_append` checks the rest: a direction neither IN
/// nor OUT, and a frame with more than `MEDIUS_CLIP_RAW_MAX` raw reports
/// (`MEDIUS_STATUS_ERR_CLIP_FRAME_COUNT`). The box plays it only with the imperfect-clone opt-in
/// on.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_clip_frame_raw(
    f: *mut MediusClipFrame,
    ep_num: u8,
    dir: u8,
    bytes: *const u8,
    len: usize,
) -> MediusStatus {
    let Some(dir) = medius::Direction::from_u8(dir) else {
        return fail(MediusStatus::ErrInvalidArg, "invalid direction");
    };
    let Some(slice) = (unsafe { opt_slice(bytes, len) }) else {
        return fail(MediusStatus::ErrInvalidArg, "null bytes with len > 0");
    };
    with_frame(f, |cf| cf.raw(ep_num, dir, slice))
}

fn frame_motion(f: *mut MediusClipFrame, motion: MediusMotion) -> MediusStatus {
    let Some(m) = motion_from_c(motion) else {
        return fail(
            MediusStatus::ErrInvalidArg,
            "invalid stick, trigger or finger",
        );
    };
    with_frame(f, |cf| pad_move(cf, m))
}

fn pad_move(f: ClipFrame, motion: Motion) -> ClipFrame {
    match motion {
        Motion::Stick { stick, x, y } => f.move_stick(stick, x, y),
        Motion::Trigger { trigger, value } => f.move_trigger(trigger, value),
        Motion::Gyro { x, y, z } => f.move_gyro(x, y, z),
        Motion::Accel { x, y, z } => f.move_accel(x, y, z),
        Motion::Finger { finger, x, y } => f.move_finger(finger, x, y),
        Motion::Cursor { .. } | Motion::Wheel(_) | Motion::Pan(_) => f,
    }
}

/// Move a stick from this frame on, as `medius_device_move_stick_now` does. When the clip ends or stops, each
/// control it moved goes back to what the `medius_device_move_*` calls last set. `medius_clip_append`
/// refuses a frame with more than `MEDIUS_CLIP_MOVES_MAX` pad moves
/// (`MEDIUS_STATUS_ERR_CLIP_FRAME_COUNT`).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_clip_frame_move_stick(
    f: *mut MediusClipFrame,
    stick: u8,
    x: i32,
    y: i32,
) -> MediusStatus {
    frame_motion(f, medius_motion_stick(stick, x, y))
}

/// Move a trigger, as `medius_device_move_trigger_now` does (see `medius_clip_frame_move_stick`).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_clip_frame_move_trigger(
    f: *mut MediusClipFrame,
    trigger: u8,
    value: i32,
) -> MediusStatus {
    frame_motion(f, medius_motion_trigger(trigger, value))
}

/// Move the gyro, as `medius_device_move_gyro_now` does (see `medius_clip_frame_move_stick`).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_clip_frame_move_gyro(
    f: *mut MediusClipFrame,
    x: i32,
    y: i32,
    z: i32,
) -> MediusStatus {
    frame_motion(f, medius_motion_gyro(x, y, z))
}

/// Move the accelerometer, as `medius_device_move_accel_now` does (see `medius_clip_frame_move_stick`).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_clip_frame_move_accel(
    f: *mut MediusClipFrame,
    x: i32,
    y: i32,
    z: i32,
) -> MediusStatus {
    frame_motion(f, medius_motion_accel(x, y, z))
}

/// Move an injected finger, as `medius_device_move_finger_now` does (see `medius_clip_frame_move_stick`).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_clip_frame_move_finger(
    f: *mut MediusClipFrame,
    finger: u8,
    x: u16,
    y: u16,
) -> MediusStatus {
    frame_motion(f, medius_motion_finger(finger, x, y))
}

/// Set an output from this frame on, as `medius_device_output` does. When the clip ends or stops, it goes
/// back to what `medius_device_output` last set, or to the game's value. `medius_clip_append` checks the
/// value, and refuses a frame with more than `MEDIUS_CLIP_OUTPUTS_MAX` outputs
/// (`MEDIUS_STATUS_ERR_CLIP_FRAME_COUNT`).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_clip_frame_output(
    f: *mut MediusClipFrame,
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
    with_frame(f, |cf| cf.output(target, value))
}

/// Give an output back to the game, as `medius_device_release_output` does.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_clip_frame_release_output(
    f: *mut MediusClipFrame,
    target: MediusOutputTarget,
) -> MediusStatus {
    let Some(target) = output_target_from_c(target) else {
        return fail(MediusStatus::ErrInvalidArg, "invalid output target");
    };
    with_frame(f, |cf| cf.release(target))
}

/// Add a control transfer as `medius_device_transfer` runs one, with a 4 s timeout.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_clip_frame_transfer(
    f: *mut MediusClipFrame,
    ep: u8,
    setup: MediusSetup,
    out_data: *const u8,
    out_len: usize,
) -> MediusStatus {
    let Some(data) = (unsafe { opt_slice(out_data, out_len) }) else {
        return fail(
            MediusStatus::ErrInvalidArg,
            "null out_data with out_len > 0",
        );
    };
    with_frame(f, |cf| cf.transfer(ep, setup_from_c(setup), data))
}

/// Ring bytes the frame takes; `medius_clip_append` accepts <= `MEDIUS_CLIP_ENTRY_MAX`. 0 for a
/// null frame.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_clip_frame_byte_len(f: *const MediusClipFrame) -> usize {
    guard(0, || {
        if f.is_null() {
            return 0;
        }
        unsafe { &(*f).inner }.byte_len()
    })
}

/// A new empty clip-entry builder, owned by the caller; free with `medius_clip_builder_free`.
#[unsafe(no_mangle)]
pub extern "C" fn medius_clip_builder_new() -> *mut MediusClipBuilder {
    Box::into_raw(Box::new(MediusClipBuilder {
        inner: ClipBuilder::new(),
    }))
}

/// Free a clip-entry builder. Null is a no-op.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_clip_builder_free(b: *mut MediusClipBuilder) {
    guard((), || {
        if !b.is_null() {
            drop(unsafe { Box::from_raw(b) });
        }
    });
}

/// Clear the builder to reuse it after an append.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_clip_builder_clear(b: *mut MediusClipBuilder) -> MediusStatus {
    with_builder(b, |cb| cb.clear())
}

/// Ring bytes the builder's entries take, to check against `MediusClipStatus::free` before
/// `medius_clip_append`. 0 for a null builder.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_clip_builder_byte_len(b: *const MediusClipBuilder) -> usize {
    guard(0, || {
        if b.is_null() {
            return 0;
        }
        unsafe { &(*b).inner }.byte_len()
    })
}

/// A gap run: emit nothing for `frames` native frames (0 is a no-op).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_clip_builder_gap(
    b: *mut MediusClipBuilder,
    frames: u16,
) -> MediusStatus {
    with_builder(b, |cb| {
        cb.gap(frames);
    })
}

/// A cursor-motion frame (`dx`/`dy`).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_clip_builder_move(
    b: *mut MediusClipBuilder,
    dx: i16,
    dy: i16,
) -> MediusStatus {
    with_builder(b, |cb| {
        cb.move_by(dx, dy);
    })
}

/// A wheel frame.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_clip_builder_wheel(
    b: *mut MediusClipBuilder,
    dz: i16,
) -> MediusStatus {
    with_builder(b, |cb| {
        cb.wheel(dz);
    })
}

/// A pan (horizontal scroll) frame.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_clip_builder_pan(
    b: *mut MediusClipBuilder,
    dpan: i16,
) -> MediusStatus {
    with_builder(b, |cb| {
        cb.pan(dpan);
    })
}

fn builder_edge(
    b: *mut MediusClipBuilder,
    usage: MediusUsage,
    action: medius::Action,
) -> MediusStatus {
    guard_status(|| {
        if b.is_null() {
            return fail(MediusStatus::ErrInvalidArg, "null clip builder");
        }
        let Some(u) = input_to_medius(usage) else {
            return fail(MediusStatus::ErrInvalidArg, "invalid clip usage");
        };
        unsafe { &mut (*b).inner }.edge(u, action);
        clear_error();
        MediusStatus::Ok
    })
}

/// A frame pressing a usage.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_clip_builder_press(
    b: *mut MediusClipBuilder,
    usage: MediusUsage,
) -> MediusStatus {
    builder_edge(b, usage, medius::Action::Press)
}

/// A frame soft-releasing a usage: clears the injected press; a hold on the real device stays.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_clip_builder_release(
    b: *mut MediusClipBuilder,
    usage: MediusUsage,
) -> MediusStatus {
    builder_edge(b, usage, medius::Action::SoftRelease)
}

/// A frame force-releasing a usage, masking a hold on the real device too.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_clip_builder_force_release(
    b: *mut MediusClipBuilder,
    usage: MediusUsage,
) -> MediusStatus {
    builder_edge(b, usage, medius::Action::ForceRelease)
}

/// A one-edge frame for any usage with an explicit `action`. `action` takes a `MEDIUS_ACTION_*`
/// constant; any other value is `MEDIUS_STATUS_ERR_INVALID_ARG`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_clip_builder_edge(
    b: *mut MediusClipBuilder,
    usage: MediusUsage,
    action: u8,
) -> MediusStatus {
    let Some(action) = action_from_c(action) else {
        return fail(MediusStatus::ErrInvalidArg, "invalid clip edge action");
    };
    builder_edge(b, usage, action)
}

fn builder_motion(b: *mut MediusClipBuilder, motion: MediusMotion) -> MediusStatus {
    let Some(m) = motion_from_c(motion) else {
        return fail(
            MediusStatus::ErrInvalidArg,
            "invalid stick, trigger or finger",
        );
    };
    with_builder(b, |cb| {
        cb.frame(pad_move(ClipFrame::new(), m));
    })
}

/// A frame moving a stick (see `medius_clip_frame_move_stick`).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_clip_builder_move_stick(
    b: *mut MediusClipBuilder,
    stick: u8,
    x: i32,
    y: i32,
) -> MediusStatus {
    builder_motion(b, medius_motion_stick(stick, x, y))
}

/// A frame moving a trigger (see `medius_clip_frame_move_trigger`).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_clip_builder_move_trigger(
    b: *mut MediusClipBuilder,
    trigger: u8,
    value: i32,
) -> MediusStatus {
    builder_motion(b, medius_motion_trigger(trigger, value))
}

/// A frame moving the gyro (see `medius_clip_frame_move_gyro`).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_clip_builder_move_gyro(
    b: *mut MediusClipBuilder,
    x: i32,
    y: i32,
    z: i32,
) -> MediusStatus {
    builder_motion(b, medius_motion_gyro(x, y, z))
}

/// A frame moving the accelerometer (see `medius_clip_frame_move_accel`).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_clip_builder_move_accel(
    b: *mut MediusClipBuilder,
    x: i32,
    y: i32,
    z: i32,
) -> MediusStatus {
    builder_motion(b, medius_motion_accel(x, y, z))
}

/// A frame moving an injected finger (see `medius_clip_frame_move_finger`).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_clip_builder_move_finger(
    b: *mut MediusClipBuilder,
    finger: u8,
    x: u16,
    y: u16,
) -> MediusStatus {
    builder_motion(b, medius_motion_finger(finger, x, y))
}

/// A frame setting one output (see `medius_clip_frame_output`).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_clip_builder_output(
    b: *mut MediusClipBuilder,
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
    with_builder(b, |cb| {
        cb.output(target, value);
    })
}

/// A frame giving one output back to the game (see `medius_clip_frame_release_output`).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_clip_builder_release_output(
    b: *mut MediusClipBuilder,
    target: MediusOutputTarget,
) -> MediusStatus {
    let Some(target) = output_target_from_c(target) else {
        return fail(MediusStatus::ErrInvalidArg, "invalid output target");
    };
    with_builder(b, |cb| {
        cb.release(target);
    })
}

/// A frame carrying one raw report (see `medius_clip_frame_raw`).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_clip_builder_raw(
    b: *mut MediusClipBuilder,
    ep_num: u8,
    dir: u8,
    bytes: *const u8,
    len: usize,
) -> MediusStatus {
    let Some(dir) = medius::Direction::from_u8(dir) else {
        return fail(MediusStatus::ErrInvalidArg, "invalid direction");
    };
    let Some(slice) = (unsafe { opt_slice(bytes, len) }) else {
        return fail(MediusStatus::ErrInvalidArg, "null bytes with len > 0");
    };
    with_builder(b, |cb| {
        cb.raw(ep_num, dir, slice);
    })
}

/// A frame carrying one control transfer (see `medius_clip_frame_transfer`).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_clip_builder_transfer(
    b: *mut MediusClipBuilder,
    ep: u8,
    setup: MediusSetup,
    out_data: *const u8,
    out_len: usize,
) -> MediusStatus {
    let Some(data) = (unsafe { opt_slice(out_data, out_len) }) else {
        return fail(
            MediusStatus::ErrInvalidArg,
            "null out_data with out_len > 0",
        );
    };
    with_builder(b, |cb| {
        cb.transfer(ep, setup_from_c(setup), data);
    })
}

/// One frame carrying what `frame` holds; the builder copies it, so `frame` stays usable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_clip_builder_frame(
    b: *mut MediusClipBuilder,
    frame: *const MediusClipFrame,
) -> MediusStatus {
    guard_status(|| {
        if b.is_null() || frame.is_null() {
            return fail(MediusStatus::ErrInvalidArg, "null pointer");
        }
        let f = unsafe { &(*frame).inner }.clone();
        unsafe { &mut (*b).inner }.frame(f);
        clear_error();
        MediusStatus::Ok
    })
}

/// A handle to this box's buffered-clip playback; free it with `medius_clip_free`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_device_clip(
    dev: *mut MediusDevice,
    out: *mut *mut MediusClip,
) -> MediusStatus {
    guard_status(|| {
        if dev.is_null() || out.is_null() {
            return fail(MediusStatus::ErrInvalidArg, "null pointer");
        }
        let handle = unsafe { &(*dev).inner }.clip();
        unsafe { *out = Box::into_raw(Box::new(MediusClip { inner: handle })) };
        clear_error();
        MediusStatus::Ok
    })
}

/// Free a clip handle. Null is a no-op.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_clip_free(clip: *mut MediusClip) {
    guard((), || {
        if !clip.is_null() {
            drop(unsafe { Box::from_raw(clip) });
        }
    });
}

/// Append the builder's entries to the ring as whole-entry frames; a refusal sends nothing.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_clip_append(
    clip: *mut MediusClip,
    builder: *const MediusClipBuilder,
) -> MediusStatus {
    guard_status(|| {
        if clip.is_null() || builder.is_null() {
            return fail(MediusStatus::ErrInvalidArg, "null pointer");
        }
        let b = unsafe { &(*builder).inner };
        status_of(unsafe { &(*clip).inner }.append(b))
    })
}

/// Set the autolock scope: the input groups `scope` points at (NULL / 0 = none). The box reads it as
/// playback starts. Each entry takes a `MEDIUS_BLANKET_*` constant; `MEDIUS_BLANKET_PAD_MOTORS` is
/// `MEDIUS_STATUS_ERR_AUTOLOCK_BLANKET`, and any other value `MEDIUS_STATUS_ERR_INVALID_ARG`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_clip_set_autolock(
    clip: *mut MediusClip,
    scope: *const u8,
    scope_len: usize,
) -> MediusStatus {
    guard_status(|| {
        if clip.is_null() {
            return fail(MediusStatus::ErrInvalidArg, "null clip handle");
        }
        let mut groups: Vec<medius::Blanket> = Vec::new();
        if !scope.is_null() {
            for i in 0..scope_len {
                let Some(b) = crate::convert::blanket_from_c(unsafe { *scope.add(i) }) else {
                    return fail(MediusStatus::ErrInvalidArg, "invalid blanket group");
                };
                groups.push(b);
            }
        }
        status_of(unsafe { &(*clip).inner }.set_autolock(&groups))
    })
}

/// Loop playback at the clip end (retained mode only).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_clip_set_loop(clip: *mut MediusClip, on: u8) -> MediusStatus {
    with_clip(clip, |c| c.set_loop(on != 0))
}

/// Retain the loaded clip so it can rewind and replay (0 = streaming, the default). Set before the first append.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_clip_set_retain(clip: *mut MediusClip, on: u8) -> MediusStatus {
    with_clip(clip, |c| c.set_retain(on != 0))
}

/// Make clip motion ride native reports; with 0 (the default) it is emitted at once. While rendering is
/// on with a profile armed, this applies to wheel and pan only.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_clip_set_ride(clip: *mut MediusClip, on: u8) -> MediusStatus {
    with_clip(clip, |c| c.set_ride(on != 0))
}

/// Add or overwrite a trigger, keyed by its source, edge and level's sign. A kind, edge or action no
/// constant names, or an id its kind lacks, is `MEDIUS_STATUS_ERR_INVALID_ARG`.
///
/// A trigger the box would refuse gives `MEDIUS_STATUS_ERR_CLIP_TRIGGER` before anything is sent, and
/// `medius_last_error_message` says why:
///
/// - a number with no `level`, or a `level` on a usage or bus event;
/// - `MEDIUS_EDGE_BOTH` on anything but a usage;
/// - any edge but `MEDIUS_EDGE_PRESS` on a mouse axis;
/// - `consume` on a bus event;
/// - `once_per_run` on anything but a mouse axis.
///
/// The box holds up to `MEDIUS_CLIP_TRIG_MAX`; `medius_device_query_clip_triggers` reads them back.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_clip_bind(
    clip: *mut MediusClip,
    trigger: MediusClipTrigger,
) -> MediusStatus {
    let Some(t) = clip_trigger_from_c(&trigger) else {
        return fail(MediusStatus::ErrInvalidArg, "invalid clip trigger");
    };
    with_clip(clip, |c| c.bind(t))
}

fn unbind(
    clip: *mut MediusClip,
    on: MediusClipSource,
    edge: u8,
    f: impl FnOnce(&ClipHandle, medius::ClipSource, medius::Edge) -> Result<(), medius::Error>,
) -> MediusStatus {
    let (Some(on), Some(edge)) = (clip_source_from_c(on), edge_from_c(edge)) else {
        return fail(
            MediusStatus::ErrInvalidArg,
            "invalid clip trigger source or edge",
        );
    };
    with_clip(clip, |c| f(c, on, edge))
}

/// Remove the trigger on `on`'s `edge`; for a number, on both sides of 0. `edge` takes a `MEDIUS_EDGE_*`
/// constant; any other value is `MEDIUS_STATUS_ERR_INVALID_ARG`, and one `medius_clip_bind` refuses for that
/// source is `MEDIUS_STATUS_ERR_CLIP_TRIGGER`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_clip_unbind(
    clip: *mut MediusClip,
    on: MediusClipSource,
    edge: u8,
) -> MediusStatus {
    unbind(clip, on, edge, |c, on, edge| c.unbind(on, edge))
}

/// Remove the trigger on a number's `edge` on `level`'s side of 0, and leave the one on the other side.
/// Otherwise as `medius_clip_unbind`. A `level` of 0 for a number, or any other for a usage or bus event, is
/// `MEDIUS_STATUS_ERR_CLIP_TRIGGER`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_clip_unbind_past(
    clip: *mut MediusClip,
    on: MediusClipSource,
    edge: u8,
    level: i32,
) -> MediusStatus {
    unbind(clip, on, edge, |c, on, edge| c.unbind_past(on, edge, level))
}

fn with_packet_trigger(
    clip: *mut MediusClip,
    trigger: *const MediusClipPacketTrigger,
    from_c: impl FnOnce(&MediusClipPacketTrigger) -> Option<medius::ClipPacketTrigger>,
    f: impl FnOnce(&ClipHandle, &medius::ClipPacketTrigger) -> Result<(), medius::Error>,
) -> MediusStatus {
    guard_status(|| {
        if clip.is_null() || trigger.is_null() {
            return fail(MediusStatus::ErrInvalidArg, "null pointer");
        }
        let Some(t) = from_c(unsafe { &*trigger }) else {
            return fail(MediusStatus::ErrInvalidArg, "invalid clip packet trigger");
        };
        status_of(f(unsafe { &(*clip).inner }, &t))
    })
}

/// Add or overwrite a packet trigger: a matching packet fires its action on the box's next tick,
/// with no host round trip. Binding a held key overwrites it. `trigger->class_` takes a
/// traffic `MEDIUS_CATCH_CLASS_*` constant, `trigger->direction` a `MEDIUS_DIRECTION_*` one and
/// `trigger->action` a `MEDIUS_CLIP_ACTION_*` one; any other value is
/// `MEDIUS_STATUS_ERR_INVALID_ARG`.
///
/// A trigger the box would refuse gives `MEDIUS_STATUS_ERR_CLIP_PACKET_TRIGGER` before anything is
/// sent, and `medius_last_error_message` says why:
///
/// - class `MEDIUS_CATCH_CLASS_BUS` or `_CLIP_TRANSFER`;
/// - a `match_len` over `MEDIUS_MAX_PKT_MATCH`, or not equal to `mask_len`;
/// - a direction the class never carries: `NEGATIVE` (OUT) on `HID_IN` or `EMIT`, `POSITIVE` (IN) on
///   `HID_OUT`;
/// - a match bit outside its mask, which no packet can equal;
/// - `consume` on `MEDIUS_CATCH_CLASS_CONTROL`;
/// - a `selector_len` without `once_per_run`;
/// - `once_per_run` without one stream (a class other than `CONTROL`, a concrete `id`, and `POSITIVE`
///   or `NEGATIVE`), without match bytes past its selector, or with no masked bit in them.
///
/// A bearing-relative direction gives `MEDIUS_STATUS_ERR_RELATIVE_DIRECTION`. Match and mask are
/// sent as given, so the key this trigger names is the key the box holds.
///
/// Three checks happen only on the box: a consuming trigger needs
/// `medius_device_allow_imperfect_clones`, the set holds at most `MEDIUS_CLIP_PKT_TRIG_MAX`
/// triggers, and their match bytes share a `MEDIUS_CLIP_PKT_MATCH_POOL`-byte pool. A refused bind
/// leaves the set as it was: a new key is not held, and a held key keeps its previous trigger,
/// action and flags. To confirm a bind, compare what `medius_clip_query_config` reads back with
/// what was bound.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_clip_bind_packet(
    clip: *mut MediusClip,
    trigger: *const MediusClipPacketTrigger,
) -> MediusStatus {
    with_packet_trigger(clip, trigger, clip_packet_trigger_from_c, |c, t| {
        c.bind_packet(t)
    })
}

/// Remove the packet trigger keyed by `trigger`'s `(class, id, direction, match, mask)`, ignoring
/// its other fields. A key the box cannot hold is refused as `medius_clip_bind_packet` refuses it:
/// class, lengths, direction, and a match bit outside the mask.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_clip_unbind_packet(
    clip: *mut MediusClip,
    trigger: *const MediusClipPacketTrigger,
) -> MediusStatus {
    with_packet_trigger(clip, trigger, clip_packet_unbind_from_c, |c, t| {
        c.unbind_packet(t)
    })
}

/// Remove every trigger of both kinds.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_clip_clear_triggers(clip: *mut MediusClip) -> MediusStatus {
    with_clip(clip, |c| c.clear_triggers())
}

/// Rewind and play (resume from a pause).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_clip_start(clip: *mut MediusClip) -> MediusStatus {
    with_clip(clip, |c| c.start())
}

/// Stop, flush a streaming clip (rewind a retained one) and release the clip auto-lock. Each control the
/// clip pressed, moved or set goes back to what `medius_device_inject`, the `medius_device_move_*` calls and
/// `medius_device_output` last asked for, as it does when a clip ends.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_clip_stop(clip: *mut MediusClip) -> MediusStatus {
    with_clip(clip, |c| c.stop())
}

/// Halt mid-clip, keeping the cursor and held input.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_clip_pause(clip: *mut MediusClip) -> MediusStatus {
    with_clip(clip, |c| c.pause())
}

/// Continue from the paused cursor.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_clip_resume(clip: *mut MediusClip) -> MediusStatus {
    with_clip(clip, |c| c.resume())
}

/// Force a rewind and play, even mid-playback.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_clip_restart(clip: *mut MediusClip) -> MediusStatus {
    with_clip(clip, |c| c.restart())
}

/// Toggle: play if idle/paused, stop if playing.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_clip_toggle(clip: *mut MediusClip) -> MediusStatus {
    with_clip(clip, |c| c.toggle())
}

/// Discard the loaded clip, free the ring, and clear a fault.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_clip_clear(clip: *mut MediusClip) -> MediusStatus {
    with_clip(clip, |c| c.clear())
}

/// Finalize a retained clip: fix its end so it can replay and loop.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_clip_finalize(clip: *mut MediusClip) -> MediusStatus {
    with_clip(clip, |c| c.finalize())
}

/// Whether the box dropped the clip appended since the last `medius_clip_clear` (the device chip
/// restarted, the box released the session, or a reconnect found the clip gone). Goes true once the
/// box can take a reload; the next append or clear resets it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_clip_lost(clip: *const MediusClip) -> bool {
    guard(false, || {
        if clip.is_null() {
            return false;
        }
        unsafe { &(*clip).inner }.lost()
    })
}

/// Query the ring depth, progress, and playback counters.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_clip_query_status(
    clip: *mut MediusClip,
    out: *mut MediusClipStatus,
) -> MediusStatus {
    guard_status(|| {
        if clip.is_null() || out.is_null() {
            return fail(MediusStatus::ErrInvalidArg, "null pointer");
        }
        match unsafe { &(*clip).inner }.query_status() {
            Ok(s) => {
                unsafe { clip_status_to_c(&s, out) };
                clear_error();
                MediusStatus::Ok
            }
            Err(e) => record(&e),
        }
    })
}

/// Query the clip configuration: autolock scope, loop/retain, finalized, and packet triggers.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_clip_query_config(
    clip: *mut MediusClip,
    out: *mut MediusClipSettings,
) -> MediusStatus {
    guard_status(|| {
        if clip.is_null() || out.is_null() {
            return fail(MediusStatus::ErrInvalidArg, "null pointer");
        }
        match unsafe { &(*clip).inner }.query_config() {
            Ok(s) => {
                unsafe { clip_settings_to_c(&s, out) };
                clear_error();
                MediusStatus::Ok
            }
            Err(e) => record(&e),
        }
    })
}
