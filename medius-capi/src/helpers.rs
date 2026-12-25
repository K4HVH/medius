//! Device-free parameter constructors and inspectors mirroring `medius` value-type methods.

use crate::convert::{
    control_source, lock_target_to_medius, pad_target, transform_from_c, usage_source, usage_target,
};
use crate::ctypes::*;
use crate::error::guard;

const SETUP_LEN: u16 = 8;

/// A [`MediusUsage`] for a mouse button. `button` takes a `MEDIUS_BUTTON_*` constant, or 5 to 15 for
/// a button past the five named.
#[unsafe(no_mangle)]
pub extern "C" fn medius_usage_button(button: u8) -> MediusUsage {
    MediusUsage {
        kind: MediusClass::Button as u8,
        id: button as u16,
    }
}

/// A [`MediusUsage`] for a keyboard key.
#[unsafe(no_mangle)]
pub extern "C" fn medius_usage_key(key: MediusKey) -> MediusUsage {
    MediusUsage {
        kind: MediusClass::Key as u8,
        id: key as u16,
    }
}

/// A [`MediusUsage`] for a media key.
#[unsafe(no_mangle)]
pub extern "C" fn medius_usage_media(media: MediusMediaKey) -> MediusUsage {
    MediusUsage {
        kind: MediusClass::Media as u8,
        id: media,
    }
}

/// A [`MediusUsage`] for a controller button. `button` takes a `MEDIUS_PAD_BUTTON_*` constant; an
/// unnamed byte is carried through and refused by the call that takes the usage.
#[unsafe(no_mangle)]
pub extern "C" fn medius_usage_pad_button(button: u8) -> MediusUsage {
    MediusUsage {
        kind: MediusClass::PadButton as u8,
        id: button as u16,
    }
}

/// A [`MediusUsage`] for a finger on a controller's touchpad. `finger` takes a `MEDIUS_PAD_TOUCH_*`
/// constant; an unnamed byte is carried through and refused by the call that takes the usage.
#[unsafe(no_mangle)]
pub extern "C" fn medius_usage_pad_touch(finger: u8) -> MediusUsage {
    MediusUsage {
        kind: MediusClass::PadTouch as u8,
        id: finger as u16,
    }
}

/// A [`MediusUsage`] for a keyboard's light, for catch, transforms and clip triggers. `light` takes a
/// `MEDIUS_KEY_LIGHT_*` constant or any LED usage, 1 to 63; another byte is carried through and refused by
/// the call that takes the usage.
#[unsafe(no_mangle)]
pub extern "C" fn medius_usage_key_light(light: u8) -> MediusUsage {
    MediusUsage {
        kind: MediusClass::KeyLight as u8,
        id: light as u16,
    }
}

fn motion(kind: MediusMotionKind) -> MediusMotion {
    MediusMotion {
        kind: kind as u8,
        dx: 0,
        dy: 0,
        wheel: 0,
        pan: 0,
        id: 0,
        x: 0,
        y: 0,
        z: 0,
    }
}

/// A cursor-motion [`MediusMotion`].
#[unsafe(no_mangle)]
pub extern "C" fn medius_motion_cursor(dx: i16, dy: i16) -> MediusMotion {
    MediusMotion {
        dx,
        dy,
        ..motion(MediusMotionKind::Cursor)
    }
}

/// A wheel [`MediusMotion`].
#[unsafe(no_mangle)]
pub extern "C" fn medius_motion_wheel(delta: i16) -> MediusMotion {
    MediusMotion {
        wheel: delta,
        ..motion(MediusMotionKind::Wheel)
    }
}

/// An AC Pan (horizontal-scroll) [`MediusMotion`].
#[unsafe(no_mangle)]
pub extern "C" fn medius_motion_pan(delta: i16) -> MediusMotion {
    MediusMotion {
        pan: delta,
        ..motion(MediusMotionKind::Pan)
    }
}

/// A [`MediusMotion`] for both axes of a stick (see `medius_device_move_stick`). `stick` takes a
/// `MEDIUS_PAD_STICK_*` constant; an unnamed byte is carried through and refused by the call that takes the
/// motion.
#[unsafe(no_mangle)]
pub extern "C" fn medius_motion_stick(stick: u8, x: i32, y: i32) -> MediusMotion {
    MediusMotion {
        id: stick,
        x,
        y,
        ..motion(MediusMotionKind::Stick)
    }
}

/// A [`MediusMotion`] for a trigger's pull (see `medius_device_move_trigger`), held in `x`. `trigger` takes a
/// `MEDIUS_PAD_TRIGGER_*` constant; an unnamed byte is carried through and refused by the call that takes the
/// motion.
#[unsafe(no_mangle)]
pub extern "C" fn medius_motion_trigger(trigger: u8, value: i32) -> MediusMotion {
    MediusMotion {
        id: trigger,
        x: value,
        ..motion(MediusMotionKind::Trigger)
    }
}

/// A [`MediusMotion`] for the gyro (see `medius_device_move_gyro`).
#[unsafe(no_mangle)]
pub extern "C" fn medius_motion_gyro(x: i32, y: i32, z: i32) -> MediusMotion {
    MediusMotion {
        x,
        y,
        z,
        ..motion(MediusMotionKind::Gyro)
    }
}

/// A [`MediusMotion`] for the accelerometer (see `medius_device_move_accel`).
#[unsafe(no_mangle)]
pub extern "C" fn medius_motion_accel(x: i32, y: i32, z: i32) -> MediusMotion {
    MediusMotion {
        x,
        y,
        z,
        ..motion(MediusMotionKind::Accel)
    }
}

/// A [`MediusMotion`] for an injected finger's position (see `medius_device_move_finger`). `finger` takes a
/// `MEDIUS_PAD_TOUCH_*` constant; an unnamed byte is carried through and refused by the call that takes the
/// motion.
#[unsafe(no_mangle)]
pub extern "C" fn medius_motion_finger(finger: u8, x: u16, y: u16) -> MediusMotion {
    MediusMotion {
        id: finger,
        x: x.into(),
        y: y.into(),
        ..motion(MediusMotionKind::Finger)
    }
}

/// A [`MediusLockTarget`] for an axis: `kind` takes `MEDIUS_LOCK_TARGET_KIND_X`, `_Y`, `_WHEEL` or
/// `_PAN`; the call that takes the target refuses any other.
#[unsafe(no_mangle)]
pub extern "C" fn medius_lock_target_axis(kind: u8) -> MediusLockTarget {
    MediusLockTarget {
        // The kinds past the axes name other targets, so an unnamed byte goes to a kind with no name.
        kind: match kind {
            0..=3 => kind,
            _ => u8::MAX,
        },
        usage: crate::convert::blank_usage(),
        id: 0,
    }
}

/// A [`MediusLockTarget`] for a momentary usage.
#[unsafe(no_mangle)]
pub extern "C" fn medius_lock_target_usage(usage: MediusUsage) -> MediusLockTarget {
    usage_target(usage)
}

/// A [`MediusLockTarget`] for a controller's stick axis or trigger. `axis` takes a `MEDIUS_PAD_AXIS_*`
/// constant; an unnamed byte is carried through and refused by the call that takes the target.
#[unsafe(no_mangle)]
pub extern "C" fn medius_lock_target_pad_axis(axis: u8) -> MediusLockTarget {
    pad_target(MediusLockTargetKind::PadAxis, axis.into())
}

/// A [`MediusLockTarget`] for a controller's gyro or accelerometer axis. `axis` takes a
/// `MEDIUS_PAD_MOTION_*` constant; an unnamed byte is carried through and refused by the call that
/// takes the target.
#[unsafe(no_mangle)]
pub extern "C" fn medius_lock_target_pad_motion(axis: u8) -> MediusLockTarget {
    pad_target(MediusLockTargetKind::PadMotion, axis.into())
}

/// A [`MediusLockTarget`] for a controller's motor. `motor` takes a `MEDIUS_PAD_MOTOR_*` constant; an
/// unnamed byte is carried through and refused by the call that takes the target.
#[unsafe(no_mangle)]
pub extern "C" fn medius_lock_target_pad_motor(motor: u8) -> MediusLockTarget {
    pad_target(MediusLockTargetKind::PadMotor, motor.into())
}

/// A [`MediusLockTarget`] for a controller's haptic. `haptic` takes a `MEDIUS_PAD_HAPTIC_*`
/// constant; an unnamed byte is carried through and refused by the call that takes the target.
#[unsafe(no_mangle)]
pub extern "C" fn medius_lock_target_pad_haptic(haptic: u8) -> MediusLockTarget {
    pad_target(MediusLockTargetKind::PadHaptic, haptic.into())
}

/// A [`MediusLockTarget`] for one axis of a finger's position. `axis` takes a `MEDIUS_PAD_TOUCH_AXIS_*`
/// constant; an unnamed byte is carried through and refused by the call that takes the target.
#[unsafe(no_mangle)]
pub extern "C" fn medius_lock_target_pad_touch_axis(axis: u8) -> MediusLockTarget {
    pad_target(MediusLockTargetKind::PadTouchAxis, axis.into())
}

/// A [`MediusLockTarget`] for a controller's light. `light` takes a `MEDIUS_PAD_LIGHT_*` constant; an unnamed
/// byte is carried through and refused by the call that takes the target.
#[unsafe(no_mangle)]
pub extern "C" fn medius_lock_target_pad_light(light: u8) -> MediusLockTarget {
    pad_target(MediusLockTargetKind::PadLight, light.into())
}

/// A [`MediusLockTarget`] for the effect on a trigger. `trigger` takes a `MEDIUS_PAD_TRIGGER_*` constant; an
/// unnamed byte is carried through and refused by the call that takes the target.
#[unsafe(no_mangle)]
pub extern "C" fn medius_lock_target_pad_effect(trigger: u8) -> MediusLockTarget {
    pad_target(MediusLockTargetKind::PadEffect, trigger.into())
}

fn output_target(kind: MediusOutputTargetKind, id: u8) -> MediusOutputTarget {
    MediusOutputTarget {
        kind: kind as u8,
        id: id.into(),
    }
}

/// A [`MediusOutputTarget`] for a motor. `motor` takes a `MEDIUS_PAD_MOTOR_*` constant; an unnamed byte is
/// carried through and refused by the call that takes the target.
#[unsafe(no_mangle)]
pub extern "C" fn medius_output_target_pad_motor(motor: u8) -> MediusOutputTarget {
    output_target(MediusOutputTargetKind::PadMotor, motor)
}

/// A [`MediusOutputTarget`] for the effect on a trigger. `trigger` takes a `MEDIUS_PAD_TRIGGER_*` constant;
/// an unnamed byte is carried through and refused by the call that takes the target.
#[unsafe(no_mangle)]
pub extern "C" fn medius_output_target_pad_trigger(trigger: u8) -> MediusOutputTarget {
    output_target(MediusOutputTargetKind::PadTrigger, trigger)
}

/// A [`MediusOutputTarget`] for a controller's light. `light` takes a `MEDIUS_PAD_LIGHT_*` constant; an
/// unnamed byte is carried through and refused by the call that takes the target.
#[unsafe(no_mangle)]
pub extern "C" fn medius_output_target_pad_light(light: u8) -> MediusOutputTarget {
    output_target(MediusOutputTargetKind::PadLight, light)
}

/// A [`MediusOutputTarget`] for a keyboard's light. `light` takes a `MEDIUS_KEY_LIGHT_*` constant or any LED
/// usage, 1 to 63; another byte is carried through and refused by the call that takes the target.
#[unsafe(no_mangle)]
pub extern "C" fn medius_output_target_key_light(light: u8) -> MediusOutputTarget {
    output_target(MediusOutputTargetKind::KeyLight, light)
}

fn output_value(kind: MediusOutputValueKind) -> MediusOutputValue {
    MediusOutputValue {
        kind: kind as u8,
        level: 0,
        on: 0,
        r: 0,
        g: 0,
        b: 0,
        effect: medius_trigger_effect_off(),
    }
}

/// A level: a motor's (0 to 65535), the player lights' mask, the mute light's mode or the guide light's
/// brightness.
#[unsafe(no_mangle)]
pub extern "C" fn medius_output_value_level(level: i32) -> MediusOutputValue {
    MediusOutputValue {
        level,
        ..output_value(MediusOutputValueKind::Level)
    }
}

/// A keyboard's light, lit or dark.
#[unsafe(no_mangle)]
pub extern "C" fn medius_output_value_on(on: bool) -> MediusOutputValue {
    MediusOutputValue {
        on: on.into(),
        ..output_value(MediusOutputValueKind::On)
    }
}

/// The colour of `MEDIUS_PAD_LIGHT_COLOUR`.
#[unsafe(no_mangle)]
pub extern "C" fn medius_output_value_colour(r: u8, g: u8, b: u8) -> MediusOutputValue {
    MediusOutputValue {
        r,
        g,
        b,
        ..output_value(MediusOutputValueKind::Colour)
    }
}

/// A trigger's effect.
#[unsafe(no_mangle)]
pub extern "C" fn medius_output_value_effect(effect: MediusTriggerEffect) -> MediusOutputValue {
    MediusOutputValue {
        effect,
        ..output_value(MediusOutputValueKind::Effect)
    }
}

/// No resistance.
#[unsafe(no_mangle)]
pub extern "C" fn medius_trigger_effect_off() -> MediusTriggerEffect {
    MediusTriggerEffect {
        kind: MediusPadEffectKind::Off as u8,
        start: 0,
        end: 0,
        strength: 0,
        hz: 0,
    }
}

/// Resistance from zone `start` to zone `end`, 0 to 9.
#[unsafe(no_mangle)]
pub extern "C" fn medius_trigger_effect_feedback(
    start: u8,
    end: u8,
    strength: u8,
) -> MediusTriggerEffect {
    MediusTriggerEffect {
        kind: MediusPadEffectKind::Feedback as u8,
        start,
        end,
        strength,
        hz: 0,
    }
}

/// Resistance from zone `start`, 2 to 7, that gives way at zone `end`, up to 8.
#[unsafe(no_mangle)]
pub extern "C" fn medius_trigger_effect_weapon(
    start: u8,
    end: u8,
    strength: u8,
) -> MediusTriggerEffect {
    MediusTriggerEffect {
        kind: MediusPadEffectKind::Weapon as u8,
        start,
        end,
        strength,
        hz: 0,
    }
}

/// Vibration from zone `start` to zone `end`, 0 to 9, at `hz`.
#[unsafe(no_mangle)]
pub extern "C" fn medius_trigger_effect_vibration(
    start: u8,
    end: u8,
    strength: u8,
    hz: u8,
) -> MediusTriggerEffect {
    MediusTriggerEffect {
        kind: MediusPadEffectKind::Vibration as u8,
        start,
        end,
        strength,
        hz,
    }
}

// A transform with the pair's default amount. A target no constant names is carried through with amount 0
// and refused by the call that takes the transform.
fn transform(
    op: MediusTransformOp,
    source: MediusLockTarget,
    dest: MediusLockTarget,
) -> MediusTransform {
    let blank = MediusTransform {
        op: op as u8,
        source,
        dest,
        level: 0,
        amount: 0,
    };
    let amount = guard(None, || transform_from_c(&blank))
        .map_or(0, |t| medius::Transform::new(t.op, t.source, t.dest).amount);
    MediusTransform { amount, ..blank }
}

/// Give `dest` the `source` control, which then reads as untouched. Between values and mouse axes the factor
/// is 1. A pair with a switch at one end gets its level from `medius_transform_past` or its amount from
/// `medius_transform_amount`.
#[unsafe(no_mangle)]
pub extern "C" fn medius_transform_remap(
    source: MediusLockTarget,
    dest: MediusLockTarget,
) -> MediusTransform {
    transform(MediusTransformOp::Remap, source, dest)
}

/// Give `dest` the `source` control, which stays; otherwise as `medius_transform_remap`.
#[unsafe(no_mangle)]
pub extern "C" fn medius_transform_copy(
    source: MediusLockTarget,
    dest: MediusLockTarget,
) -> MediusTransform {
    transform(MediusTransformOp::Copy, source, dest)
}

/// Exchange two controls, with a factor of 1 between values and mouse axes. A swap with a switch at one end
/// takes both `medius_transform_past` and `medius_transform_amount`.
#[unsafe(no_mangle)]
pub extern "C" fn medius_transform_swap(
    a: MediusLockTarget,
    b: MediusLockTarget,
) -> MediusTransform {
    transform(MediusTransformOp::Swap, a, b)
}

/// `transform` with its `level`. The destination is down while a value source is past it, or pressed once for
/// each `level` counts of a mouse axis. The sign picks the side: 16000 is 16000 and up, -16000 is -16000 and
/// down.
#[unsafe(no_mangle)]
pub extern "C" fn medius_transform_past(transform: MediusTransform, level: i32) -> MediusTransform {
    MediusTransform { level, ..transform }
}

/// `transform` with its `amount`: what a switch source gives while it's down, or any other source's factor in
/// 65536ths.
#[unsafe(no_mangle)]
pub extern "C" fn medius_transform_amount(
    transform: MediusTransform,
    amount: i32,
) -> MediusTransform {
    MediusTransform {
        amount,
        ..transform
    }
}

/// `transform` with a factor for a value or motion source: 0.5 halves, -1 reverses.
#[unsafe(no_mangle)]
pub extern "C" fn medius_transform_scaled(
    transform: MediusTransform,
    factor: f64,
) -> MediusTransform {
    let scaled = medius::Transform::remap(medius::Axis::X, medius::Axis::Y).scaled(factor);
    medius_transform_amount(transform, scaled.amount)
}

/// A [`MediusClipSource`] for a usage: a button, key, media usage, controller button, finger or keyboard
/// light.
#[unsafe(no_mangle)]
pub extern "C" fn medius_clip_source_usage(usage: MediusUsage) -> MediusClipSource {
    usage_source(usage)
}

/// A [`MediusClipSource`] for a mouse axis, by its counts in one native report. `axis` takes a
/// `MEDIUS_AXIS_*` constant; an unnamed byte is carried through and refused by the call that takes the
/// source.
#[unsafe(no_mangle)]
pub extern "C" fn medius_clip_source_axis(axis: u8) -> MediusClipSource {
    control_source(MediusClipSourceKind::Axis, axis.into())
}

/// A [`MediusClipSource`] for a stick axis or trigger. `axis` takes a `MEDIUS_PAD_AXIS_*` constant; an
/// unnamed byte is carried through and refused by the call that takes the source.
#[unsafe(no_mangle)]
pub extern "C" fn medius_clip_source_pad_axis(axis: u8) -> MediusClipSource {
    control_source(MediusClipSourceKind::PadAxis, axis.into())
}

/// A [`MediusClipSource`] for a gyro or accelerometer axis. `axis` takes a `MEDIUS_PAD_MOTION_*` constant; an
/// unnamed byte is carried through and refused by the call that takes the source.
#[unsafe(no_mangle)]
pub extern "C" fn medius_clip_source_pad_motion(axis: u8) -> MediusClipSource {
    control_source(MediusClipSourceKind::PadMotion, axis.into())
}

/// A [`MediusClipSource`] for one axis of a finger's position. `axis` takes a `MEDIUS_PAD_TOUCH_AXIS_*`
/// constant; an unnamed byte is carried through and refused by the call that takes the source.
#[unsafe(no_mangle)]
pub extern "C" fn medius_clip_source_pad_touch_axis(axis: u8) -> MediusClipSource {
    control_source(MediusClipSourceKind::PadTouchAxis, axis.into())
}

/// A [`MediusClipSource`] for something the game sends a controller. `output` takes a `MEDIUS_PAD_OUTPUT_*`
/// constant; an unnamed byte is carried through and refused by the call that takes the source.
#[unsafe(no_mangle)]
pub extern "C" fn medius_clip_source_pad_output(output: u8) -> MediusClipSource {
    control_source(MediusClipSourceKind::PadOutput, output.into())
}

/// A [`MediusClipSource`] for a bus event. `kind` takes a `MEDIUS_BUS_EVENT_KIND_*` constant; an unnamed byte
/// is carried through and refused by the call that takes the source.
#[unsafe(no_mangle)]
pub extern "C" fn medius_clip_source_bus(kind: u8) -> MediusClipSource {
    control_source(MediusClipSourceKind::Bus, kind.into())
}

/// The scale on `target`/`dir`, or `MEDIUS_LOCK_SCALE_PASS` when nothing covers it. Delegates to
/// `medius::Locks::scale_of`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_locks_scale_of(
    locks: *const MediusLocks,
    target: MediusLockTarget,
    dir: u8,
) -> i16 {
    guard(MEDIUS_LOCK_SCALE_PASS, || {
        let (false, Some(target), Some(dir)) = (
            locks.is_null(),
            lock_target_to_medius(target),
            medius::Direction::from_u8(dir),
        ) else {
            return MEDIUS_LOCK_SCALE_PASS;
        };
        medius::Locks::from(unsafe { &*locks }).scale_of(target, dir)
    })
}

/// Whether `target`/`dir` is blocked outright in `locks`. Delegates to `medius::Locks::is_locked`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_locks_is_locked(
    locks: *const MediusLocks,
    target: MediusLockTarget,
    dir: u8,
) -> bool {
    guard(false, || {
        let (false, Some(target), Some(dir)) = (
            locks.is_null(),
            lock_target_to_medius(target),
            medius::Direction::from_u8(dir),
        ) else {
            return false;
        };
        medius::Locks::from(unsafe { &*locks }).is_locked(target, dir)
    })
}

/// The native report rate in Hz, written to `out_hz`; false without a continuous cadence. Delegates to `medius::Rate::native_hz`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_rate_native_hz(rate: MediusRate, out_hz: *mut f32) -> bool {
    guard(false, || {
        let native: medius::Rate = rate.into();
        match native.native_hz() {
            Some(hz) => {
                if !out_hz.is_null() {
                    unsafe { *out_hz = hz };
                }
                true
            }
            None => false,
        }
    })
}

/// Whether `usage` is held in a usage snapshot. Mirrors `medius::UsageSnapshot::is_held`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_usage_event_is_held(
    event: *const MediusUsageEvent,
    usage: MediusUsage,
) -> bool {
    guard(false, || {
        if event.is_null() {
            return false;
        }
        let e = unsafe { &*event };
        let n = (e.n as usize).min(MEDIUS_MAX_USAGES);
        e.usages[..n].contains(&usage)
    })
}

// Momentary classes share their catch class numbers; `None` for a byte no `MEDIUS_CLASS_*` names.
fn input_catch_class(class: u8) -> Option<MediusCatchClass> {
    medius::Class::from_u8(class).map(medius::Class::as_u8)
}

// Addresses nothing: the wildcard class with a real id, which subscribing refuses with
// MEDIUS_STATUS_ERR_INVALID_ARG.
fn unaddressable() -> MediusCatchFilter {
    MediusCatchFilter {
        class: MEDIUS_CATCH_CLASS_ANY,
        id: 0,
        direction: MediusDirection::Both as u8,
        capture: 0,
    }
}

/// One momentary usage: a button, key, media usage, controller button, finger or keyboard light. A finger's
/// events carry its position as well as its contact. An unnamed `usage.kind` yields a filter that
/// subscribing refuses.
#[unsafe(no_mangle)]
pub extern "C" fn medius_catch_filter_watch(usage: MediusUsage) -> MediusCatchFilter {
    match input_catch_class(usage.kind) {
        Some(class) => exact(class, usage.id),
        None => unaddressable(),
    }
}

/// One relative axis. `axis` takes a `MEDIUS_AXIS_*` constant; any other byte yields a filter that
/// subscribing refuses.
#[unsafe(no_mangle)]
pub extern "C" fn medius_catch_filter_watch_axis(axis: u8) -> MediusCatchFilter {
    match crate::convert::axis_from_c(axis) {
        Some(axis) => exact(MEDIUS_CATCH_CLASS_AXIS, axis.as_u16()),
        None => unaddressable(),
    }
}

/// Every usage in one momentary class. `class` takes a `MEDIUS_CLASS_*` constant; any other byte
/// yields a filter that subscribing refuses.
#[unsafe(no_mangle)]
pub extern "C" fn medius_catch_filter_watch_class(class: u8) -> MediusCatchFilter {
    match input_catch_class(class) {
        Some(class) => blanket(class),
        None => unaddressable(),
    }
}

/// Every relative axis: X, Y, the wheel and AC Pan.
#[unsafe(no_mangle)]
pub extern "C" fn medius_catch_filter_watch_axes() -> MediusCatchFilter {
    blanket(MEDIUS_CATCH_CLASS_AXIS)
}

/// One stick axis or trigger of a controller. `axis` takes a `MEDIUS_PAD_AXIS_*` constant; any other byte
/// yields a filter that subscribing refuses.
#[unsafe(no_mangle)]
pub extern "C" fn medius_catch_filter_watch_pad_axis(axis: u8) -> MediusCatchFilter {
    match medius::PadAxis::from_u16(axis.into()) {
        Some(axis) => exact(MEDIUS_CATCH_CLASS_PAD_AXIS, axis.as_u16()),
        None => unaddressable(),
    }
}

/// Every stick axis and trigger of a controller.
#[unsafe(no_mangle)]
pub extern "C" fn medius_catch_filter_watch_pad_axes() -> MediusCatchFilter {
    blanket(MEDIUS_CATCH_CLASS_PAD_AXIS)
}

/// One gyro or accelerometer axis of a controller, as it changes. `axis` takes a `MEDIUS_PAD_MOTION_*`
/// constant; any other byte yields a filter that subscribing refuses.
#[unsafe(no_mangle)]
pub extern "C" fn medius_catch_filter_watch_pad_motion(axis: u8) -> MediusCatchFilter {
    match medius::PadMotion::from_u16(axis.into()) {
        Some(axis) => exact(MEDIUS_CATCH_CLASS_PAD_MOTION, axis.as_u16()),
        None => unaddressable(),
    }
}

/// A controller's whole gyro and accelerometer, on every native report that carries them.
#[unsafe(no_mangle)]
pub extern "C" fn medius_catch_filter_watch_pad_motions() -> MediusCatchFilter {
    blanket(MEDIUS_CATCH_CLASS_PAD_MOTION)
}

/// One thing the game sends a controller: a motor, haptic, trigger effect or light. `output` takes a
/// `MEDIUS_PAD_OUTPUT_*` constant; any other byte yields a filter that subscribing refuses.
#[unsafe(no_mangle)]
pub extern "C" fn medius_catch_filter_watch_pad_output(output: u8) -> MediusCatchFilter {
    match medius::PadOutput::from_u16(output.into()) {
        Some(output) => exact(MEDIUS_CATCH_CLASS_PAD_OUTPUT, output.as_u16()),
        None => unaddressable(),
    }
}

/// Everything the game sends a controller.
#[unsafe(no_mangle)]
pub extern "C" fn medius_catch_filter_watch_pad_outputs() -> MediusCatchFilter {
    blanket(MEDIUS_CATCH_CLASS_PAD_OUTPUT)
}

/// Write the input-class filters to `out[0..cap]`, everything `medius_device_input_events` can report:
/// buttons, keys, media, axes, then a controller's buttons, sticks and triggers, motion and fingers.
/// Returns how many there are, `MEDIUS_ALL_INPUT_FILTERS`; if more than `cap`, only `cap` were written.
///
/// # Safety
/// `out` must point to space for `cap` `MediusCatchFilter`, or be null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_catch_filter_all_input(
    out: *mut MediusCatchFilter,
    cap: usize,
) -> usize {
    guard(0, || {
        let all: [MediusCatchFilter; MEDIUS_ALL_INPUT_FILTERS] =
            medius::CatchFilter::all_input().map(crate::convert::catch_filter_to_c);
        if !out.is_null() {
            unsafe { std::ptr::copy_nonoverlapping(all.as_ptr(), out, all.len().min(cap)) };
        }
        all.len()
    })
}

/// One traffic address: an endpoint, an interface, or a control endpoint number. `class` must be a
/// traffic class (`MEDIUS_CATCH_CLASS_HID_IN` to `MEDIUS_CATCH_CLASS_CLIP_TRANSFER`).
#[unsafe(no_mangle)]
pub extern "C" fn medius_catch_filter_traffic(
    class: MediusCatchClass,
    id: u16,
) -> MediusCatchFilter {
    exact(class, id)
}

/// Every id within one traffic class.
#[unsafe(no_mangle)]
pub extern "C" fn medius_catch_filter_traffic_class(class: MediusCatchClass) -> MediusCatchFilter {
    blanket(class)
}

/// Every class, every id, both directions, whole packets, as one table entry.
///
/// Includes `MEDIUS_CATCH_CLASS_VENDOR_BULK`, which can saturate the control link by itself; pair
/// it with `medius_catch_filter_with_capture` unless tracing bulk in full.
#[unsafe(no_mangle)]
pub extern "C" fn medius_catch_filter_everything() -> MediusCatchFilter {
    MediusCatchFilter {
        class: MEDIUS_CATCH_CLASS_ANY,
        id: MEDIUS_CATCH_ID_ANY,
        direction: MediusDirection::Both as u8,
        capture: 0,
    }
}

fn exact(class: MediusCatchClass, id: u16) -> MediusCatchFilter {
    MediusCatchFilter {
        class,
        id,
        direction: MediusDirection::Both as u8,
        capture: 0,
    }
}

fn blanket(class: MediusCatchClass) -> MediusCatchFilter {
    MediusCatchFilter {
        class,
        id: MEDIUS_CATCH_ID_ANY,
        direction: MediusDirection::Both as u8,
        capture: 0,
    }
}

/// `f` restricted to one direction, sign or edge. On a stick, trigger, motion axis or output,
/// `MEDIUS_DIRECTION_POSITIVE` takes each event with the value above 0, and the one that takes it back
/// to 0 or below; `MEDIUS_DIRECTION_NEGATIVE` is the same below 0. `direction` takes a `MEDIUS_DIRECTION_*` constant; an
/// unnamed byte is carried through and refused at subscribe time with `MEDIUS_STATUS_ERR_INVALID_ARG`.
#[unsafe(no_mangle)]
pub extern "C" fn medius_catch_filter_with_direction(
    f: MediusCatchFilter,
    direction: u8,
) -> MediusCatchFilter {
    MediusCatchFilter { direction, ..f }
}

/// `f` keeping only the first `bytes` of each packet; 0 keeps the whole packet. Traffic classes only.
#[unsafe(no_mangle)]
pub extern "C" fn medius_catch_filter_with_capture(
    f: MediusCatchFilter,
    bytes: u8,
) -> MediusCatchFilter {
    MediusCatchFilter {
        capture: bytes,
        ..f
    }
}

/// `f` restricted to the press edge.
#[unsafe(no_mangle)]
pub extern "C" fn medius_catch_filter_on_press(f: MediusCatchFilter) -> MediusCatchFilter {
    medius_catch_filter_with_direction(f, MediusDirection::Positive as u8)
}

/// `f` restricted to the release edge.
#[unsafe(no_mangle)]
pub extern "C" fn medius_catch_filter_on_release(f: MediusCatchFilter) -> MediusCatchFilter {
    medius_catch_filter_with_direction(f, MediusDirection::Negative as u8)
}

/// `f` restricted to traffic from the device to the PC.
#[unsafe(no_mangle)]
pub extern "C" fn medius_catch_filter_inbound(f: MediusCatchFilter) -> MediusCatchFilter {
    medius_catch_filter_with_direction(f, MediusDirection::Positive as u8)
}

/// `f` restricted to traffic from the PC to the device.
#[unsafe(no_mangle)]
pub extern "C" fn medius_catch_filter_outbound(f: MediusCatchFilter) -> MediusCatchFilter {
    medius_catch_filter_with_direction(f, MediusDirection::Negative as u8)
}

/// Whether two filters have one class, id and direction, whatever their captures.
#[unsafe(no_mangle)]
pub extern "C" fn medius_catch_filter_same_address(
    a: MediusCatchFilter,
    b: MediusCatchFilter,
) -> bool {
    (a.class, a.id, a.direction) == (b.class, b.id, b.direction)
}

/// Whether `class` is one of the eight parsed-input classes, which arrive decoded and carry no packet.
/// `MEDIUS_CATCH_CLASS_PAD_OUTPUT` and `_KEY_LIGHT` are neither input nor traffic.
#[unsafe(no_mangle)]
pub extern "C" fn medius_catch_class_is_input(class: MediusCatchClass) -> bool {
    medius::CatchClass::from_u8(class).is_some_and(medius::CatchClass::is_input)
}

/// Whether `class` is one of the eight byte-oriented traffic classes.
#[unsafe(no_mangle)]
pub extern "C" fn medius_catch_class_is_traffic(class: MediusCatchClass) -> bool {
    (MEDIUS_CATCH_CLASS_HID_IN..=MEDIUS_CATCH_CLASS_CLIP_TRANSFER).contains(&class)
}

// The two classes whose bytes are `[setup 8][data]`.
fn is_control_shaped(e: &MediusTrafficEvent) -> bool {
    matches!(
        e.class,
        MEDIUS_CATCH_CLASS_CONTROL | MEDIUS_CATCH_CLASS_CLIP_TRANSFER
    )
}

/// Whether the capture cut this packet short. Mirrors `medius::TrafficEvent::truncated`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_traffic_event_truncated(event: *const MediusTrafficEvent) -> bool {
    guard(false, || {
        if event.is_null() {
            return false;
        }
        let e = unsafe { &*event };
        e.len < e.true_len
    })
}

/// The 8-byte setup packet of a CONTROL or CLIP_TRANSFER event, or NULL for another class or a
/// capture shorter than the setup stage. Points into `event`. Mirrors
/// `medius::TrafficEvent::setup`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_traffic_event_setup(event: *const MediusTrafficEvent) -> *const u8 {
    guard(std::ptr::null(), || {
        if event.is_null() {
            return std::ptr::null();
        }
        let e = unsafe { &*event };
        if is_control_shaped(e) && e.len >= SETUP_LEN {
            e.bytes.as_ptr()
        } else {
            std::ptr::null()
        }
    })
}

/// The data stage of a CONTROL or CLIP_TRANSFER event, else the whole packet; points into `event`, length in `*out_len`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_traffic_event_data(
    event: *const MediusTrafficEvent,
    out_len: *mut usize,
) -> *const u8 {
    guard(std::ptr::null(), || {
        if event.is_null() {
            return std::ptr::null();
        }
        let e = unsafe { &*event };
        let n = (e.len as usize).min(MEDIUS_MAX_TRAFFIC_BYTES);
        // A control event with a truncated setup packet has no data stage.
        let (skip, n) = if !is_control_shaped(e) {
            (0usize, n)
        } else if e.len >= SETUP_LEN {
            (SETUP_LEN as usize, n)
        } else {
            (0usize, 0usize)
        };
        if !out_len.is_null() {
            unsafe { *out_len = n - skip };
        }
        unsafe { e.bytes.as_ptr().add(skip) }
    })
}

/// The handshake the game PC received, written to `*out`; false for any class but CONTROL. Mirrors
/// `medius::TrafficEvent::control_status`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_traffic_event_control_status(
    event: *const MediusTrafficEvent,
    out: *mut MediusControlStatus,
) -> bool {
    guard(false, || {
        if event.is_null() {
            return false;
        }
        let e = unsafe { &*event };
        if e.class != MEDIUS_CATCH_CLASS_CONTROL {
            return false;
        }
        let status = match e.flags & 0x03 {
            0 => MediusControlStatus::Ok,
            1 => MediusControlStatus::Stalled,
            2 => MediusControlStatus::Naked,
            _ => MediusControlStatus::Other,
        };
        if !out.is_null() {
            unsafe { *out = status };
        }
        true
    })
}

/// How a CLIP_TRANSFER event's transfer ended, written to `*out`; false for any other class.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_traffic_event_transfer_status(
    event: *const MediusTrafficEvent,
    out: *mut u8,
) -> bool {
    guard(false, || {
        if event.is_null() {
            return false;
        }
        let e = unsafe { &*event };
        if e.class != MEDIUS_CATCH_CLASS_CLIP_TRANSFER {
            return false;
        }
        if !out.is_null() {
            unsafe { *out = medius::TransferStatus::from_u8(e.flags).as_u8() };
        }
        true
    })
}

/// The lifecycle event, written to `*out`; false for any class but BUS or an unknown kind. Mirrors
/// `medius::TrafficEvent::bus_event`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_traffic_event_bus_event(
    event: *const MediusTrafficEvent,
    out: *mut MediusBusEvent,
) -> bool {
    guard(false, || {
        if event.is_null() {
            return false;
        }
        let e = unsafe { &*event };
        if e.class != MEDIUS_CATCH_CLASS_BUS {
            return false;
        }
        // Only captured bytes count: past `len` the array holds stale caller bytes that would name
        // the wrong configuration or interface.
        let payload = &e.bytes[..(e.len as usize).min(MEDIUS_MAX_TRAFFIC_BYTES)];
        let a = payload.first().copied().unwrap_or(0);
        let b = payload.get(1).copied().unwrap_or(0);
        let kind = match e.flags {
            0 => MediusBusEventKind::Reset,
            1 => MediusBusEventKind::Suspend,
            2 => MediusBusEventKind::Resume,
            3 => MediusBusEventKind::Configured,
            4 => MediusBusEventKind::Deconfigured,
            5 => MediusBusEventKind::SetInterface,
            6 => MediusBusEventKind::DeviceAttached,
            7 => MediusBusEventKind::DeviceDetached,
            8 => MediusBusEventKind::CloneUp,
            9 => MediusBusEventKind::CloneDown,
            _ => return false,
        };
        if !out.is_null() {
            unsafe {
                *out = MediusBusEvent {
                    kind,
                    configuration: if kind == MediusBusEventKind::Configured {
                        a
                    } else {
                        0
                    },
                    interface: if kind == MediusBusEventKind::SetInterface {
                        a
                    } else {
                        0
                    },
                    alt: if kind == MediusBusEventKind::SetInterface {
                        b
                    } else {
                        0
                    },
                }
            };
        }
        true
    })
}

/// Whether a rewrite rule at this event's class changed, dropped, answered or refused the packet: flags
/// bit 7 on HID_IN, HID_OUT, VENDOR_INTERRUPT, VENDOR_BULK, CONTROL and EMIT, false for any other
/// class. Mirrors `medius::TrafficEvent::rule_acted`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_traffic_event_rule_acted(event: *const MediusTrafficEvent) -> bool {
    guard(false, || {
        if event.is_null() {
            return false;
        }
        let e = unsafe { &*event };
        let ruled = matches!(
            e.class,
            MEDIUS_CATCH_CLASS_HID_IN
                | MEDIUS_CATCH_CLASS_HID_OUT
                | MEDIUS_CATCH_CLASS_VENDOR_INTERRUPT
                | MEDIUS_CATCH_CLASS_VENDOR_BULK
                | MEDIUS_CATCH_CLASS_CONTROL
                | MEDIUS_CATCH_CLASS_EMIT
        );
        ruled && e.flags & 0x80 != 0
    })
}

/// Whether this VENDOR_BULK event carries end-of-transfer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_traffic_event_bulk_end_of_transfer(
    event: *const MediusTrafficEvent,
) -> bool {
    guard(false, || {
        if event.is_null() {
            return false;
        }
        let e = unsafe { &*event };
        e.class == MEDIUS_CATCH_CLASS_VENDOR_BULK && e.flags & 0x01 != 0
    })
}

/// Whether this event is, or ends with, a zero-length packet. Mirrors `medius::TrafficEvent::zlp`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_traffic_event_zlp(event: *const MediusTrafficEvent) -> bool {
    guard(false, || {
        if event.is_null() {
            return false;
        }
        let e = unsafe { &*event };
        let packets = matches!(
            e.class,
            MEDIUS_CATCH_CLASS_HID_IN
                | MEDIUS_CATCH_CLASS_HID_OUT
                | MEDIUS_CATCH_CLASS_VENDOR_INTERRUPT
                | MEDIUS_CATCH_CLASS_VENDOR_BULK
                | MEDIUS_CATCH_CLASS_EMIT
        );
        packets && e.flags & 0x02 != 0
    })
}

/// Whether the clip holds `usage` down. Mirrors `medius::ClipStatus::is_held`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn medius_clip_status_is_held(
    status: *const MediusClipStatus,
    usage: MediusUsage,
) -> bool {
    guard(false, || {
        if status.is_null() {
            return false;
        }
        let s = unsafe { &*status };
        let n = (s.held_n as usize).min(MEDIUS_MAX_USAGES);
        s.held[..n].contains(&usage)
    })
}

/// Whether a mouse interface is bound. Delegates to `medius::Caps::has_mouse`.
#[unsafe(no_mangle)]
pub extern "C" fn medius_caps_has_mouse(caps: MediusCaps) -> bool {
    guard(false, || medius::Caps::from(caps).has_mouse())
}

/// Whether a keyboard interface is bound. Delegates to `medius::Caps::has_keyboard`.
#[unsafe(no_mangle)]
pub extern "C" fn medius_caps_has_keyboard(caps: MediusCaps) -> bool {
    guard(false, || medius::Caps::from(caps).has_keyboard())
}

/// Whether the clone has a controller. Delegates to `medius::Caps::has_pad`.
#[unsafe(no_mangle)]
pub extern "C" fn medius_caps_has_pad(caps: MediusCaps) -> bool {
    guard(false, || medius::Caps::from(caps).has_pad())
}

/// Whether the clone is composite (multi-HID-interface). Delegates to `medius::Caps::is_composite`.
#[unsafe(no_mangle)]
pub extern "C" fn medius_caps_is_composite(caps: MediusCaps) -> bool {
    guard(false, || medius::Caps::from(caps).is_composite())
}

/// Whether a device is cloned, including one with no HID interface (`n_hid` 0). Delegates to
/// `medius::DeviceInfo::is_cloned`.
#[unsafe(no_mangle)]
pub extern "C" fn medius_device_info_is_cloned(info: MediusDeviceInfo) -> bool {
    guard(false, || {
        medius::DeviceInfo {
            vid: info.vid,
            pid: info.pid,
            ..medius::DeviceInfo::default()
        }
        .is_cloned()
    })
}
