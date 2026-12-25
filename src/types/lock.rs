//! `LOCK` vocabulary: lock targets, edges, blanket groups, decoded locks.

use crate::protocol::opcode::{
    CLS_KEY_LIGHT, CLS_PAD_AXIS, CLS_PAD_BTN, CLS_PAD_MOTION, CLS_PAD_OUT, CLS_PAD_TOUCH,
    KEY_LIGHT_MAX, LOCK_CLS_AXIS, LOCK_ID_ALL, LOCK_SCALE_BLOCK, LOCK_SCALE_PASS,
};
use crate::types::{
    Axis, Class, Direction, PadAxis, PadButton, PadHaptic, PadLight, PadMotion, PadMotor,
    PadOutput, PadTouch, PadTouchAxis, PadTrigger, Usage,
};

/// Whole group of controls, for a blanket lock or a clip's auto-lock.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Blanket {
    /// The X and Y cursor axes.
    Aim,
    /// The wheel. A clip auto-locks the wheel and pan together.
    Wheel,
    /// Every mouse button.
    Buttons,
    /// Every keyboard key and modifier.
    Keys,
    /// Every media (Consumer) usage.
    Media,
    /// Every controller button.
    PadButtons,
    /// Every stick axis and trigger.
    PadAxes,
    /// Every gyro and accelerometer axis.
    PadMotion,
    /// Both fingers on a controller's touchpad, with their positions.
    PadTouch,
    /// Every motor, haptic, trigger effect and light on a controller.
    PadOutputs,
    /// Every light on a keyboard.
    KeyLights,
}

impl Blanket {
    /// Every group.
    pub const ALL: &'static [Blanket] = &[
        Blanket::Aim,
        Blanket::Wheel,
        Blanket::Buttons,
        Blanket::Keys,
        Blanket::Media,
        Blanket::PadButtons,
        Blanket::PadAxes,
        Blanket::PadMotion,
        Blanket::PadTouch,
        Blanket::PadOutputs,
        Blanket::KeyLights,
    ];

    pub(crate) fn clip_lock_bit(self) -> u16 {
        use crate::protocol::opcode::*;
        match self {
            Blanket::Aim => CLIP_LOCK_AIM,
            Blanket::Wheel => CLIP_LOCK_WHEEL,
            Blanket::Buttons => CLIP_LOCK_BUTTONS,
            Blanket::Keys => CLIP_LOCK_KEYS,
            Blanket::Media => CLIP_LOCK_MEDIA,
            Blanket::PadButtons => CLIP_LOCK_PAD_BUTTONS,
            Blanket::PadAxes => CLIP_LOCK_PAD_AXES,
            Blanket::PadMotion => CLIP_LOCK_PAD_MOTION,
            Blanket::PadTouch => CLIP_LOCK_PAD_TOUCH,
            Blanket::PadOutputs => CLIP_LOCK_PAD_OUTPUTS,
            Blanket::KeyLights => CLIP_LOCK_KEY_LIGHTS,
        }
    }
}

pub(crate) fn blanket_scope(scope: &[Blanket]) -> u16 {
    scope.iter().fold(0, |m, b| m | b.clip_lock_bit())
}

pub(crate) fn blanket_from_scope(scope: u16) -> Vec<Blanket> {
    Blanket::ALL
        .iter()
        .copied()
        .filter(|b| scope & b.clip_lock_bit() != 0)
        .collect()
}

/// Control: a relative axis, a momentary usage, or anything on a controller that has a number.
///
/// A [`lock`](crate::Device::lock) weighs one, and a [`Transform`](crate::Transform) gives one to
/// another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LockTarget {
    /// Mouse axis: its counts in one native report.
    Axis(Axis),
    /// Button, key, media usage, controller button or finger, down or up, or a keyboard's light, lit or
    /// dark.
    Usage(Usage),
    /// Stick axis, -32768 to 32767, or trigger, 0 to 65535.
    PadAxis(PadAxis),
    /// Gyro or accelerometer axis.
    PadMotion(PadMotion),
    /// Motor: its level, 0 to 65535.
    PadMotor(PadMotor),
    /// Haptic: the loudest audio sample the game sent it, 0 to 32768.
    PadHaptic(PadHaptic),
    /// Effect on a trigger: its strength, 0 to 8.
    PadEffect(PadTrigger),
    /// One axis of a finger's position, -32768 to 32767 from the touchpad's centre.
    PadTouchAxis(PadTouchAxis),
    /// Light on a controller: the colour's brightest part, 0 to 255, the player lights' mask, the mute
    /// light's mode, 0 to 2, or the guide light's brightness, 0 to 255.
    PadLight(PadLight),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ControlKind {
    // Down or up, lit or dark.
    Switch,
    // Counts in one native report.
    Motion,
    // A number the control holds.
    Value,
}

impl ControlKind {
    // A switch has two edges, no bearing and nothing to reverse.
    pub(crate) fn takes(self, direction: Direction, scale: i16) -> bool {
        self != ControlKind::Switch || (!direction.is_relative() && scale >= 0)
    }

    // The scale the box holds for `scale`: a switch is blocked or passes.
    pub(crate) fn holds(self, scale: i16) -> i16 {
        match self {
            ControlKind::Switch if scale < LOCK_SCALE_PASS => LOCK_SCALE_BLOCK,
            ControlKind::Switch => LOCK_SCALE_PASS,
            _ => scale,
        }
    }
}

impl LockTarget {
    pub(crate) fn kind(self) -> ControlKind {
        match self {
            LockTarget::Usage(_) => ControlKind::Switch,
            LockTarget::Axis(_) => ControlKind::Motion,
            _ => ControlKind::Value,
        }
    }

    /// Wire `(class, id)`.
    pub fn class_id(self) -> (u8, u16) {
        match self {
            LockTarget::Axis(a) => (LOCK_CLS_AXIS, a.as_u16()),
            LockTarget::Usage(u) => u.class_id(),
            LockTarget::PadAxis(a) => (CLS_PAD_AXIS, a.as_u16()),
            LockTarget::PadMotion(m) => (CLS_PAD_MOTION, m.as_u16()),
            LockTarget::PadMotor(m) => (CLS_PAD_OUT, m.as_u16()),
            LockTarget::PadHaptic(h) => (CLS_PAD_OUT, h.as_u16()),
            LockTarget::PadEffect(PadTrigger::Left) => {
                (CLS_PAD_OUT, PadOutput::EffectLeft.as_u16())
            }
            LockTarget::PadEffect(PadTrigger::Right) => {
                (CLS_PAD_OUT, PadOutput::EffectRight.as_u16())
            }
            LockTarget::PadTouchAxis(a) => (CLS_PAD_TOUCH, a.as_u16()),
            LockTarget::PadLight(l) => (CLS_PAD_OUT, l.as_u16()),
        }
    }

    /// Decodes a wire `(class, id)`; `None` for a class no control has or an id its class doesn't
    /// have.
    pub fn from_class_id(class: u8, id: u16) -> Option<LockTarget> {
        Some(match class {
            LOCK_CLS_AXIS => LockTarget::Axis(Axis::from_u16(id)?),
            CLS_PAD_AXIS => LockTarget::PadAxis(PadAxis::from_u16(id)?),
            CLS_PAD_MOTION => LockTarget::PadMotion(PadMotion::from_u16(id)?),
            CLS_PAD_OUT => PadOutput::from_u16(id)?.into(),
            _ => match PadTouchAxis::from_u16(id) {
                Some(a) if class == CLS_PAD_TOUCH => LockTarget::PadTouchAxis(a),
                _ => LockTarget::Usage(Usage::new(Class::from_u8(class)?, id)),
            },
        })
    }

    /// The relative axis, or `None` for any other control.
    pub fn as_axis(self) -> Option<Axis> {
        match self {
            LockTarget::Axis(a) => Some(a),
            _ => None,
        }
    }
}

impl From<Axis> for LockTarget {
    fn from(a: Axis) -> LockTarget {
        LockTarget::Axis(a)
    }
}
impl<T: Into<Usage>> From<T> for LockTarget {
    fn from(u: T) -> LockTarget {
        LockTarget::Usage(u.into())
    }
}

// The ids a `LOCK` to `(class, id)` writes: each one of a controller or keyboard light class for its blanket,
// else `id` alone.
pub(crate) fn lock_ids(class: u8, id: u16) -> impl Iterator<Item = u16> {
    // No id of these classes is past 63.
    let blanket = id == LOCK_ID_ALL && (CLS_PAD_BTN..=CLS_KEY_LIGHT).contains(&class);
    let ids = if blanket { 0..64 } else { 0..0 };
    let named = ids.filter(move |&i| match class {
        CLS_PAD_BTN => PadButton::from_u16(i).is_some(),
        CLS_PAD_TOUCH => PadTouch::from_u16(i).is_some() || PadTouchAxis::from_u16(i).is_some(),
        CLS_KEY_LIGHT => (1..=KEY_LIGHT_MAX).contains(&i),
        _ => LockTarget::from_class_id(class, i).is_some(),
    });
    named.chain((!blanket).then_some(id))
}

/// What a `RESP(LOCKS)` entry addresses: a [`LockTarget`], or a whole-[`Class`] blanket.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LockScope {
    /// One control.
    Target(LockTarget),
    /// Every key, or every media usage. The box reports any other blanket control by control.
    Blanket(Class),
}

/// Decoded `RESP(LOCKS)` entry: what is weighed, in which direction, by how much.
///
/// Mirrors the `LOCK` frame field for field, so it replays as sent. Only directions not at
/// [`LOCK_SCALE_PASS`] are reported; a target absent from the reply is relayed unchanged.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LockEntry {
    /// What this entry weighs.
    pub scope: LockScope,
    /// Which direction of it. [`Direction::Both`] where the two fixed directions hold one scale and the
    /// relative pair passes.
    pub direction: Direction,
    /// Percent of the native value kept: 0 blocks, 100 passes, >100 amplifies, and a negative scale
    /// reverses what it keeps. On a momentary usage it's 0, as the box stores a block or a pass.
    ///
    /// This is the figure the box applies, which can differ from the one sent. In
    /// [`BearingMode::Vector`](crate::BearingMode) one relative scale (the lower of X's and Y's)
    /// governs both axes, and both relative entries carry it. Each stick of a controller does the same.
    pub scale: i16,
}

impl LockEntry {
    /// Whether this entry blocks its direction outright.
    pub fn is_block(&self) -> bool {
        self.scale == LOCK_SCALE_BLOCK
    }
}

/// Decoded `RESP(LOCKS)`: every active lock across every class.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Locks {
    entries: Vec<LockEntry>,
}

impl Locks {
    /// `[what][n]` then `n × [class][id u16 LE][dir][scale i16 LE]`; unknown entries skip.
    pub(crate) fn from_payload(p: &[u8]) -> Option<Locks> {
        let n = *p.get(1)? as usize;
        let mut entries = Vec::with_capacity(n);
        for i in 0..n {
            let off = 2 + 6 * i;
            let cls = *p.get(off)?;
            let id = u16::from_le_bytes([*p.get(off + 1)?, *p.get(off + 2)?]);
            let dir = *p.get(off + 3)?;
            let scale = i16::from_le_bytes([*p.get(off + 4)?, *p.get(off + 5)?]);
            let (Some(scope), Some(direction)) = (decode_scope(cls, id), Direction::from_u8(dir))
            else {
                continue;
            };
            entries.push(LockEntry {
                scope,
                direction,
                scale,
            });
        }
        Some(Locks { entries })
    }

    /// [`Locks`] from decoded entries, for tests and `MockBox`.
    pub fn from_entries(entries: Vec<LockEntry>) -> Locks {
        Locks { entries }
    }

    /// Every active lock entry.
    pub fn entries(&self) -> &[LockEntry] {
        &self.entries
    }

    /// Whether `target` is blocked outright on `dir`, by an entry for it or a covering blanket. A
    /// direction weighed between block and pass is not locked.
    ///
    /// [`Direction::Both`] asks about the two fixed signs only. Ask about a relative direction by name: a
    /// target can be blocked against the bearing while both its fixed signs pass.
    pub fn is_locked(&self, target: impl Into<LockTarget>, dir: Direction) -> bool {
        let target = target.into();
        match dir {
            Direction::Both => {
                self.scale_of(target, Direction::Positive) == LOCK_SCALE_BLOCK
                    && self.scale_of(target, Direction::Negative) == LOCK_SCALE_BLOCK
            }
            d => self.scale_of(target, d) == LOCK_SCALE_BLOCK,
        }
    }

    /// Scale in effect on one target and direction: percent of the native value kept;
    /// [`LOCK_SCALE_PASS`] when nothing weighs it.
    ///
    /// [`Direction::Both`] reports the scale that keeps least across every direction, by magnitude,
    /// so a block outranks a reversal of any size (`Positive` blocked with `Against` at `-50` reports
    /// `0`). The box scales a delta by one fixed-direction scale times one bearing-relative scale:
    /// `Negative` 50 with `Against` 40 lands at 20%, while this returns 40. For that figure, ask by
    /// direction and multiply.
    ///
    /// A covering blanket counts. Where several entries cover one direction, the one that keeps least
    /// applies.
    pub fn scale_of(&self, target: impl Into<LockTarget>, dir: Direction) -> i16 {
        let target = target.into();
        // An entry at `Both` holds the two fixed signs, and the relative pair passes.
        let both_signs =
            |e: &LockEntry, dir: Direction| e.direction == Direction::Both && !dir.is_relative();
        let covers = |e: &LockEntry| match e.scope {
            LockScope::Target(t) => t == target,
            LockScope::Blanket(class) => matches!(target, LockTarget::Usage(u) if u.class == class),
        };
        self.entries
            .iter()
            .filter(|e| {
                covers(e) && (e.direction == dir || dir == Direction::Both || both_signs(e, dir))
            })
            .map(|e| e.scale)
            // By magnitude: a signed minimum would rank -50 below 0 and report a reversal over the
            // block applied to the delta.
            .min_by_key(|s| (s.unsigned_abs(), *s))
            .unwrap_or(LOCK_SCALE_PASS)
    }
}

fn decode_scope(cls: u8, id: u16) -> Option<LockScope> {
    Some(match Class::from_u8(cls) {
        Some(class) if id == LOCK_ID_ALL => LockScope::Blanket(class),
        _ => LockScope::Target(LockTarget::from_class_id(cls, id)?),
    })
}
