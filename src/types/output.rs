//! `OUTPUT` vocabulary (§3.17): what the PC tells the device, and the values that takes.

use crate::error::{Error, Result};
use crate::protocol::opcode::{CLS_KEY_LIGHT, CLS_PAD_OUT, KEY_LIGHT_MAX};
use crate::types::{
    Button, Class, Key, KeyLight, MediaKey, PadButton, PadEffectKind, PadLight, PadMotor,
    PadOutput, PadTouch, PadTrigger, Usage,
};

/// Red, green and blue, 0 to 255 each.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Rgb(pub u8, pub u8, pub u8);

/// Trigger effect an [`output`](crate::Device::output) sets. A zone is a tenth of the trigger's travel,
/// 0 to 9 from rest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TriggerEffect {
    /// Any kind but [`PadEffectKind::Other`].
    pub kind: PadEffectKind,
    /// First zone of the effect.
    pub start: u8,
    /// Last zone of the effect.
    pub end: u8,
    /// 1 to 8.
    pub strength: u8,
    /// 1 to 255, for a vibration alone.
    pub hz: u8,
}

impl TriggerEffect {
    /// No resistance.
    pub const fn off() -> TriggerEffect {
        TriggerEffect {
            kind: PadEffectKind::Off,
            start: 0,
            end: 0,
            strength: 0,
            hz: 0,
        }
    }

    /// Resistance from zone `start` to zone `end`, 0 to 9.
    pub const fn feedback(start: u8, end: u8, strength: u8) -> TriggerEffect {
        TriggerEffect {
            kind: PadEffectKind::Feedback,
            start,
            end,
            strength,
            hz: 0,
        }
    }

    /// Resistance from zone `start`, 2 to 7, that gives way at zone `end`, up to 8.
    pub const fn weapon(start: u8, end: u8, strength: u8) -> TriggerEffect {
        TriggerEffect {
            kind: PadEffectKind::Weapon,
            start,
            end,
            strength,
            hz: 0,
        }
    }

    /// Vibration from zone `start` to zone `end`, 0 to 9, at `hz`.
    pub const fn vibration(start: u8, end: u8, strength: u8, hz: u8) -> TriggerEffect {
        TriggerEffect {
            kind: PadEffectKind::Vibration,
            start,
            end,
            strength,
            hz,
        }
    }

    // The box refuses the whole frame for a value outside these (ctrl_effect_ok in ctrl_proto.h).
    fn check(self) -> Result<()> {
        let zones_ok = match self.kind {
            PadEffectKind::Off => return Ok(()),
            PadEffectKind::Other => {
                return refuse(
                    "trigger effect",
                    "PadEffectKind::Off, Feedback, Weapon or Vibration",
                );
            }
            PadEffectKind::Weapon => self.start >= 2 && self.start < self.end && self.end <= 8,
            PadEffectKind::Feedback | PadEffectKind::Vibration => {
                self.start <= self.end && self.end <= 9
            }
        };
        if !zones_ok {
            return match self.kind {
                PadEffectKind::Weapon => refuse(
                    "weapon effect",
                    "a start zone of 2 to 7 and an end zone after it, up to 8",
                ),
                _ => refuse(
                    "trigger effect",
                    "zones 0 to 9, with the start at or before the end",
                ),
            };
        }
        if !(1..=8).contains(&self.strength) {
            return refuse("trigger effect", "a strength of 1 to 8");
        }
        if self.kind == PadEffectKind::Vibration && self.hz == 0 {
            return refuse("vibration effect", "a frequency of 1 to 255 Hz");
        }
        Ok(())
    }
}

/// What an [`output`](crate::Device::output) sets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OutputTarget {
    /// A game pad's motor.
    PadMotor(PadMotor),
    /// The effect on a game pad's trigger.
    PadTrigger(PadTrigger),
    /// A game pad's light.
    PadLight(PadLight),
    /// A keyboard's light.
    KeyLight(KeyLight),
}

/// Value an [`output`](crate::Device::output) sets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OutputValue {
    /// A motor's level, the player lights' mask, the mute light's mode or the guide light's brightness.
    Level(i32),
    /// A keyboard's light, lit or dark.
    On(bool),
    /// A pad light's colour.
    Colour(Rgb),
    /// A trigger's effect.
    Effect(TriggerEffect),
}

fn refuse<T>(what: &'static str, takes: &'static str) -> Result<T> {
    Err(Error::OutputValue { what, takes })
}

fn byte(value: OutputValue, max: u8, what: &'static str, takes: &'static str) -> Result<Vec<u8>> {
    match value {
        OutputValue::Level(v) if (0..=i32::from(max)).contains(&v) => Ok(vec![v as u8]),
        _ => refuse(what, takes),
    }
}

impl OutputTarget {
    /// Wire `(class, id)`.
    pub fn class_id(self) -> (u8, u16) {
        match self {
            OutputTarget::PadMotor(m) => (CLS_PAD_OUT, m.as_u16()),
            OutputTarget::PadTrigger(PadTrigger::Left) => {
                (CLS_PAD_OUT, PadOutput::EffectLeft.as_u16())
            }
            OutputTarget::PadTrigger(PadTrigger::Right) => {
                (CLS_PAD_OUT, PadOutput::EffectRight.as_u16())
            }
            OutputTarget::PadLight(l) => (CLS_PAD_OUT, l.as_u16()),
            OutputTarget::KeyLight(l) => (CLS_KEY_LIGHT, l.as_u16()),
        }
    }

    pub(crate) fn check(self) -> Result<()> {
        match self {
            OutputTarget::KeyLight(l) => check_key_light(l.as_u16()),
            _ => Ok(()),
        }
    }

    // `OUTPUT`'s data for `value`; the box refuses the whole frame for a value outside the range.
    pub(crate) fn data(self, value: OutputValue) -> Result<Vec<u8>> {
        self.check()?;
        match self {
            OutputTarget::PadMotor(_) => match value {
                OutputValue::Level(v) if (0..=0xFFFF).contains(&v) => {
                    Ok((v as u16).to_le_bytes().to_vec())
                }
                _ => refuse("motor", "a level of 0 to 65535"),
            },
            OutputTarget::PadTrigger(_) => match value {
                OutputValue::Effect(e) => {
                    e.check()?;
                    Ok(vec![e.kind.as_u8(), e.start, e.end, e.strength, e.hz])
                }
                _ => refuse("trigger", "a TriggerEffect"),
            },
            OutputTarget::PadLight(PadLight::Colour) => match value {
                OutputValue::Colour(Rgb(r, g, b)) => Ok(vec![r, g, b]),
                _ => refuse("colour light", "an Rgb"),
            },
            OutputTarget::PadLight(PadLight::Player) => byte(
                value,
                255,
                "player light",
                "a mask of 0 to 255, one bit a light",
            ),
            OutputTarget::PadLight(PadLight::Mute) => {
                byte(value, 2, "mute light", "a mode: 0 off, 1 on or 2 pulsing")
            }
            OutputTarget::PadLight(PadLight::Guide) => {
                byte(value, 255, "guide light", "a brightness of 0 to 255")
            }
            OutputTarget::KeyLight(_) => match value {
                OutputValue::On(on) => Ok(vec![on as u8]),
                _ => refuse("keyboard light", "true or false"),
            },
        }
    }

    // Bytes of `OUTPUT`'s data when it sets a value.
    pub(crate) fn data_len(self) -> usize {
        match self {
            OutputTarget::PadMotor(_) => 2,
            OutputTarget::PadTrigger(_) => 5,
            OutputTarget::PadLight(PadLight::Colour) => 3,
            OutputTarget::PadLight(_) | OutputTarget::KeyLight(_) => 1,
        }
    }
}

pub(crate) fn check_key_light(id: u16) -> Result<()> {
    if (1..=KEY_LIGHT_MAX).contains(&id) {
        return Ok(());
    }
    Err(Error::UnknownId {
        class: Class::KeyLight,
        id,
    })
}

/// What a [`release`](crate::Device::release) ends: a press, or an [`output`](crate::Device::output).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ReleaseTarget {
    /// A button, key, media usage, pad button or pad finger.
    Usage(Usage),
    /// A motor, trigger effect or light.
    Output(OutputTarget),
}

macro_rules! from_into {
    ($to:ident: $($from:ident => $variant:ident,)+) => {
        $(impl From<$from> for $to {
            fn from(v: $from) -> $to {
                $to::$variant(v.into())
            }
        })+
    };
}

from_into! { OutputTarget:
    PadMotor => PadMotor,
    PadTrigger => PadTrigger,
    PadLight => PadLight,
    KeyLight => KeyLight,
}

from_into! { OutputValue:
    i32 => Level,
    u16 => Level,
    u8 => Level,
    bool => On,
    Rgb => Colour,
    TriggerEffect => Effect,
}

from_into! { ReleaseTarget:
    Usage => Usage,
    Button => Usage,
    Key => Usage,
    MediaKey => Usage,
    PadButton => Usage,
    PadTouch => Usage,
    OutputTarget => Output,
    PadMotor => Output,
    PadTrigger => Output,
    PadLight => Output,
    KeyLight => Output,
}
