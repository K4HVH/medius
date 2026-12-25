//! `PAD_EVENT` (§4.19), decoded.

use std::time::Duration;

use crate::protocol::opcode::{
    CLS_PAD_AXIS, CLS_PAD_MOTION, CLS_PAD_OUT, CLS_PAD_TOUCH, PAD_EFFECT_BYTES, PAD_EVENT_HDR,
    PAD_MOTOR_MS_HELD,
};
use crate::types::{
    CatchEvent, ClockDomain, PadHaptic, PadMotor, PadOutput, PadTouch, PadTrigger, Rgb, Touch,
};

/// Stick and trigger catch event, a `PAD_EVENT` frame. Carries all six; an axis the controller lacks
/// reads 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PadAxisEvent {
    /// When the real device's report arrived, or the box sent the starting state, in the stamping chip's
    /// microseconds.
    pub ts_us: u32,
    /// [`ClockDomain::HostChip`], or [`ClockDomain::DeviceChip`] for a starting state.
    pub clock: ClockDomain,
    /// Left stick X (right positive).
    pub left_x: i16,
    /// Left stick Y (down positive).
    pub left_y: i16,
    /// Right stick X (right positive).
    pub right_x: i16,
    /// Right stick Y (down positive).
    pub right_y: i16,
    /// Left trigger (0 at rest, 65535 fully pulled).
    pub left_trigger: u16,
    /// Right trigger (0 at rest, 65535 fully pulled).
    pub right_trigger: u16,
}

impl PadAxisEvent {
    // By [`PadAxis`] id.
    pub(crate) fn values(&self) -> [i32; 6] {
        [
            self.left_x.into(),
            self.left_y.into(),
            self.right_x.into(),
            self.right_y.into(),
            self.left_trigger.into(),
            self.right_trigger.into(),
        ]
    }
}

/// Gyro and accelerometer catch event, a `PAD_EVENT` frame. Carries all six; an axis the controller
/// lacks reads 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PadMotionEvent {
    /// When the real device's report arrived, in that chip's microseconds.
    pub ts_us: u32,
    /// Always [`ClockDomain::HostChip`].
    pub clock: ClockDomain,
    /// Gyro X, in thousandths of a degree a second.
    pub gyro_x: i32,
    /// Gyro Y, in thousandths of a degree a second.
    pub gyro_y: i32,
    /// Gyro Z, in thousandths of a degree a second.
    pub gyro_z: i32,
    /// Accelerometer X, in millionths of g.
    pub accel_x: i32,
    /// Accelerometer Y, in millionths of g.
    pub accel_y: i32,
    /// Accelerometer Z, in millionths of g.
    pub accel_z: i32,
}

impl PadMotionEvent {
    // By [`PadMotion`](crate::PadMotion) id.
    pub(crate) fn values(&self) -> [i32; 6] {
        [
            self.gyro_x,
            self.gyro_y,
            self.gyro_z,
            self.accel_x,
            self.accel_y,
            self.accel_z,
        ]
    }
}

/// Finger catch event, a `PAD_EVENT` frame (§4.19). A finger landing or lifting raises a
/// [`UsageSnapshot`](crate::UsageSnapshot) as well.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PadTouchEvent {
    /// When the real device's report arrived, or the box sent the starting state, in the stamping chip's
    /// microseconds.
    pub ts_us: u32,
    /// [`ClockDomain::HostChip`], or [`ClockDomain::DeviceChip`] for a starting state.
    pub clock: ClockDomain,
    /// Which finger.
    pub finger: PadTouch,
    /// Whether the finger is on the touchpad.
    pub down: bool,
    /// Its position, or its last one once it lifts.
    pub at: Touch,
}

/// Controller output catch event, a `PAD_EVENT` frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PadOutputEvent {
    /// When the game's write arrived, or the box sent the starting state, in the device chip's microseconds.
    pub ts_us: u32,
    /// Always [`ClockDomain::DeviceChip`].
    pub clock: ClockDomain,
    /// What the game set, ahead of a lock, a transform or an output on it.
    pub value: PadOutputValue,
}

impl PadOutputEvent {
    /// Which output the game set.
    pub fn output(&self) -> PadOutput {
        self.value.output()
    }
}

/// Value of a [`PadOutputEvent`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PadOutputValue {
    /// A motor's level.
    Motor {
        /// Which motor.
        motor: PadMotor,
        /// 0 to 65535, 65535 = full strength.
        level: u16,
        /// How long the level lasts, up to 65.534 s; `None` = until the game changes it.
        duration: Option<Duration>,
    },
    /// Loudest audio sample since the event before.
    Haptic {
        /// Which haptic.
        haptic: PadHaptic,
        /// 0 to 32768.
        peak: u16,
    },
    /// A trigger's effect.
    Effect {
        /// Which trigger.
        trigger: PadTrigger,
        /// The effect in force.
        effect: PadEffect,
    },
    /// The light's colour.
    Colour(Rgb),
    /// The player lights, one bit a light.
    Player(u8),
    /// The mute button's light: 0 off, 1 on, 2 pulsing.
    Mute(u8),
    /// The guide button's light: its brightness, 0 = off.
    Guide(u8),
}

impl PadOutputValue {
    fn output(self) -> PadOutput {
        match self {
            PadOutputValue::Motor { motor, .. } => motor.into(),
            PadOutputValue::Haptic { haptic, .. } => haptic.into(),
            PadOutputValue::Effect {
                trigger: PadTrigger::Left,
                ..
            } => PadOutput::EffectLeft,
            PadOutputValue::Effect { .. } => PadOutput::EffectRight,
            PadOutputValue::Colour(_) => PadOutput::LightColour,
            PadOutputValue::Player(_) => PadOutput::LightPlayer,
            PadOutputValue::Mute(_) => PadOutput::LightMute,
            PadOutputValue::Guide(_) => PadOutput::LightGuide,
        }
    }

    // What a lock, a transform and a clip trigger read it as.
    pub(crate) fn number(self) -> i32 {
        match self {
            PadOutputValue::Motor { level, .. } => level.into(),
            PadOutputValue::Haptic { peak, .. } => peak.into(),
            PadOutputValue::Effect { effect, .. } => effect.strength.into(),
            PadOutputValue::Colour(Rgb(r, g, b)) => r.max(g).max(b).into(),
            PadOutputValue::Player(v) | PadOutputValue::Mute(v) | PadOutputValue::Guide(v) => {
                v.into()
            }
        }
    }
}

/// Kind of a [`PadEffect`].
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum PadEffectKind {
    /// No resistance.
    Off = 0,
    /// Resistance from `start` to `end`.
    Feedback = 1,
    /// Resistance from `start` that gives way at `end`.
    Weapon = 2,
    /// Vibration from `start` to `end`, at `hz`.
    Vibration = 3,
    /// Any other; read [`PadEffect::raw`].
    Other = 255,
}

impl PadEffectKind {
    /// Wire `type` byte.
    pub const fn as_u8(self) -> u8 {
        self as u8
    }

    /// Decodes a wire `type` byte; [`PadEffectKind::Other`] for one this build has no name for.
    pub const fn from_u8(v: u8) -> PadEffectKind {
        match v {
            0 => PadEffectKind::Off,
            1 => PadEffectKind::Feedback,
            2 => PadEffectKind::Weapon,
            3 => PadEffectKind::Vibration,
            _ => PadEffectKind::Other,
        }
    }
}

/// Trigger effect the game set. A zone is a tenth of the trigger's travel, 0 to 9 from rest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PadEffect {
    /// Kind of effect.
    pub kind: PadEffectKind,
    /// First zone of the effect.
    pub start: u8,
    /// Last zone of the effect.
    pub end: u8,
    /// 1 to 8, the strongest zone's; 0 when the kind has none.
    pub strength: u8,
    /// Vibration frequency in Hz; 0 for any other kind.
    pub hz: u8,
    /// The effect as the game wrote it: a mode byte and ten parameters.
    pub raw: [u8; PAD_EFFECT_BYTES],
}

fn u16_at(d: &[u8], i: usize) -> Option<u16> {
    Some(u16::from_le_bytes([*d.get(i)?, *d.get(i + 1)?]))
}

fn i16_at(d: &[u8], i: usize) -> Option<i16> {
    u16_at(d, i).map(|v| v as i16)
}

fn i32_at(d: &[u8], i: usize) -> Option<i32> {
    Some(i32::from_le_bytes(d.get(i..i + 4)?.try_into().ok()?))
}

fn output_value(output: PadOutput, d: &[u8]) -> Option<PadOutputValue> {
    let motor = |motor| {
        let ms = u16_at(d, 2)?;
        Some(PadOutputValue::Motor {
            motor,
            level: u16_at(d, 0)?,
            duration: (ms != PAD_MOTOR_MS_HELD).then(|| Duration::from_millis(ms.into())),
        })
    };
    let haptic = |haptic| {
        Some(PadOutputValue::Haptic {
            haptic,
            peak: u16_at(d, 0)?,
        })
    };
    let effect = |trigger| {
        Some(PadOutputValue::Effect {
            trigger,
            effect: PadEffect {
                kind: PadEffectKind::from_u8(*d.first()?),
                start: *d.get(1)?,
                end: *d.get(2)?,
                strength: *d.get(3)?,
                hz: *d.get(4)?,
                raw: d.get(5..5 + PAD_EFFECT_BYTES)?.try_into().ok()?,
            },
        })
    };
    match output {
        PadOutput::MotorLow => motor(PadMotor::Low),
        PadOutput::MotorHigh => motor(PadMotor::High),
        PadOutput::MotorLeftTrigger => motor(PadMotor::LeftTrigger),
        PadOutput::MotorRightTrigger => motor(PadMotor::RightTrigger),
        PadOutput::HapticLeft => haptic(PadHaptic::Left),
        PadOutput::HapticRight => haptic(PadHaptic::Right),
        PadOutput::EffectLeft => effect(PadTrigger::Left),
        PadOutput::EffectRight => effect(PadTrigger::Right),
        PadOutput::LightColour => Some(PadOutputValue::Colour(Rgb(
            *d.first()?,
            *d.get(1)?,
            *d.get(2)?,
        ))),
        PadOutput::LightPlayer => d.first().copied().map(PadOutputValue::Player),
        PadOutput::LightMute => d.first().copied().map(PadOutputValue::Mute),
        PadOutput::LightGuide => d.first().copied().map(PadOutputValue::Guide),
    }
}

// `[ts u32][clk u8][class u8][id u8][data]`; `None` for a class or id this build has no name for, or
// data cut short.
pub(crate) fn decode_pad_event(p: &[u8]) -> Option<CatchEvent> {
    let d = p.get(PAD_EVENT_HDR..)?;
    let ts_us = u32::from_le_bytes([p[0], p[1], p[2], p[3]]);
    let clock = ClockDomain::from_u8(p[4]);
    let id = u16::from(p[6]);
    Some(match p[5] {
        CLS_PAD_AXIS => CatchEvent::PadAxes(PadAxisEvent {
            ts_us,
            clock,
            left_x: i16_at(d, 0)?,
            left_y: i16_at(d, 2)?,
            right_x: i16_at(d, 4)?,
            right_y: i16_at(d, 6)?,
            left_trigger: u16_at(d, 8)?,
            right_trigger: u16_at(d, 10)?,
        }),
        CLS_PAD_MOTION => CatchEvent::PadMotion(PadMotionEvent {
            ts_us,
            clock,
            gyro_x: i32_at(d, 0)?,
            gyro_y: i32_at(d, 4)?,
            gyro_z: i32_at(d, 8)?,
            accel_x: i32_at(d, 12)?,
            accel_y: i32_at(d, 16)?,
            accel_z: i32_at(d, 20)?,
        }),
        CLS_PAD_TOUCH => CatchEvent::PadTouch(PadTouchEvent {
            ts_us,
            clock,
            finger: PadTouch::from_u16(id)?,
            down: *d.first()? != 0,
            at: Touch::at(u16_at(d, 1)?, u16_at(d, 3)?),
        }),
        CLS_PAD_OUT => CatchEvent::PadOutput(PadOutputEvent {
            ts_us,
            clock,
            value: output_value(PadOutput::from_u16(id)?, d)?,
        }),
        _ => return None,
    })
}
