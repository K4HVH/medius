//! `LOCK` vocabulary (§3.8): lock targets, edges, blanket groups, decoded locks.

use crate::protocol::opcode::{
    CLS_PAD_AXIS, CLS_PAD_BTN, CLS_PAD_MOTION, CLS_PAD_OUT, CLS_PAD_TOUCH, LOCK_CLS_AXIS,
    LOCK_ID_ALL, LOCK_SCALE_BLOCK, LOCK_SCALE_PASS,
};
use crate::types::{
    Axis, Class, Direction, PadAxis, PadButton, PadHaptic, PadLight, PadMotion, PadMotor, PadTouch,
    PadTouchAxis, Usage,
};

/// Whole-group blanket: the cursor axes (X+Y), the wheel, every mouse button, key or media usage, or
/// one group of a game pad's controls.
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
    /// Every game pad button.
    PadButtons,
    /// Every stick axis and trigger.
    PadAxes,
    /// Every gyro and accelerometer axis. A clip auto-locks these and [`Blanket::PadTouch`] together.
    PadMotion,
    /// Both fingers on a pad's touchpad. A clip auto-locks these and [`Blanket::PadMotion`] together.
    PadTouch,
    /// Every motor and both haptic actuators. A clip can't auto-lock these.
    PadMotors,
}

impl Blanket {
    /// Every group a clip can auto-lock, which is all native input.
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
    ];

    pub(crate) fn clip_lock_bit(self) -> u8 {
        use crate::protocol::opcode::*;
        match self {
            Blanket::Aim => CLIP_LOCK_AIM,
            Blanket::Wheel => CLIP_LOCK_WHEEL,
            Blanket::Buttons => CLIP_LOCK_BUTTONS,
            Blanket::Keys => CLIP_LOCK_KEYS,
            Blanket::Media => CLIP_LOCK_MEDIA,
            Blanket::PadButtons => CLIP_LOCK_PAD_BUTTONS,
            Blanket::PadAxes => CLIP_LOCK_PAD_AXES,
            Blanket::PadMotion | Blanket::PadTouch => CLIP_LOCK_PAD_MOTION,
            Blanket::PadMotors => 0,
        }
    }
}

pub(crate) fn blanket_scope(scope: &[Blanket]) -> u8 {
    scope.iter().fold(0, |m, b| m | b.clip_lock_bit())
}

pub(crate) fn blanket_from_scope(scope: u8) -> Vec<Blanket> {
    Blanket::ALL
        .iter()
        .copied()
        .filter(|b| scope & b.clip_lock_bit() != 0)
        .collect()
}

/// Addressable control: a relative axis, a momentary usage (button, key, media, pad button, pad finger
/// or keyboard light), or a game pad control that carries a value.
///
/// The box addresses a control the same way everywhere: a [`lock`](crate::Device::lock) weighs it and
/// a [`Transform`](crate::Transform) reads and writes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LockTarget {
    /// A relative axis (X/Y/wheel/pan), locked by sign.
    Axis(Axis),
    /// A momentary usage, locked by press/release edge. Only a transform takes a keyboard light.
    Usage(Usage),
    /// A game pad's stick axis or trigger.
    PadAxis(PadAxis),
    /// A game pad's gyro or accelerometer axis.
    PadMotion(PadMotion),
    /// A game pad's motor: the level the game set.
    PadMotor(PadMotor),
    /// A game pad's haptic actuator: each audio sample the game sent it. Only a lock takes it.
    PadHaptic(PadHaptic),
    /// One axis of a finger's position. Only a transform takes it.
    PadTouchAxis(PadTouchAxis),
    /// A game pad's light. Only a transform takes one, and only [`PadLight::Mute`] or [`PadLight::Guide`].
    PadLight(PadLight),
}

// What a transform treats a control as (§3.15).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ControlKind {
    // Down or up, lit or dark.
    Switch,
    // Counts in one native report.
    Motion,
    // A number the control holds.
    Value,
}

impl LockTarget {
    // `None` for a control no transform takes.
    pub(crate) fn kind(self) -> Option<ControlKind> {
        Some(match self {
            LockTarget::Usage(_) => ControlKind::Switch,
            LockTarget::Axis(_) => ControlKind::Motion,
            LockTarget::PadAxis(_)
            | LockTarget::PadMotion(_)
            | LockTarget::PadMotor(_)
            | LockTarget::PadTouchAxis(_)
            | LockTarget::PadLight(PadLight::Mute | PadLight::Guide) => ControlKind::Value,
            LockTarget::PadHaptic(_) | LockTarget::PadLight(_) => return None,
        })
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
            CLS_PAD_OUT => PadMotor::from_u16(id)
                .map(LockTarget::PadMotor)
                .or_else(|| PadHaptic::from_u16(id).map(LockTarget::PadHaptic))
                .or_else(|| PadLight::from_u16(id).map(LockTarget::PadLight))?,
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

// What a `LOCK` can do to a control, by the sides its value has (§3.8).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LockShape {
    // An axis with two signs and a bearing: every direction, and a negative scale.
    Signed,
    // A trigger: no negative side, but a bearing.
    Level,
    // A motor or haptic actuator: no negative side and no bearing.
    Output,
    // A momentary usage: two edges and one bit.
    Edge,
}

impl LockShape {
    // `None` for an id its class doesn't lock. A class blanket is asked about id by id.
    pub(crate) fn of(class: u8, id: u16) -> Option<LockShape> {
        Some(match class {
            LOCK_CLS_AXIS => LockShape::Signed,
            CLS_PAD_AXIS if PadAxis::from_u16(id)?.is_trigger() => LockShape::Level,
            CLS_PAD_AXIS => LockShape::Signed,
            CLS_PAD_MOTION => PadMotion::from_u16(id).map(|_| LockShape::Signed)?,
            CLS_PAD_OUT if PadMotor::from_u16(id).is_some() => LockShape::Output,
            CLS_PAD_OUT => PadHaptic::from_u16(id).map(|_| LockShape::Output)?,
            _ => LockShape::Edge,
        })
    }

    pub(crate) fn has_bearing(self) -> bool {
        matches!(self, LockShape::Signed | LockShape::Level)
    }

    pub(crate) fn has_negative_side(self) -> bool {
        matches!(self, LockShape::Signed | LockShape::Edge)
    }

    pub(crate) fn takes(self, direction: Direction, scale: i16) -> bool {
        let direction_ok = match direction {
            Direction::Both | Direction::Positive => true,
            Direction::Negative => self.has_negative_side(),
            Direction::With | Direction::Against => self.has_bearing(),
        };
        direction_ok && (scale >= 0 || self == LockShape::Signed)
    }
}

// The ids a `LOCK` to `(class, id)` writes: each one of a game pad class for its blanket, else `id`
// alone.
pub(crate) fn lock_ids(class: u8, id: u16) -> impl Iterator<Item = u16> {
    // PAD_BTN is the longest class, and its ids end at 63.
    let pad_blanket = id == LOCK_ID_ALL && (CLS_PAD_BTN..=CLS_PAD_OUT).contains(&class);
    let ids = if pad_blanket { 0..64 } else { 0..0 };
    let named = ids.filter(move |&i| match class {
        CLS_PAD_BTN => PadButton::from_u16(i).is_some(),
        CLS_PAD_TOUCH => PadTouch::from_u16(i).is_some(),
        _ => LockShape::of(class, i).is_some(),
    });
    named.chain((!pad_blanket).then_some(id))
}

/// What a `RESP(LOCKS)` entry addresses: a [`LockTarget`], or a whole-[`Class`] blanket.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LockScope {
    /// One control.
    Target(LockTarget),
    /// Every usage of the class. The box reports a pad blanket control by control instead.
    Blanket(Class),
}

/// Decoded `RESP(LOCKS)` entry (§4.8): what is weighed, in which direction, by how much.
///
/// Mirrors the `LOCK` frame field for field, so it replays as sent. Only directions not at
/// [`LOCK_SCALE_PASS`] are reported; a target absent from the reply is relayed unchanged.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LockEntry {
    /// What this entry weighs.
    pub scope: LockScope,
    /// Which direction of it.
    pub direction: Direction,
    /// Percent of the native value kept: 0 blocks, 100 passes, >100 amplifies, and a negative scale
    /// reverses what it keeps. A momentary usage carries one bit, so the box stores a block or a pass
    /// and never reports a value between.
    ///
    /// This is the figure the box applies, which can differ from the one sent. In
    /// [`BearingMode::Vector`](crate::BearingMode) one relative scale (the lower of X's and Y's)
    /// governs both axes, and both relative entries carry it. Each stick of a pad does the same.
    pub scale: i16,
}

impl LockEntry {
    /// Whether this entry blocks its direction outright.
    pub fn is_block(&self) -> bool {
        self.scale == LOCK_SCALE_BLOCK
    }
}

/// Decoded `RESP(LOCKS)` (§4.8): every active lock across every class.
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
    /// [`Direction::Both`] asks about the two fixed signs only, or the positive one alone on a trigger,
    /// motor or haptic actuator, which has no negative side. Ask about a relative direction by name: a
    /// target can be blocked against the bearing while both its fixed signs pass.
    pub fn is_locked(&self, target: impl Into<LockTarget>, dir: Direction) -> bool {
        let target = target.into();
        match dir {
            Direction::Both => {
                let (class, id) = target.class_id();
                let one_sided = LockShape::of(class, id).is_some_and(|s| !s.has_negative_side());
                self.scale_of(target, Direction::Positive) == LOCK_SCALE_BLOCK
                    && (one_sided || self.scale_of(target, Direction::Negative) == LOCK_SCALE_BLOCK)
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
        let covers = |e: &LockEntry| match e.scope {
            LockScope::Target(t) => t == target,
            LockScope::Blanket(class) => matches!(target, LockTarget::Usage(u) if u.class == class),
        };
        self.entries
            .iter()
            .filter(|e| covers(e) && (dir == Direction::Both || e.direction.admits(dir)))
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
