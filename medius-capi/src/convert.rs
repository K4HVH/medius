//! Conversions between the safe `medius` types and the `#[repr(C)]` mirrors.

use std::os::raw::c_char;
use std::time::Duration;

use medius::{
    Action, Axis, Bearing, BearingMode, Blanket, BoxInfo, BusEventKind, Button, Caps, CatchClass,
    CatchEntry, CatchEvent, CatchFilter, CatchState, ChipFirmware, Class, ClipPacketTrigger,
    ClipPacketTriggerEntry, ClipSource, ClipState, ClipStatus, ClipTrigger, ClockDomain,
    ClockEstimate, CountersSnapshot, DeviceInfo, DeviceKind, Direction, EmitPace, EmitPaceStatus,
    FirmwareInfo, Health, ImageState, ImperfectStatus, Input, InputEvent, KbdCaps, Key, KeyLight,
    LedMode, LedTarget, LockEntry, LockScope, LockTarget, Locks, LogLevel, LogLine, MediaKey,
    Motion, MouseCaps, MoveTiming, OutputTarget, OutputValue, PadAxis, PadButton, PadCaps,
    PadEffect, PadEffectKind, PadHaptic, PadKind, PadLight, PadMotion, PadMotor, PadOutput,
    PadOutputEvent, PadOutputValue, PadStick, PadTouch, PadTouchAxis, PadTrigger, Patch,
    PatchEntry, PatchSection, PatchSet, PendingMotion, PortInfo, Rate, RebootTarget, RenderMode,
    RenderStatus, RewriteAction, RewriteClass, RewriteEntry, RewriteRule, RewriteTable, Rgb, Setup,
    SpreadStatus, Stats, Touch, TrafficClass, TransferOutcome, Transform, TransformOp, Transforms,
    TriggerEffect, Usage, Version,
};
#[cfg(feature = "mock")]
use medius::{PadAxisEvent, PadMotionEvent, PadTouchEvent};

use crate::ctypes::*;

#[inline]
fn b(v: bool) -> u8 {
    v as u8
}

fn fill_cstr(dst: &mut [c_char], s: &str) {
    let bytes = s.as_bytes();
    let n = bytes.len().min(dst.len().saturating_sub(1));
    for (slot, &byte) in dst.iter_mut().zip(bytes.iter()).take(n) {
        *slot = byte as c_char;
    }
    dst[n] = 0;
}

fn read_cstr(src: &[c_char]) -> String {
    let bytes: Vec<u8> = src
        .iter()
        .take_while(|&&c| c != 0)
        .map(|&c| c as u8)
        .collect();
    String::from_utf8_lossy(&bytes).into_owned()
}

// Every enum crosses as a byte: materialising a `#[repr(u8)]` enum from a caller's byte is
// undefined behaviour before any check can run.

fn kind_to_c(k: DeviceKind) -> u8 {
    let k = match k {
        DeviceKind::Unknown => MediusDeviceKind::Unknown,
        DeviceKind::Keyboard => MediusDeviceKind::Keyboard,
        DeviceKind::Mouse => MediusDeviceKind::Mouse,
        DeviceKind::Pad => MediusDeviceKind::Pad,
    };
    k as u8
}

#[cfg(feature = "mock")]
pub(crate) fn device_kind_from_c(v: u8) -> Option<DeviceKind> {
    Some(match v {
        0 => DeviceKind::Unknown,
        1 => DeviceKind::Keyboard,
        2 => DeviceKind::Mouse,
        3 => DeviceKind::Pad,
        _ => return None,
    })
}

pub(crate) fn action_from_c(v: u8) -> Option<Action> {
    Some(match v {
        0 => Action::SoftRelease,
        1 => Action::Press,
        2 => Action::ForceRelease,
        _ => return None,
    })
}

pub(crate) fn reboot_target_from_c(v: u8) -> Option<RebootTarget> {
    Some(match v {
        0 => RebootTarget::DeviceDownload,
        1 => RebootTarget::HostDownload,
        2 => RebootTarget::DeviceRun,
        3 => RebootTarget::HostRun,
        _ => return None,
    })
}

pub(crate) fn led_target_from_c(v: u8) -> Option<LedTarget> {
    Some(match v {
        0 => LedTarget::Device,
        1 => LedTarget::Host,
        2 => LedTarget::Both,
        _ => return None,
    })
}

pub(crate) fn led_mode_from_c(v: u8) -> Option<LedMode> {
    Some(match v {
        0 => LedMode::Auto,
        1 => LedMode::Off,
        2 => LedMode::Solid,
        3 => LedMode::Blink,
        _ => return None,
    })
}

pub(crate) fn move_timing_from_c(v: u8) -> Option<MoveTiming> {
    Some(match v {
        0 => MoveTiming::Ride,
        1 => MoveTiming::Now,
        _ => return None,
    })
}

pub(crate) fn pending_motion_from_c(v: u8) -> Option<PendingMotion> {
    Some(match v {
        0 => PendingMotion::Keep,
        1 => PendingMotion::Flush,
        2 => PendingMotion::Discard,
        _ => return None,
    })
}

pub(crate) fn axis_from_c(v: u8) -> Option<Axis> {
    Some(match v {
        0 => Axis::X,
        1 => Axis::Y,
        2 => Axis::Wheel,
        3 => Axis::Pan,
        _ => return None,
    })
}

pub(crate) fn edge_from_c(v: u8) -> Option<medius::Edge> {
    Some(match v {
        0 => medius::Edge::Both,
        1 => medius::Edge::Press,
        2 => medius::Edge::Release,
        _ => return None,
    })
}

pub(crate) fn clip_action_from_c(v: u8) -> Option<medius::ClipAction> {
    Some(match v {
        0 => medius::ClipAction::Start,
        1 => medius::ClipAction::Stop,
        2 => medius::ClipAction::Pause,
        3 => medius::ClipAction::Resume,
        4 => medius::ClipAction::Restart,
        5 => medius::ClipAction::Toggle,
        _ => return None,
    })
}

#[cfg(feature = "mock")]
pub(crate) fn clip_state_from_c(v: u8) -> Option<ClipState> {
    Some(match v {
        0 => ClipState::Idle,
        1 => ClipState::Playing,
        2 => ClipState::Paused,
        3 => ClipState::Faulted,
        _ => return None,
    })
}

pub(crate) fn clock_domain_from_c(v: u8) -> Option<ClockDomain> {
    Some(match v {
        0 => ClockDomain::HostChip,
        1 => ClockDomain::DeviceChip,
        _ => return None,
    })
}

/// A crate [`RenderMode`] to its `MediusRenderMode`.
pub(crate) fn render_to_c(r: RenderMode) -> MediusRenderMode {
    match r {
        RenderMode::Off => MediusRenderMode::Off,
        RenderMode::Stock => MediusRenderMode::Stock,
        RenderMode::Despiked => MediusRenderMode::Despiked,
        RenderMode::Unsmoothed => MediusRenderMode::Unsmoothed,
    }
}

/// `(mode, hz)` to an [`EmitPace`]; `hz` matters only for `Fixed`.
pub(crate) fn emit_pace_from_c(mode: u8, hz: u16) -> Option<EmitPace> {
    Some(match mode {
        0 => EmitPace::Learned,
        1 => EmitPace::Interval,
        2 => EmitPace::Fixed(hz),
        _ => return None,
    })
}

pub(crate) fn motion_from_c(v: MediusMotion) -> Option<Motion> {
    Some(match v.kind {
        0 => Motion::Cursor { dx: v.dx, dy: v.dy },
        1 => Motion::Wheel(v.wheel),
        2 => Motion::Pan(v.pan),
        3 => Motion::Stick {
            stick: pad_stick_from_c(v.id)?,
            x: v.x,
            y: v.y,
        },
        4 => Motion::Trigger {
            trigger: pad_trigger_from_c(v.id.into())?,
            value: v.x,
        },
        5 => Motion::Gyro {
            x: v.x,
            y: v.y,
            z: v.z,
        },
        6 => Motion::Accel {
            x: v.x,
            y: v.y,
            z: v.z,
        },
        7 => Motion::Finger {
            finger: PadTouch::from_u16(v.id.into())?,
            x: v.x.try_into().ok()?,
            y: v.y.try_into().ok()?,
        },
        _ => return None,
    })
}

pub(crate) fn pad_stick_from_c(v: u8) -> Option<PadStick> {
    PadStick::ALL.get(usize::from(v)).copied()
}

pub(crate) fn pad_trigger_from_c(v: u16) -> Option<PadTrigger> {
    PadTrigger::ALL.get(usize::from(v)).copied()
}

// `MediusOutputTarget` to [`OutputTarget`]; `None` for a `kind` or id no constant names.
pub(crate) fn output_target_from_c(v: MediusOutputTarget) -> Option<OutputTarget> {
    Some(match v.kind {
        0 => PadMotor::from_u16(v.id)?.into(),
        1 => pad_trigger_from_c(v.id)?.into(),
        2 => PadLight::from_u16(v.id)?.into(),
        3 => KeyLight::from_u16(v.id)?.into(),
        _ => return None,
    })
}

// `MediusOutputValue` to [`OutputValue`]; `None` for a `kind` no constant names.
pub(crate) fn output_value_from_c(v: MediusOutputValue) -> Option<OutputValue> {
    Some(match v.kind {
        0 => OutputValue::Level(v.level),
        1 => OutputValue::On(nz(v.on)),
        2 => OutputValue::Colour(Rgb(v.r, v.g, v.b)),
        3 => OutputValue::Effect(TriggerEffect {
            kind: PadEffectKind::from_u8(v.effect.kind),
            start: v.effect.start,
            end: v.effect.end,
            strength: v.effect.strength,
            hz: v.effect.hz,
        }),
        _ => return None,
    })
}

impl From<Bearing> for MediusBearing {
    fn from(b: Bearing) -> Self {
        MediusBearing {
            window_ms: b
                .window
                .map_or(0, |d| d.as_millis().min(u16::MAX as u128) as u16),
            mode: match b.mode {
                BearingMode::PerAxis => MediusBearingMode::PerAxis,
                BearingMode::Vector => MediusBearingMode::Vector,
            },
        }
    }
}

/// A `MEDIUS_BLANKET_*` byte to a [`Blanket`], or `None` for an unnamed value.
pub(crate) fn blanket_from_c(v: u8) -> Option<Blanket> {
    Some(match v {
        0 => Blanket::Aim,
        1 => Blanket::Wheel,
        2 => Blanket::Buttons,
        3 => Blanket::Keys,
        4 => Blanket::Media,
        5 => Blanket::PadButtons,
        6 => Blanket::PadAxes,
        7 => Blanket::PadMotion,
        8 => Blanket::PadTouch,
        9 => Blanket::PadOutputs,
        10 => Blanket::KeyLights,
        _ => return None,
    })
}

impl From<MediusLogLevel> for LogLevel {
    fn from(v: MediusLogLevel) -> Self {
        match v {
            MediusLogLevel::Error => LogLevel::Error,
            MediusLogLevel::Warn => LogLevel::Warn,
            MediusLogLevel::Info => LogLevel::Info,
            MediusLogLevel::Debug => LogLevel::Debug,
            MediusLogLevel::Verbose => LogLevel::Verbose,
        }
    }
}

// `MediusLockTarget` to [`LockTarget`]; `None` for a `kind` no constant names, a `Usage` target
// whose id does not fit its class, or a controller id no constant names.
pub(crate) fn lock_target_to_medius(v: MediusLockTarget) -> Option<LockTarget> {
    Some(match v.kind {
        0 => LockTarget::Axis(Axis::X),
        1 => LockTarget::Axis(Axis::Y),
        2 => LockTarget::Axis(Axis::Wheel),
        3 => LockTarget::Axis(Axis::Pan),
        4 => LockTarget::Usage(input_to_medius(v.usage)?),
        5 => LockTarget::PadAxis(PadAxis::from_u16(v.id)?),
        6 => LockTarget::PadMotion(PadMotion::from_u16(v.id)?),
        7 => LockTarget::PadMotor(PadMotor::from_u16(v.id)?),
        8 => LockTarget::PadHaptic(PadHaptic::from_u16(v.id)?),
        9 => LockTarget::PadTouchAxis(PadTouchAxis::from_u16(v.id)?),
        10 => LockTarget::PadLight(PadLight::from_u16(v.id)?),
        11 => LockTarget::PadEffect(pad_trigger_from_c(v.id)?),
        _ => return None,
    })
}

// `MediusUsage` to a [`Usage`]; `None` for an unnamed `kind`, a button/key id above 255, a controller button
// or finger no constant names, or a keyboard light outside the LED usages.
pub(crate) fn input_to_medius(v: MediusUsage) -> Option<Usage> {
    Some(match Class::from_u8(v.kind)? {
        Class::Button => Usage::from(Button::from_id(u8::try_from(v.id).ok()?)),
        Class::Key => Usage::from(Key::new(u8::try_from(v.id).ok()?)),
        Class::Media => Usage::from(MediaKey::new(v.id)),
        Class::PadButton => Usage::from(PadButton::from_u16(v.id)?),
        Class::PadTouch => Usage::from(PadTouch::from_u16(v.id)?),
        Class::KeyLight => Usage::from(KeyLight::from_u16(v.id)?),
    })
}

pub(crate) fn usage_to_c(u: Usage) -> MediusUsage {
    MediusUsage {
        kind: u.class.as_u8(),
        id: u.id,
    }
}

fn lock_target_to_c(t: LockTarget) -> MediusLockTarget {
    match t {
        LockTarget::Axis(a) => axis_target(axis_lock_kind(a)),
        LockTarget::Usage(u) => usage_target(usage_to_c(u)),
        LockTarget::PadAxis(a) => pad_target(MediusLockTargetKind::PadAxis, a.as_u16()),
        LockTarget::PadMotion(m) => pad_target(MediusLockTargetKind::PadMotion, m.as_u16()),
        LockTarget::PadMotor(m) => pad_target(MediusLockTargetKind::PadMotor, m.as_u16()),
        LockTarget::PadHaptic(h) => pad_target(MediusLockTargetKind::PadHaptic, h.as_u16()),
        LockTarget::PadTouchAxis(a) => pad_target(MediusLockTargetKind::PadTouchAxis, a.as_u16()),
        LockTarget::PadLight(l) => pad_target(MediusLockTargetKind::PadLight, l.as_u16()),
        LockTarget::PadEffect(t) => pad_target(MediusLockTargetKind::PadEffect, t as u16),
    }
}

/// The `MediusLockTargetKind` naming an axis; total over [`Axis`], since the four axis kinds share
/// the `MediusAxis` values.
fn axis_lock_kind(a: Axis) -> MediusLockTargetKind {
    match a {
        Axis::X => MediusLockTargetKind::X,
        Axis::Y => MediusLockTargetKind::Y,
        Axis::Wheel => MediusLockTargetKind::Wheel,
        Axis::Pan => MediusLockTargetKind::Pan,
    }
}

pub(crate) fn blank_usage() -> MediusUsage {
    MediusUsage {
        kind: MediusClass::Button as u8,
        id: 0,
    }
}

fn axis_target(kind: MediusLockTargetKind) -> MediusLockTarget {
    pad_target(kind, 0)
}

pub(crate) fn usage_target(usage: MediusUsage) -> MediusLockTarget {
    MediusLockTarget {
        kind: MediusLockTargetKind::Usage as u8,
        usage,
        id: 0,
    }
}

pub(crate) fn pad_target(kind: MediusLockTargetKind, id: u16) -> MediusLockTarget {
    MediusLockTarget {
        kind: kind as u8,
        usage: blank_usage(),
        id,
    }
}

impl From<ChipFirmware> for MediusChipFirmware {
    fn from(c: ChipFirmware) -> Self {
        MediusChipFirmware {
            major: c.major,
            minor: c.minor,
            patch: c.patch,
            slot: c.slot,
            state: match c.state {
                ImageState::New => 0,
                ImageState::PendingVerify => 1,
                ImageState::Valid => 2,
                ImageState::Invalid => 3,
                ImageState::Aborted => 4,
                ImageState::Unknown(v) => v,
            },
        }
    }
}

impl From<FirmwareInfo> for MediusFirmwareInfo {
    fn from(f: FirmwareInfo) -> Self {
        MediusFirmwareInfo {
            device: f.device.into(),
            host_present: u8::from(f.host.is_some()),
            host: f
                .host
                .unwrap_or(ChipFirmware {
                    major: 0,
                    minor: 0,
                    patch: 0,
                    slot: 0xFF,
                    state: ImageState::Unknown(0xFF),
                })
                .into(),
            slot_size: f.slot_size,
            device_staged: u8::from(f.device_staged),
            host_staged: u8::from(f.host_staged),
        }
    }
}

impl From<Version> for MediusVersion {
    fn from(v: Version) -> Self {
        let mut name = [0 as c_char; MEDIUS_MAX_NAME];
        fill_cstr(&mut name, &v.name);
        MediusVersion {
            proto_ver: v.proto_ver,
            fw_major: v.fw_major,
            fw_minor: v.fw_minor,
            fw_patch: v.fw_patch,
            mac: v.mac,
            name,
        }
    }
}

impl From<Health> for MediusHealth {
    fn from(h: Health) -> Self {
        MediusHealth {
            link_up: b(h.link_up),
            mouse_attached: b(h.mouse_attached),
            clone_configured: b(h.clone_configured),
            injection_active: b(h.injection_active),
            rate_confident: b(h.rate_confident),
            lock_on: b(h.lock_on),
            catch_on: b(h.catch_on),
            kbd_attached: b(h.kbd_attached),
            rewrite_on: b(h.rewrite_on),
            patch_on: b(h.patch_on),
            transform_on: b(h.transform_on),
            pad_attached: b(h.pad_attached),
        }
    }
}

impl From<MouseCaps> for MediusMouseCaps {
    fn from(c: MouseCaps) -> Self {
        MediusMouseCaps {
            n_buttons: c.n_buttons,
            has_x: b(c.has_x),
            has_y: b(c.has_y),
            has_wheel: b(c.has_wheel),
            pan: b(c.pan),
            has_report_id: b(c.has_report_id),
            n_hid: c.n_hid,
        }
    }
}

impl From<KbdCaps> for MediusKbdCaps {
    fn from(c: KbdCaps) -> Self {
        MediusKbdCaps {
            n_keys: c.n_keys,
            nkro: b(c.nkro),
            has_consumer: b(c.has_consumer),
            has_system: b(c.has_system),
            has_report_id: b(c.has_report_id),
            lights: c.lights,
        }
    }
}

impl From<PadCaps> for MediusPadCaps {
    fn from(c: PadCaps) -> Self {
        MediusPadCaps {
            kind: c.kind.as_u8(),
            buttons: c.buttons,
            axes: c.axes,
            motion: c.motion,
            touch: c.touch,
            outputs: c.outputs,
        }
    }
}

impl From<Caps> for MediusCaps {
    fn from(c: Caps) -> Self {
        MediusCaps {
            mouse: c.mouse.into(),
            keyboard: c.keyboard.into(),
            mouse_change_driven: b(c.mouse_change_driven),
            kbd_change_driven: b(c.kbd_change_driven),
            pad: c.pad.into(),
        }
    }
}

impl From<DeviceInfo> for MediusDeviceInfo {
    fn from(m: DeviceInfo) -> Self {
        let mut product = [0 as c_char; MEDIUS_MAX_PRODUCT];
        fill_cstr(&mut product, &m.product);
        MediusDeviceInfo {
            vid: m.vid,
            pid: m.pid,
            bcd_device: m.bcd_device,
            bcd_usb: m.bcd_usb,
            has_serial: b(m.has_serial),
            has_bos: b(m.has_bos),
            kind: kind_to_c(m.kind),
            product,
        }
    }
}

impl From<Rate> for MediusRate {
    fn from(r: Rate) -> Self {
        MediusRate {
            native_period_us: r.native_period_us,
            poll_period_us: r.poll_period_us,
            confident: b(r.confident),
            change_driven: b(r.change_driven),
        }
    }
}

impl From<Stats> for MediusStats {
    fn from(s: Stats) -> Self {
        MediusStats {
            inject_emits: s.inject_emits,
            tx_drops: s.tx_drops,
            tx_merges: s.tx_merges,
            tx_maxdepth: s.tx_maxdepth,
            tx_wedges: s.tx_wedges,
            wakeups: s.wakeups,
            reset_count: s.reset_count,
            config_count: s.config_count,
            link_rx_drops: s.link_rx_drops,
            host_rx_drops: s.host_rx_drops,
            relay_drops: s.relay_drops,
            session: s.session,
            host_restarts: s.host_restarts,
            audio_in_drops: s.audio_in_drops,
            audio_out_drops: s.audio_out_drops,
        }
    }
}

impl From<Locks> for MediusLocks {
    fn from(l: Locks) -> Self {
        let blank = MediusLockEntry {
            target: axis_target(MediusLockTargetKind::X),
            is_blanket: false,
            direction: MediusDirection::Both as u8,
            scale: MEDIUS_LOCK_SCALE_PASS,
        };
        let mut out = MediusLocks {
            n: 0,
            entries: [blank; MEDIUS_MAX_LOCKS],
        };
        for e in l.entries() {
            if out.n as usize >= MEDIUS_MAX_LOCKS {
                break;
            }
            let (target, is_blanket) = match e.scope {
                LockScope::Blanket(class) => {
                    let usage = MediusUsage {
                        kind: class.as_u8(),
                        id: 0,
                    };
                    (usage_target(usage), true)
                }
                LockScope::Target(t) => (lock_target_to_c(t), false),
            };
            out.entries[out.n as usize] = MediusLockEntry {
                target,
                is_blanket,
                direction: e.direction.as_u8(),
                scale: e.scale,
            };
            out.n += 1;
        }
        out
    }
}

fn clock_domain_to_c(d: ClockDomain) -> MediusClockDomain {
    match d {
        ClockDomain::HostChip => MediusClockDomain::HostChip,
        ClockDomain::DeviceChip => MediusClockDomain::DeviceChip,
    }
}

/// A [`CatchFilter`] to the C struct, wildcards resolved to their sentinels.
pub(crate) fn catch_filter_to_c(f: CatchFilter) -> MediusCatchFilter {
    let (class, id) = f.wire();
    MediusCatchFilter {
        class,
        id,
        direction: f.direction().as_u8(),
        capture: f.capture().as_u8(),
    }
}

// The C struct back to a [`CatchFilter`]; `None` for an unknown class or direction, or the wildcard
// class with a real id.
pub(crate) fn catch_filter_from_c(f: MediusCatchFilter) -> Option<CatchFilter> {
    CatchFilter::from_wire(f.class, f.id, f.direction, f.capture)
}

fn pad_axes(sticks: [i16; 4], triggers: [u16; 2]) -> MediusPadAxisEvent {
    MediusPadAxisEvent {
        left_x: sticks[0],
        left_y: sticks[1],
        right_x: sticks[2],
        right_y: sticks[3],
        left_trigger: triggers[0],
        right_trigger: triggers[1],
    }
}

fn pad_motion(gyro: [i32; 3], accel: [i32; 3]) -> MediusPadMotionEvent {
    MediusPadMotionEvent {
        gyro_x: gyro[0],
        gyro_y: gyro[1],
        gyro_z: gyro[2],
        accel_x: accel[0],
        accel_y: accel[1],
        accel_z: accel[2],
    }
}

fn pad_touch(finger: PadTouch, down: bool, at: Touch) -> MediusPadTouchEvent {
    MediusPadTouchEvent {
        finger: finger.as_u16() as u8,
        down: b(down),
        x: at.x,
        y: at.y,
    }
}

fn pad_output(e: PadOutputEvent) -> MediusPadOutputEvent {
    let mut out = MediusPadOutputEvent {
        output: e.output().as_u16() as u8,
        level: 0,
        duration_ms: 0,
        r: 0,
        g: 0,
        b: 0,
        effect: MediusPadEffect {
            kind: MediusPadEffectKind::Off as u8,
            start: 0,
            end: 0,
            strength: 0,
            hz: 0,
            raw: [0; MEDIUS_PAD_EFFECT_BYTES],
        },
    };
    match e.value {
        PadOutputValue::Motor {
            level, duration, ..
        } => {
            out.level = level;
            // The box counts to 65534 ms, one short of the sentinel.
            out.duration_ms = duration.map_or(MEDIUS_PAD_DURATION_NONE, |d| d.as_millis() as u16);
        }
        PadOutputValue::Haptic { peak, .. } => out.level = peak,
        PadOutputValue::Effect { effect, .. } => {
            let PadEffect {
                kind,
                start,
                end,
                strength,
                hz,
                raw,
            } = effect;
            out.effect = MediusPadEffect {
                kind: kind.as_u8(),
                start,
                end,
                strength,
                hz,
                raw,
            };
        }
        PadOutputValue::Colour(Rgb(r, g, b)) => (out.r, out.g, out.b) = (r, g, b),
        PadOutputValue::Player(level)
        | PadOutputValue::Mute(level)
        | PadOutputValue::Guide(level) => out.level = level.into(),
    }
    out
}

#[cfg(feature = "mock")]
pub(crate) fn pad_axes_from_c(ts_us: u32, e: MediusPadAxisEvent) -> PadAxisEvent {
    PadAxisEvent {
        ts_us,
        clock: ClockDomain::HostChip,
        left_x: e.left_x,
        left_y: e.left_y,
        right_x: e.right_x,
        right_y: e.right_y,
        left_trigger: e.left_trigger,
        right_trigger: e.right_trigger,
    }
}

#[cfg(feature = "mock")]
pub(crate) fn pad_motion_from_c(ts_us: u32, e: MediusPadMotionEvent) -> PadMotionEvent {
    PadMotionEvent {
        ts_us,
        clock: ClockDomain::HostChip,
        gyro_x: e.gyro_x,
        gyro_y: e.gyro_y,
        gyro_z: e.gyro_z,
        accel_x: e.accel_x,
        accel_y: e.accel_y,
        accel_z: e.accel_z,
    }
}

/// The C struct back to a [`PadTouchEvent`]; `None` for a `finger` no constant names.
#[cfg(feature = "mock")]
pub(crate) fn pad_touch_from_c(ts_us: u32, e: MediusPadTouchEvent) -> Option<PadTouchEvent> {
    Some(PadTouchEvent {
        ts_us,
        clock: ClockDomain::HostChip,
        finger: PadTouch::from_u16(e.finger.into())?,
        down: nz(e.down),
        at: Touch::at(e.x, e.y),
    })
}

/// The C struct back to a [`PadOutputEvent`]; `None` for an `output` no constant names.
#[cfg(feature = "mock")]
pub(crate) fn pad_output_from_c(ts_us: u32, e: MediusPadOutputEvent) -> Option<PadOutputEvent> {
    let motor = |motor| PadOutputValue::Motor {
        motor,
        level: e.level,
        duration: (e.duration_ms != MEDIUS_PAD_DURATION_NONE)
            .then(|| Duration::from_millis(e.duration_ms.into())),
    };
    let haptic = |haptic| PadOutputValue::Haptic {
        haptic,
        peak: e.level,
    };
    let effect = |trigger| PadOutputValue::Effect {
        trigger,
        effect: PadEffect {
            kind: PadEffectKind::from_u8(e.effect.kind),
            start: e.effect.start,
            end: e.effect.end,
            strength: e.effect.strength,
            hz: e.effect.hz,
            raw: e.effect.raw,
        },
    };
    let light = |value: fn(u8) -> PadOutputValue| u8::try_from(e.level).ok().map(value);
    let value = match PadOutput::from_u16(e.output.into())? {
        PadOutput::MotorLow => motor(PadMotor::Low),
        PadOutput::MotorHigh => motor(PadMotor::High),
        PadOutput::MotorLeftTrigger => motor(PadMotor::LeftTrigger),
        PadOutput::MotorRightTrigger => motor(PadMotor::RightTrigger),
        PadOutput::HapticLeft => haptic(PadHaptic::Left),
        PadOutput::HapticRight => haptic(PadHaptic::Right),
        PadOutput::EffectLeft => effect(PadTrigger::Left),
        PadOutput::EffectRight => effect(PadTrigger::Right),
        PadOutput::LightColour => PadOutputValue::Colour(Rgb(e.r, e.g, e.b)),
        PadOutput::LightPlayer => light(PadOutputValue::Player)?,
        PadOutput::LightMute => light(PadOutputValue::Mute)?,
        PadOutput::LightGuide => light(PadOutputValue::Guide)?,
    };
    Some(PadOutputEvent {
        ts_us,
        clock: ClockDomain::DeviceChip,
        value,
    })
}

// A decoded [`InputEvent`] to the C struct, unused fields zeroed so `dx` on a press reads 0.
pub(crate) fn input_event_to_c(e: InputEvent) -> MediusInputEvent {
    let mut out = MediusInputEvent {
        kind: MediusInputKind::Press,
        ts_us: e.ts_us,
        clock: clock_domain_to_c(e.clock),
        usage: blank_usage(),
        dx: 0,
        dy: 0,
        dz: 0,
        pan: 0,
        pad_axes: pad_axes([0; 4], [0; 2]),
        pad_motion: pad_motion([0; 3], [0; 3]),
        pad_touch: pad_touch(PadTouch::First, false, Touch::default()),
    };
    match e.input {
        Input::Press(u) => out.usage = usage_to_c(u),
        Input::Release(u) => {
            out.kind = MediusInputKind::Release;
            out.usage = usage_to_c(u);
        }
        Input::Motion { dx, dy, dz, pan } => {
            out.kind = MediusInputKind::Motion;
            (out.dx, out.dy, out.dz, out.pan) = (dx, dy, dz, pan);
        }
        Input::PadAxes {
            left_x,
            left_y,
            right_x,
            right_y,
            left_trigger,
            right_trigger,
        } => {
            out.kind = MediusInputKind::PadAxes;
            out.pad_axes = pad_axes(
                [left_x, left_y, right_x, right_y],
                [left_trigger, right_trigger],
            );
        }
        Input::PadMotion {
            gyro_x,
            gyro_y,
            gyro_z,
            accel_x,
            accel_y,
            accel_z,
        } => {
            out.kind = MediusInputKind::PadMotion;
            out.pad_motion = pad_motion([gyro_x, gyro_y, gyro_z], [accel_x, accel_y, accel_z]);
        }
        Input::PadTouch { finger, down, at } => {
            out.kind = MediusInputKind::PadTouch;
            out.pad_touch = pad_touch(finger, down, at);
        }
    }
    out
}

fn clock_estimate_to_c(c: ClockEstimate) -> MediusClockEstimate {
    MediusClockEstimate {
        offset_us: c.offset_us,
        rate_ppb: c.rate_ppb.unwrap_or(MEDIUS_CLOCK_RATE_NONE),
        delay_us: c.delay_us,
        // Saturate one short of the sentinel so a real age can never read as "no estimate".
        age_ms: c.age.map_or(MEDIUS_CLOCK_AGE_NONE, |d| {
            d.as_millis().min(MEDIUS_CLOCK_AGE_NONE as u128 - 1) as u32
        }),
    }
}

fn clock_estimate_from_c(c: MediusClockEstimate) -> ClockEstimate {
    ClockEstimate {
        offset_us: c.offset_us,
        rate_ppb: (c.rate_ppb != MEDIUS_CLOCK_RATE_NONE).then_some(c.rate_ppb),
        delay_us: c.delay_us,
        age: (c.age_ms != MEDIUS_CLOCK_AGE_NONE).then(|| Duration::from_millis(c.age_ms as u64)),
    }
}

impl From<CatchState> for MediusCatchState {
    fn from(c: CatchState) -> Self {
        let blank = MediusCatchEntry {
            filter: catch_filter_to_c(CatchFilter::everything()),
            dropped: 0,
        };
        let mut entries = [blank; MEDIUS_MAX_CATCH_ENTRIES];
        let n = c.entries.len().min(MEDIUS_MAX_CATCH_ENTRIES);
        for (slot, e) in entries.iter_mut().zip(c.entries.iter()).take(n) {
            *slot = MediusCatchEntry {
                filter: catch_filter_to_c(e.filter),
                dropped: e.dropped,
            };
        }
        MediusCatchState {
            table_full: b(c.table_full),
            dropped: c.dropped,
            clock: clock_estimate_to_c(c.clock),
            n: n as u16,
            entries,
        }
    }
}

impl From<ImperfectStatus> for MediusImperfectStatus {
    fn from(s: ImperfectStatus) -> Self {
        MediusImperfectStatus {
            allowed: b(s.allowed),
            over_capacity: b(s.over_capacity),
            clone_imperfect: b(s.clone_imperfect),
        }
    }
}

// Advanced control layer (§3.14): raw injection, control transfers, rewrite rules, descriptor
// patches.

// A read-only byte slice from a caller pointer and length.
pub(crate) unsafe fn opt_slice<'a>(ptr: *const u8, len: usize) -> Option<&'a [u8]> {
    if len == 0 {
        Some(&[])
    } else if ptr.is_null() {
        None
    } else {
        Some(unsafe { std::slice::from_raw_parts(ptr, len) })
    }
}

/// A [`Setup`] from its C mirror. Every field is raw, so this never fails.
pub(crate) fn setup_from_c(c: MediusSetup) -> Setup {
    Setup {
        request_type: c.request_type,
        request: c.request,
        value: c.value,
        index: c.index,
        length: c.length,
    }
}

impl From<&TransferOutcome> for MediusTransferOutcome {
    fn from(o: &TransferOutcome) -> Self {
        MediusTransferOutcome {
            status: o.status.as_u8(),
            stage: o.stage.as_u8(),
            len: o.data.len(),
        }
    }
}

// `len` bytes of a match or mask array, zero-filled past its end so the length checks see the
// declared length.
fn match_field(bytes: &[u8], len: u16) -> Vec<u8> {
    let len = len as usize;
    let mut v = bytes[..len.min(bytes.len())].to_vec();
    v.resize(len, 0);
    v
}

// A `MediusRewriteRule` to a [`RewriteRule`]; `None` for a class, action or direction byte no
// constant names.
pub(crate) fn rewrite_rule_from_c(c: &MediusRewriteRule) -> Option<RewriteRule> {
    let pl = (c.payload_len as usize).min(MEDIUS_MAX_DEV_PAYLOAD);
    Some(RewriteRule {
        class: RewriteClass::from_u8(c.class)?,
        id: c.id,
        direction: Direction::from_u8(c.direction)?,
        action: RewriteAction::from_u8(c.action)?,
        offset: c.offset,
        match_bytes: match_field(&c.match_bytes, c.match_len),
        mask: match_field(&c.mask, c.mask_len),
        payload: c.payload[..pl].to_vec(),
    })
}

impl From<RewriteRule> for MediusRewriteRule {
    fn from(r: RewriteRule) -> Self {
        let mut match_bytes = [0u8; MEDIUS_MAX_REWRITE_MATCH];
        let ml = r.match_bytes.len().min(MEDIUS_MAX_REWRITE_MATCH);
        match_bytes[..ml].copy_from_slice(&r.match_bytes[..ml]);
        let mut mask = [0u8; MEDIUS_MAX_REWRITE_MATCH];
        let msl = r.mask.len().min(MEDIUS_MAX_REWRITE_MATCH);
        mask[..msl].copy_from_slice(&r.mask[..msl]);
        let mut payload = [0u8; MEDIUS_MAX_DEV_PAYLOAD];
        let pl = r.payload.len().min(MEDIUS_MAX_DEV_PAYLOAD);
        payload[..pl].copy_from_slice(&r.payload[..pl]);
        MediusRewriteRule {
            class: r.class.as_u8(),
            id: r.id,
            direction: r.direction.as_u8(),
            action: r.action.as_u8(),
            offset: r.offset,
            match_len: ml as u16,
            mask_len: msl as u16,
            payload_len: pl as u16,
            match_bytes,
            mask,
            payload,
        }
    }
}

fn rewrite_entry_to_c(e: &RewriteEntry) -> MediusRewriteEntry {
    MediusRewriteEntry {
        class: e.class.as_u8(),
        id: e.id,
        direction: e.direction.as_u8(),
        action: e.action.as_u8(),
        match_len: e.match_len,
        offset: e.offset,
        payload_len: e.payload_len,
        hits: e.hits,
    }
}

impl From<RewriteTable> for MediusRewriteTable {
    fn from(t: RewriteTable) -> Self {
        let blank = MediusRewriteEntry {
            class: 0,
            id: 0,
            direction: 0,
            action: 0,
            match_len: 0,
            offset: 0,
            payload_len: 0,
            hits: 0,
        };
        let mut entries = [blank; MEDIUS_MAX_REWRITE_ENTRIES];
        let n = t.entries.len().min(MEDIUS_MAX_REWRITE_ENTRIES);
        for (slot, e) in entries.iter_mut().zip(t.entries.iter()).take(n) {
            *slot = rewrite_entry_to_c(e);
        }
        MediusRewriteTable {
            table_full: b(t.table_full),
            generation: t.generation,
            n: n as u16,
            entries,
        }
    }
}

// A `MediusPatch` to a [`Patch`]; `None` for a section byte no constant names and for the
// `APPLY`/`CLEAR` verbs.
pub(crate) fn patch_from_c(c: &MediusPatch) -> Option<Patch> {
    let n = (c.len as usize).min(MEDIUS_MAX_DEV_PAYLOAD);
    Some(Patch {
        section: PatchSection::from_u8(c.section)?,
        cfg: c.cfg,
        index: c.index,
        offset: c.offset,
        bytes: c.bytes[..n].to_vec(),
    })
}

impl From<Patch> for MediusPatch {
    fn from(p: Patch) -> Self {
        let mut bytes = [0u8; MEDIUS_MAX_DEV_PAYLOAD];
        let n = p.bytes.len().min(MEDIUS_MAX_DEV_PAYLOAD);
        bytes[..n].copy_from_slice(&p.bytes[..n]);
        MediusPatch {
            section: p.section.as_u8(),
            cfg: p.cfg,
            index: p.index,
            offset: p.offset,
            len: n as u16,
            bytes,
        }
    }
}

fn patch_entry_to_c(e: &PatchEntry) -> MediusPatchEntry {
    MediusPatchEntry {
        section: e.section.as_u8(),
        cfg: e.cfg,
        index: e.index,
        offset: e.offset,
        len: e.len,
    }
}

impl From<PatchSet> for MediusPatchSet {
    fn from(s: PatchSet) -> Self {
        let blank = MediusPatchEntry {
            section: 0,
            cfg: 0,
            index: 0,
            offset: 0,
            len: 0,
        };
        let mut entries = [blank; MEDIUS_MAX_PATCH_ENTRIES];
        let n = s.entries.len().min(MEDIUS_MAX_PATCH_ENTRIES);
        for (slot, e) in entries.iter_mut().zip(s.entries.iter()).take(n) {
            *slot = patch_entry_to_c(e);
        }
        MediusPatchSet {
            applied: b(s.applied),
            pending: b(s.pending),
            refused: b(s.refused),
            table_full: b(s.table_full),
            n: n as u16,
            entries,
        }
    }
}

// A `MediusTransform` to a [`Transform`]; `None` for an op, source or dest byte no constant names.
// Transforms address controls as locks do, so both cross as a `MediusLockTarget`.
pub(crate) fn transform_from_c(c: &MediusTransform) -> Option<Transform> {
    Some(Transform {
        op: TransformOp::from_u8(c.op)?,
        source: lock_target_to_medius(c.source)?,
        dest: lock_target_to_medius(c.dest)?,
        level: c.level,
        amount: c.amount,
    })
}

fn transform_to_c(t: &Transform) -> MediusTransform {
    MediusTransform {
        op: t.op.as_u8(),
        source: lock_target_to_c(t.source),
        dest: lock_target_to_c(t.dest),
        level: t.level,
        amount: t.amount,
    }
}

impl From<Transforms> for MediusTransforms {
    fn from(t: Transforms) -> Self {
        let blank = MediusTransform {
            op: 0,
            source: axis_target(MediusLockTargetKind::X),
            dest: axis_target(MediusLockTargetKind::X),
            level: 0,
            amount: 0,
        };
        let mut entries = [blank; MEDIUS_MAX_TRANSFORM_ENTRIES];
        let n = t.entries.len().min(MEDIUS_MAX_TRANSFORM_ENTRIES);
        for (slot, e) in entries.iter_mut().zip(t.entries.iter()).take(n) {
            *slot = transform_to_c(e);
        }
        MediusTransforms {
            table_full: b(t.table_full),
            n: n as u16,
            entries,
        }
    }
}

fn clip_state_to_c(s: ClipState) -> u8 {
    let s = match s {
        ClipState::Idle => MediusClipState::Idle,
        ClipState::Playing => MediusClipState::Playing,
        ClipState::Paused => MediusClipState::Paused,
        ClipState::Faulted => MediusClipState::Faulted,
    };
    s as u8
}

// Out structs are zeroed whole, then written field by field, so every byte a caller reads is
// defined, padding included.
fn write_usage(dst: &mut MediusUsage, u: Usage) {
    dst.kind = u.class.as_u8();
    dst.id = u.id;
}

// Write `s` to `*out`, which must be valid for a write of one `MediusClipStatus`.
pub(crate) unsafe fn clip_status_to_c(s: &ClipStatus, out: *mut MediusClipStatus) {
    unsafe { std::ptr::write_bytes(out, 0, 1) };
    let c = unsafe { &mut *out };
    c.state = clip_state_to_c(s.state);
    c.free = s.free;
    c.total = s.total;
    c.played = s.played;
    c.ticks = s.ticks;
    c.underruns = s.underruns;
    c.overruns = s.overruns;
    c.seq_gaps = s.seq_gaps;
    c.xfers = s.xfers;
    c.xfer_errs = s.xfer_errs;
    c.gated = s.gated;
    c.held_n = s.held.len().min(MEDIUS_MAX_USAGES) as u16;
    for (slot, u) in c.held.iter_mut().zip(&s.held) {
        write_usage(slot, *u);
    }
}

pub(crate) fn traffic_class_from_c(v: u8) -> Option<TrafficClass> {
    TrafficClass::try_from(CatchClass::from_u8(v)?).ok()
}

// A `MediusClipPacketTrigger`'s `(class, id, direction, match, mask)` key, as a trigger driving
// `action`; `None` for a class or direction byte no constant names.
fn clip_packet_key_from_c(
    c: &MediusClipPacketTrigger,
    action: medius::ClipAction,
) -> Option<ClipPacketTrigger> {
    Some(
        ClipPacketTrigger::new(
            traffic_class_from_c(c.class)?,
            c.id,
            Direction::from_u8(c.direction)?,
            action,
        )
        .matching(
            match_field(&c.match_bytes, c.match_len),
            match_field(&c.mask, c.mask_len),
        ),
    )
}

// A `MediusClipPacketTrigger` to a [`ClipPacketTrigger`]; `None` for a class, direction or action
// byte no constant names. `hits` is filled by the read-back; bind does not send it.
pub(crate) fn clip_packet_trigger_from_c(c: &MediusClipPacketTrigger) -> Option<ClipPacketTrigger> {
    let mut t = clip_packet_key_from_c(c, clip_action_from_c(c.action)?)?;
    t.consume = c.consume != 0;
    t.once_per_run = c.once_per_run != 0;
    t.selector_len = c.selector_len;
    Some(t)
}

// The trigger `medius_clip_unbind_packet` removes: the key alone, whatever the other bytes hold.
pub(crate) fn clip_packet_unbind_from_c(c: &MediusClipPacketTrigger) -> Option<ClipPacketTrigger> {
    clip_packet_key_from_c(c, medius::ClipAction::Start)
}

// Write `e` into `c`, a zeroed slot. The lengths are at most the array's.
fn write_clip_packet_trigger(c: &mut MediusClipPacketTrigger, e: &ClipPacketTriggerEntry) {
    let t = &e.trigger;
    let ml = t.match_bytes.len().min(MEDIUS_MAX_PKT_MATCH);
    c.match_bytes[..ml].copy_from_slice(&t.match_bytes[..ml]);
    let msl = t.mask.len().min(MEDIUS_MAX_PKT_MATCH);
    c.mask[..msl].copy_from_slice(&t.mask[..msl]);
    c.class = t.class.as_u8();
    c.id = t.id;
    c.direction = t.direction.as_u8();
    c.action = clip_action_to_c(t.action);
    c.consume = b(t.consume);
    c.once_per_run = b(t.once_per_run);
    c.selector_len = t.selector_len;
    c.match_len = ml as u16;
    c.mask_len = msl as u16;
    c.hits = e.hits;
}

// Write `s` to `*out`, which must be valid for one `MediusClipSettings` write: autolock as a
// bitmask, packet triggers into their fixed array. A slot past `packet_n` reads zero.
pub(crate) unsafe fn clip_settings_to_c(s: &medius::ClipSettings, out: *mut MediusClipSettings) {
    unsafe { std::ptr::write_bytes(out, 0, 1) };
    let c = unsafe { &mut *out };
    c.autolock_bits = s.autolock.iter().fold(0, |m, &b| m | blanket_bit(b));
    c.loop_ = b(s.loop_);
    c.retain = b(s.retain);
    c.finalized = b(s.finalized);
    c.ride = b(s.ride);
    c.packet_n = s.packet_triggers.len().min(MEDIUS_CLIP_PKT_TRIG_MAX) as u8;
    for (slot, e) in c.packet_triggers.iter_mut().zip(&s.packet_triggers) {
        write_clip_packet_trigger(slot, e);
    }
}

fn edge_to_c(e: medius::Edge) -> u8 {
    let e = match e {
        medius::Edge::Both => MediusEdge::Both,
        medius::Edge::Press => MediusEdge::Press,
        medius::Edge::Release => MediusEdge::Release,
    };
    e as u8
}

pub(crate) fn clip_action_to_c(a: medius::ClipAction) -> u8 {
    let a = match a {
        medius::ClipAction::Start => MediusClipAction::Start,
        medius::ClipAction::Stop => MediusClipAction::Stop,
        medius::ClipAction::Pause => MediusClipAction::Pause,
        medius::ClipAction::Resume => MediusClipAction::Resume,
        medius::ClipAction::Restart => MediusClipAction::Restart,
        medius::ClipAction::Toggle => MediusClipAction::Toggle,
    };
    a as u8
}

fn blanket_bit(b: Blanket) -> u16 {
    let bit = match b {
        Blanket::Aim => MediusBlanket::Aim,
        Blanket::Wheel => MediusBlanket::Wheel,
        Blanket::Buttons => MediusBlanket::Buttons,
        Blanket::Keys => MediusBlanket::Keys,
        Blanket::Media => MediusBlanket::Media,
        Blanket::PadButtons => MediusBlanket::PadButtons,
        Blanket::PadAxes => MediusBlanket::PadAxes,
        Blanket::PadMotion => MediusBlanket::PadMotion,
        Blanket::PadTouch => MediusBlanket::PadTouch,
        Blanket::PadOutputs => MediusBlanket::PadOutputs,
        Blanket::KeyLights => MediusBlanket::KeyLights,
    };
    1 << bit as u16
}

/// The groups of a scope of `1 << MEDIUS_BLANKET_*` bits, or `None` with a bit no group has.
pub(crate) fn blankets_from_bits(bits: u16) -> Option<Vec<Blanket>> {
    (0..16)
        .filter(|i| bits >> i & 1 != 0)
        .map(blanket_from_c)
        .collect()
}

fn bus_event_kind_from_c(v: u16) -> Option<BusEventKind> {
    Some(match v {
        0 => BusEventKind::Reset,
        1 => BusEventKind::Suspend,
        2 => BusEventKind::Resume,
        3 => BusEventKind::Configured,
        4 => BusEventKind::Deconfigured,
        5 => BusEventKind::SetInterface,
        6 => BusEventKind::DeviceAttached,
        7 => BusEventKind::DeviceDetached,
        8 => BusEventKind::CloneUp,
        9 => BusEventKind::CloneDown,
        _ => return None,
    })
}

// `MediusClipSource` to a [`ClipSource`]; `None` for a `kind`, usage or id no constant names. A usage id of
// `MEDIUS_CATCH_ID_ANY` is any usage of its class.
pub(crate) fn clip_source_from_c(v: MediusClipSource) -> Option<ClipSource> {
    Some(match v.kind {
        0 if v.usage.id == MEDIUS_CATCH_ID_ANY => {
            Usage::new(Class::from_u8(v.usage.kind)?, v.usage.id).into()
        }
        0 => input_to_medius(v.usage)?.into(),
        1 => Axis::from_u16(v.id)?.into(),
        2 => PadAxis::from_u16(v.id)?.into(),
        3 => PadMotion::from_u16(v.id)?.into(),
        4 => PadTouchAxis::from_u16(v.id)?.into(),
        5 => PadOutput::from_u16(v.id)?.into(),
        6 => bus_event_kind_from_c(v.id)?.into(),
        _ => return None,
    })
}

fn clip_source_to_c(s: ClipSource) -> MediusClipSource {
    let kind = match s {
        ClipSource::Usage(u) => return usage_source(usage_to_c(u)),
        ClipSource::Axis(_) => MediusClipSourceKind::Axis,
        ClipSource::PadAxis(_) => MediusClipSourceKind::PadAxis,
        ClipSource::PadMotion(_) => MediusClipSourceKind::PadMotion,
        ClipSource::PadTouchAxis(_) => MediusClipSourceKind::PadTouchAxis,
        ClipSource::PadOutput(_) => MediusClipSourceKind::PadOutput,
        ClipSource::Bus(_) => MediusClipSourceKind::Bus,
    };
    control_source(kind, s.class_id().1)
}

pub(crate) fn usage_source(usage: MediusUsage) -> MediusClipSource {
    MediusClipSource {
        kind: MediusClipSourceKind::Usage as u8,
        usage,
        id: 0,
    }
}

pub(crate) fn control_source(kind: MediusClipSourceKind, id: u16) -> MediusClipSource {
    MediusClipSource {
        kind: kind as u8,
        usage: blank_usage(),
        id,
    }
}

// `MediusClipTrigger` to a [`ClipTrigger`]; `None` for a source, edge or action no constant names.
pub(crate) fn clip_trigger_from_c(c: &MediusClipTrigger) -> Option<ClipTrigger> {
    Some(ClipTrigger {
        on: clip_source_from_c(c.on)?,
        edge: edge_from_c(c.edge)?,
        action: clip_action_from_c(c.action)?,
        level: c.level,
        consume: nz(c.consume),
        once_per_run: nz(c.once_per_run),
    })
}

// Write `triggers` to `*out`, which must be valid for a write of one `MediusClipTriggers`.
pub(crate) unsafe fn clip_triggers_to_c(triggers: &[ClipTrigger], out: *mut MediusClipTriggers) {
    unsafe { std::ptr::write_bytes(out, 0, 1) };
    let out = unsafe { &mut *out };
    for (slot, t) in out.entries.iter_mut().zip(triggers) {
        let on = clip_source_to_c(t.on);
        slot.on.kind = on.kind;
        slot.on.usage.kind = on.usage.kind;
        slot.on.usage.id = on.usage.id;
        slot.on.id = on.id;
        slot.level = t.level;
        slot.edge = edge_to_c(t.edge);
        slot.action = clip_action_to_c(t.action);
        slot.consume = b(t.consume);
        slot.once_per_run = b(t.once_per_run);
        out.n += 1;
    }
}

// The inverse; an entry [`clip_trigger_from_c`] doesn't take is dropped.
#[cfg(feature = "mock")]
pub(crate) fn clip_triggers_from_c(c: &MediusClipTriggers) -> Vec<ClipTrigger> {
    c.entries[..usize::from(c.n).min(MEDIUS_CLIP_TRIG_MAX)]
        .iter()
        .filter_map(clip_trigger_from_c)
        .collect()
}

// Clip settings from the C struct, the inverse of [`clip_settings_to_c`].
#[cfg(feature = "mock")]
pub(crate) fn clip_settings_from_c(c: &MediusClipSettings) -> medius::ClipSettings {
    let packet_n = (c.packet_n as usize).min(MEDIUS_CLIP_PKT_TRIG_MAX);
    let packet_triggers = c.packet_triggers[..packet_n]
        .iter()
        .filter_map(|t| {
            Some(ClipPacketTriggerEntry {
                trigger: clip_packet_trigger_from_c(t)?,
                hits: t.hits,
            })
        })
        .collect();
    medius::ClipSettings {
        autolock: (0..16)
            .filter(|i| c.autolock_bits >> i & 1 != 0)
            .filter_map(blanket_from_c)
            .collect(),
        loop_: c.loop_ != 0,
        retain: c.retain != 0,
        finalized: c.finalized != 0,
        ride: c.ride != 0,
        packet_triggers,
    }
}

/// The C struct back to a [`ClipStatus`]; `None` for a `state` no constant names.
#[cfg(feature = "mock")]
pub(crate) fn clip_status_from_c(s: MediusClipStatus) -> Option<ClipStatus> {
    let n = (s.held_n as usize).min(MEDIUS_MAX_USAGES);
    let held = s.held[..n]
        .iter()
        .filter_map(|&u| input_to_medius(u))
        .collect();
    Some(ClipStatus {
        state: clip_state_from_c(s.state)?,
        free: s.free,
        total: s.total,
        played: s.played,
        ticks: s.ticks,
        underruns: s.underruns,
        overruns: s.overruns,
        seq_gaps: s.seq_gaps,
        xfers: s.xfers,
        xfer_errs: s.xfer_errs,
        gated: s.gated,
        held,
    })
}

impl From<EmitPaceStatus> for MediusEmitPaceStatus {
    fn from(s: EmitPaceStatus) -> Self {
        let (mode, fixed_hz) = match s.mode {
            EmitPace::Learned => (MediusEmitMode::Learned, 0),
            EmitPace::Interval => (MediusEmitMode::Interval, 0),
            EmitPace::Fixed(hz) => (MediusEmitMode::Fixed, hz),
        };
        MediusEmitPaceStatus {
            mode,
            fixed_hz,
            resolved_hz: s.resolved_hz,
            force_hz: s.force_hz.unwrap_or(0),
            advertised_hz: s.advertised_hz,
            force_active: s.force_active as u8,
        }
    }
}

impl From<RenderStatus> for MediusRenderStatus {
    fn from(s: RenderStatus) -> Self {
        MediusRenderStatus {
            mode: render_to_c(s.mode),
            full: s.full as u8,
            ready: s.ready as u8,
        }
    }
}

impl From<SpreadStatus> for MediusSpreadStatus {
    fn from(s: SpreadStatus) -> Self {
        MediusSpreadStatus {
            percent: s.percent,
            span_us: s.span_us,
        }
    }
}

impl From<CountersSnapshot> for MediusCountersSnapshot {
    fn from(c: CountersSnapshot) -> Self {
        MediusCountersSnapshot {
            frames_tx: c.frames_tx,
            frames_rx: c.frames_rx,
            crc_drops: c.crc_drops,
            reconnects: c.reconnects,
            restarts: c.restarts,
        }
    }
}

impl From<LogLevel> for MediusLogLevel {
    fn from(l: LogLevel) -> Self {
        match l {
            LogLevel::Error => MediusLogLevel::Error,
            LogLevel::Warn => MediusLogLevel::Warn,
            LogLevel::Info => MediusLogLevel::Info,
            LogLevel::Debug => MediusLogLevel::Debug,
            LogLevel::Verbose => MediusLogLevel::Verbose,
        }
    }
}

impl From<CatchEvent> for MediusCatchEvent {
    fn from(e: CatchEvent) -> Self {
        match e {
            CatchEvent::Motion(m) => MediusCatchEvent {
                kind: MediusCatchEventKind::Motion,
                ts_us: m.ts_us,
                clock: clock_domain_to_c(m.clock),
                data: MediusCatchEventData {
                    motion: MediusMotionEvent {
                        dx: m.dx,
                        dy: m.dy,
                        dz: m.dz,
                        pan: m.pan,
                    },
                },
            },
            CatchEvent::Usages(s) => {
                let mut usages = [blank_usage(); MEDIUS_MAX_USAGES];
                let n = s.usages.len().min(MEDIUS_MAX_USAGES);
                for (slot, u) in usages.iter_mut().zip(s.usages.iter()).take(n) {
                    *slot = usage_to_c(*u);
                }
                MediusCatchEvent {
                    kind: MediusCatchEventKind::Usages,
                    ts_us: s.ts_us,
                    clock: clock_domain_to_c(s.clock),
                    data: MediusCatchEventData {
                        usages: MediusUsageEvent {
                            class: s.class.as_u8(),
                            direction: s.direction.as_u8(),
                            n: n as u16,
                            usages,
                        },
                    },
                }
            }
            CatchEvent::Traffic(t) => {
                let mut bytes = [0u8; MEDIUS_MAX_TRAFFIC_BYTES];
                let n = t.bytes.len().min(MEDIUS_MAX_TRAFFIC_BYTES);
                bytes[..n].copy_from_slice(&t.bytes[..n]);
                MediusCatchEvent {
                    kind: MediusCatchEventKind::Traffic,
                    ts_us: t.ts_us,
                    clock: clock_domain_to_c(t.clock),
                    data: MediusCatchEventData {
                        traffic: MediusTrafficEvent {
                            class: t.class.as_u8(),
                            id: t.id,
                            direction: t.direction.as_u8(),
                            flags: t.flags,
                            true_len: t.true_len,
                            len: n as u16,
                            bytes,
                        },
                    },
                }
            }
            CatchEvent::PadAxes(p) => MediusCatchEvent {
                kind: MediusCatchEventKind::PadAxes,
                ts_us: p.ts_us,
                clock: clock_domain_to_c(p.clock),
                data: MediusCatchEventData {
                    pad_axes: pad_axes(
                        [p.left_x, p.left_y, p.right_x, p.right_y],
                        [p.left_trigger, p.right_trigger],
                    ),
                },
            },
            CatchEvent::PadMotion(p) => MediusCatchEvent {
                kind: MediusCatchEventKind::PadMotion,
                ts_us: p.ts_us,
                clock: clock_domain_to_c(p.clock),
                data: MediusCatchEventData {
                    pad_motion: pad_motion(
                        [p.gyro_x, p.gyro_y, p.gyro_z],
                        [p.accel_x, p.accel_y, p.accel_z],
                    ),
                },
            },
            CatchEvent::PadTouch(p) => MediusCatchEvent {
                kind: MediusCatchEventKind::PadTouch,
                ts_us: p.ts_us,
                clock: clock_domain_to_c(p.clock),
                data: MediusCatchEventData {
                    pad_touch: pad_touch(p.finger, p.down, p.at),
                },
            },
            CatchEvent::PadOutput(p) => MediusCatchEvent {
                kind: MediusCatchEventKind::PadOutput,
                ts_us: p.ts_us,
                clock: clock_domain_to_c(p.clock),
                data: MediusCatchEventData {
                    pad_output: pad_output(p),
                },
            },
        }
    }
}

impl From<&LogLine> for MediusLogLine {
    fn from(l: &LogLine) -> Self {
        let mut text = [0 as c_char; MEDIUS_MAX_LOG_TEXT];
        fill_cstr(&mut text, &l.text);
        MediusLogLine {
            level: l.level.into(),
            text,
        }
    }
}

#[inline]
fn nz(v: u8) -> bool {
    v != 0
}

impl From<MediusVersion> for Version {
    fn from(v: MediusVersion) -> Self {
        Version {
            proto_ver: v.proto_ver,
            fw_major: v.fw_major,
            fw_minor: v.fw_minor,
            fw_patch: v.fw_patch,
            mac: v.mac,
            name: read_cstr(&v.name),
        }
    }
}

impl From<MediusHealth> for Health {
    fn from(h: MediusHealth) -> Self {
        Health {
            link_up: nz(h.link_up),
            mouse_attached: nz(h.mouse_attached),
            clone_configured: nz(h.clone_configured),
            injection_active: nz(h.injection_active),
            rate_confident: nz(h.rate_confident),
            lock_on: nz(h.lock_on),
            catch_on: nz(h.catch_on),
            kbd_attached: nz(h.kbd_attached),
            rewrite_on: nz(h.rewrite_on),
            patch_on: nz(h.patch_on),
            transform_on: nz(h.transform_on),
            pad_attached: nz(h.pad_attached),
        }
    }
}

impl From<MediusMouseCaps> for MouseCaps {
    fn from(c: MediusMouseCaps) -> Self {
        MouseCaps {
            n_buttons: c.n_buttons,
            has_x: nz(c.has_x),
            has_y: nz(c.has_y),
            has_wheel: nz(c.has_wheel),
            pan: nz(c.pan),
            has_report_id: nz(c.has_report_id),
            n_hid: c.n_hid,
        }
    }
}

impl From<MediusKbdCaps> for KbdCaps {
    fn from(c: MediusKbdCaps) -> Self {
        KbdCaps {
            n_keys: c.n_keys,
            nkro: nz(c.nkro),
            has_consumer: nz(c.has_consumer),
            has_system: nz(c.has_system),
            has_report_id: nz(c.has_report_id),
            lights: c.lights,
        }
    }
}

impl From<MediusPadCaps> for PadCaps {
    fn from(c: MediusPadCaps) -> Self {
        PadCaps {
            kind: PadKind::from_u8(c.kind).unwrap_or(PadKind::Generic),
            buttons: c.buttons,
            axes: c.axes,
            motion: c.motion,
            touch: c.touch,
            outputs: c.outputs,
        }
    }
}

impl From<MediusCaps> for Caps {
    fn from(c: MediusCaps) -> Self {
        Caps {
            mouse: c.mouse.into(),
            keyboard: c.keyboard.into(),
            mouse_change_driven: nz(c.mouse_change_driven),
            kbd_change_driven: nz(c.kbd_change_driven),
            pad: c.pad.into(),
        }
    }
}

/// The C struct back to a [`DeviceInfo`]; `None` for a `kind` no constant names.
#[cfg(feature = "mock")]
pub(crate) fn device_info_from_c(m: MediusDeviceInfo) -> Option<DeviceInfo> {
    Some(DeviceInfo {
        vid: m.vid,
        pid: m.pid,
        bcd_device: m.bcd_device,
        bcd_usb: m.bcd_usb,
        has_serial: nz(m.has_serial),
        has_bos: nz(m.has_bos),
        kind: device_kind_from_c(m.kind)?,
        product: read_cstr(&m.product),
    })
}

impl From<MediusRate> for Rate {
    fn from(r: MediusRate) -> Self {
        Rate {
            native_period_us: r.native_period_us,
            poll_period_us: r.poll_period_us,
            confident: nz(r.confident),
            change_driven: nz(r.change_driven),
        }
    }
}

impl From<MediusStats> for Stats {
    fn from(s: MediusStats) -> Self {
        Stats {
            inject_emits: s.inject_emits,
            tx_drops: s.tx_drops,
            tx_merges: s.tx_merges,
            tx_maxdepth: s.tx_maxdepth,
            tx_wedges: s.tx_wedges,
            wakeups: s.wakeups,
            reset_count: s.reset_count,
            config_count: s.config_count,
            link_rx_drops: s.link_rx_drops,
            host_rx_drops: s.host_rx_drops,
            relay_drops: s.relay_drops,
            session: s.session,
            host_restarts: s.host_restarts,
            audio_in_drops: s.audio_in_drops,
            audio_out_drops: s.audio_out_drops,
        }
    }
}

impl From<&MediusLocks> for Locks {
    fn from(l: &MediusLocks) -> Self {
        let n = (l.n as usize).min(MEDIUS_MAX_LOCKS);
        let entries = l.entries[..n]
            .iter()
            .filter_map(|e| {
                let scope = if e.is_blanket {
                    LockScope::Blanket(Class::from_u8(e.target.usage.kind)?)
                } else {
                    LockScope::Target(lock_target_to_medius(e.target)?)
                };
                Some(LockEntry {
                    scope,
                    direction: Direction::from_u8(e.direction)?,
                    scale: e.scale,
                })
            })
            .collect();
        Locks::from_entries(entries)
    }
}

impl From<MediusCatchState> for CatchState {
    fn from(c: MediusCatchState) -> Self {
        let n = (c.n as usize).min(MEDIUS_MAX_CATCH_ENTRIES);
        let entries = c.entries[..n]
            .iter()
            .filter_map(|e| {
                Some(CatchEntry {
                    filter: catch_filter_from_c(e.filter)?,
                    dropped: e.dropped,
                })
            })
            .collect();
        CatchState {
            table_full: nz(c.table_full),
            dropped: c.dropped,
            clock: clock_estimate_from_c(c.clock),
            entries,
        }
    }
}

impl From<MediusImperfectStatus> for ImperfectStatus {
    fn from(s: MediusImperfectStatus) -> Self {
        ImperfectStatus {
            allowed: nz(s.allowed),
            over_capacity: nz(s.over_capacity),
            clone_imperfect: nz(s.clone_imperfect),
        }
    }
}

/// The held usages of a `MediusUsageEvent` as a `Usage` list; invalid entries are dropped.
#[cfg(feature = "mock")]
pub(crate) fn usage_event_to_medius(e: &MediusUsageEvent) -> Vec<Usage> {
    let n = (e.n as usize).min(MEDIUS_MAX_USAGES);
    e.usages[..n]
        .iter()
        .filter_map(|&u| input_to_medius(u))
        .collect()
}

#[cfg(feature = "mock")]
impl From<medius::FrameType> for MediusFrameType {
    fn from(t: medius::FrameType) -> Self {
        use medius::FrameType as F;
        match t {
            F::Move => MediusFrameType::Move,
            F::Inject => MediusFrameType::Inject,
            F::Reset => MediusFrameType::Reset,
            F::Query => MediusFrameType::Query,
            F::Resp => MediusFrameType::Resp,
            F::RebootDl => MediusFrameType::RebootDl,
            F::Log => MediusFrameType::Log,
            F::Led => MediusFrameType::Led,
            F::Lock => MediusFrameType::Lock,
            F::Catch => MediusFrameType::Catch,
            F::MotionEvent => MediusFrameType::MotionEvent,
            F::UsageEvent => MediusFrameType::UsageEvent,
            F::TrafficEvent => MediusFrameType::TrafficEvent,
            F::Option => MediusFrameType::Option,
            F::ClipAppend => MediusFrameType::ClipAppend,
            F::ClipCtrl => MediusFrameType::ClipCtrl,
            F::ClipSet => MediusFrameType::ClipSet,
            F::ClipTrigger => MediusFrameType::ClipTrigger,
            F::Update => MediusFrameType::Update,
            F::UpdateResp => MediusFrameType::UpdateResp,
            F::Raw => MediusFrameType::Raw,
            F::Transfer => MediusFrameType::Transfer,
            F::TransferResp => MediusFrameType::TransferResp,
            F::Rewrite => MediusFrameType::Rewrite,
            F::Patch => MediusFrameType::Patch,
            F::Transform => MediusFrameType::Transform,
            F::Output => MediusFrameType::Output,
            F::PadEvent => MediusFrameType::PadEvent,
        }
    }
}

/// A `MEDIUS_FRAME_TYPE_*` byte to a `medius::FrameType`; `None` if no constant names it.
#[cfg(feature = "mock")]
pub(crate) fn frame_type_from_c(t: u8) -> Option<medius::FrameType> {
    medius::FrameType::try_from(t).ok()
}

/// `PortInfo` to `MediusPortInfo`; `None` if the path would not fit (never a half-written string).
pub(crate) fn port_to_medius(p: &PortInfo) -> Option<MediusPortInfo> {
    if p.path.len() >= MEDIUS_MAX_PATH {
        return None;
    }
    let mut path = [0 as c_char; MEDIUS_MAX_PATH];
    fill_cstr(&mut path, &p.path);
    let mut serial = [0 as c_char; MEDIUS_MAX_SERIAL];
    if let Some(s) = &p.serial {
        fill_cstr(&mut serial, s);
    }
    Some(MediusPortInfo {
        path,
        vid: p.vid,
        pid: p.pid,
        serial,
        has_serial: b(p.serial.is_some()),
    })
}

/// `BoxInfo` to `MediusBoxInfo`; `None` if the port path would not fit.
pub(crate) fn box_to_medius(b: &BoxInfo) -> Option<MediusBoxInfo> {
    Some(MediusBoxInfo {
        port: port_to_medius(&b.port)?,
        version: b.version.clone().into(),
        device: b.device.clone().unwrap_or_default().into(),
        has_device: u8::from(b.device.is_some()),
    })
}
