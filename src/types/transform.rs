//! `TRANSFORM` vocabulary: one control given to another, and decoded `RESP(TRANSFORMS)`.

use crate::protocol::opcode::{
    TF_COPY, TF_ENTRY, TF_F_FULL, TF_OP_COUNT, TF_REMAP, TF_SWAP, TF_UNIT, TRANSFORM_MAX_ENTRIES,
};
use crate::types::LockTarget;
use crate::types::lock::ControlKind;

/// Operation a [`Transform`] performs. To weigh or reverse a control in place, use
/// [`scale`](crate::Device::scale).
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TransformOp {
    /// The destination gets the source, and the source reads as untouched.
    Remap = TF_REMAP,
    /// Two controls exchanged: two remaps, one each way.
    Swap = TF_SWAP,
    /// The destination gets the source, and the source stays.
    Copy = TF_COPY,
}

// `Copy` is the last op in the dense op space. A box op with no variant decodes as `None`, and its
// readback row is dropped unmarked.
const _: () = assert!(TF_COPY + 1 == TF_OP_COUNT);

impl TransformOp {
    /// Wire `op` byte.
    pub const fn as_u8(self) -> u8 {
        self as u8
    }

    /// Decodes a wire `op` byte; `None` if unknown.
    pub fn from_u8(v: u8) -> Option<TransformOp> {
        Some(match v {
            TF_REMAP => TransformOp::Remap,
            TF_SWAP => TransformOp::Swap,
            TF_COPY => TransformOp::Copy,
            _ => return None,
        })
    }

    /// Whether this op takes `source` and `dest`: two different controls, with a haptic only as
    /// the source of a remap or copy.
    pub fn admits(self, source: LockTarget, dest: LockTarget) -> bool {
        // A haptic plays the game's audio, and nothing sets an audio stream.
        let set = |t| !matches!(t, LockTarget::PadHaptic(_));
        source != dest && set(dest) && (self != TransformOp::Swap || set(source))
    }
}

/// Key of one transform-table entry; setting a second transform with the same key overwrites the
/// first's op, level and amount.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TransformKey {
    /// Control read.
    pub source: LockTarget,
    /// Control written.
    pub dest: LockTarget,
    /// Sign of the level: -1, 1, or 0 without one.
    pub side: i8,
}

/// Transform: an [operation](TransformOp) that gives the [`source`](Transform::source) control to the
/// [`dest`](Transform::dest) control.
///
/// What it does depends on the kind of control at each end. A switch is down or up: a button, key, media
/// usage, finger or keyboard light. Motion is a mouse axis. A value is any other [`LockTarget`], by the
/// number given there.
///
/// | Source | To a switch | To a value | To motion |
/// |---|---|---|---|
/// | Switch | down while the source is | the amount while down | the amount in counts a second while down |
/// | Value | down while past the level | source × factor | source × factor, in counts a second |
/// | Motion | one press each time its counts add up to the level | counts a second × factor | source × factor |
///
/// A swap runs both ways. The level is for the way that ends at a switch, and the amount for the way that
/// ends at a value or motion. Between a value and motion, the way back takes the factor's inverse; between
/// two values or two mouse axes, both ways take the factor.
///
/// A trigger effect keeps the game's zones and type at the strength given, or is feedback over the whole
/// pull where the game set none. A colour light keeps the game's colour at the brightness given, or is
/// white where the game's is black. Nothing sets the audio a haptic plays, so one is only the
/// source of a remap or copy.
///
/// ```
/// # use medius::{Axis, Key, PadAxis, PadButton, PadMotor, Transform};
/// Transform::copy(PadAxis::RightTrigger, PadMotor::Low);                  // the trigger drives a motor
/// Transform::remap(PadAxis::LeftX, PadButton::DpadLeft).past(-16000);     // half left presses the D-pad
/// Transform::remap(Key::W, PadAxis::LeftY).amount(-32768);                // W pushes the stick up
/// Transform::copy(PadAxis::LeftY, PadAxis::RightY).scaled(-0.5);          // half as far, reversed
/// Transform::swap(PadAxis::RightX, Axis::X).scaled(0.05);                 // stick to mouse, mouse to stick
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Transform {
    /// Operation.
    pub op: TransformOp,
    /// Control read.
    pub source: LockTarget,
    /// Control written.
    pub dest: LockTarget,
    /// Level a value is past, or the counts for each press, with a sign; 0 where no way ends at a switch
    /// from a number.
    pub level: i32,
    /// What a switch gives, or a factor in 65536ths; 0 where every way ends at a switch.
    pub amount: i32,
}

impl Transform {
    /// Transform from an explicit op, source and destination, with no level, and a factor of 1 where neither
    /// end is a switch.
    pub fn new(
        op: TransformOp,
        source: impl Into<LockTarget>,
        dest: impl Into<LockTarget>,
    ) -> Transform {
        let (source, dest) = (source.into(), dest.into());
        Transform {
            op,
            source,
            dest,
            level: 0,
            amount: default_amount(source, dest),
        }
    }

    /// Exchange two controls.
    pub fn swap(a: impl Into<LockTarget>, b: impl Into<LockTarget>) -> Transform {
        Transform::new(TransformOp::Swap, a, b)
    }

    /// Give the destination the source, which then reads as untouched.
    pub fn remap(source: impl Into<LockTarget>, dest: impl Into<LockTarget>) -> Transform {
        Transform::new(TransformOp::Remap, source, dest)
    }

    /// Give the destination the source, which stays.
    pub fn copy(source: impl Into<LockTarget>, dest: impl Into<LockTarget>) -> Transform {
        Transform::new(TransformOp::Copy, source, dest)
    }

    /// Level a value is past while the switch is down, or the counts of a mouse axis for each press. The
    /// sign picks the side: 16000 is 16000 and up, -16000 is -16000 and down.
    pub fn past(mut self, level: i32) -> Transform {
        self.level = level;
        self
    }

    /// What a switch gives while it's down, or between two other controls the factor in 65536ths.
    pub fn amount(mut self, amount: i32) -> Transform {
        self.amount = amount;
        self
    }

    /// Factor between two values or mouse axes: 0.5 halves, -1.0 reverses.
    pub fn scaled(self, factor: f64) -> Transform {
        self.amount((factor * f64::from(TF_UNIT)).round() as i32)
    }

    /// The entry's key.
    pub fn key(&self) -> TransformKey {
        TransformKey {
            source: self.source,
            dest: self.dest,
            side: self.level.signum() as i8,
        }
    }

    // The kinds each way starts and ends at: a swap runs both.
    fn ways(&self) -> impl Iterator<Item = (ControlKind, ControlKind)> {
        let (source, dest) = (self.source.kind(), self.dest.kind());
        let back = (self.op == TransformOp::Swap).then_some((dest, source));
        std::iter::once((source, dest)).chain(back)
    }

    pub(crate) fn takes_level(&self) -> bool {
        self.ways()
            .any(|(from, to)| to == ControlKind::Switch && from != ControlKind::Switch)
    }

    pub(crate) fn takes_amount(&self) -> bool {
        self.ways().any(|(_, to)| to != ControlKind::Switch)
    }

    // The level and amount the frame carries, or `None` where the 8-byte frame says the same.
    pub(crate) fn wire_level_amount(&self) -> Option<(i32, i32)> {
        let plain = self.source.kind() == self.dest.kind()
            && self.level == 0
            && self.amount == default_amount(self.source, self.dest);
        (!plain).then_some((self.level, self.amount))
    }
}

pub(crate) fn default_amount(source: LockTarget, dest: LockTarget) -> i32 {
    if source.kind() == ControlKind::Switch || dest.kind() == ControlKind::Switch {
        0
    } else {
        TF_UNIT
    }
}

/// Decoded `RESP(TRANSFORMS)`: the transform table as the commands that rebuild it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Transforms {
    /// The box refused an entry because the table was full. Removing any entry clears this.
    pub table_full: bool,
    /// One entry per installed transform. Each reads the native value, and what several give one control
    /// adds up, so their order doesn't matter.
    pub entries: Vec<Transform>,
}

impl Transforms {
    /// Max entries the box holds.
    pub const CAPACITY: usize = TRANSFORM_MAX_ENTRIES;

    /// `[what][flags u8][n u8]` then `n` × `[op u8][sclass u8][sid u16][dclass u8][did u16][level i32]
    /// [amount i32]`, with no `state` byte per entry.
    pub(crate) fn from_payload(p: &[u8]) -> Option<Transforms> {
        if p.len() < 3 {
            return None;
        }
        let table_full = p[1] & TF_F_FULL != 0;
        let n = p[2] as usize;
        let mut entries = Vec::with_capacity(n);
        for i in 0..n {
            let o = 3 + TF_ENTRY * i;
            let row = p.get(o..o + TF_ENTRY)?;
            let i32_at =
                |i: usize| i32::from_le_bytes([row[i], row[i + 1], row[i + 2], row[i + 3]]);
            // An op or class a newer box added skips this entry; the rest of the table still reads.
            let (Some(op), Some(source), Some(dest)) = (
                TransformOp::from_u8(row[0]),
                LockTarget::from_class_id(row[1], u16::from_le_bytes([row[2], row[3]])),
                LockTarget::from_class_id(row[4], u16::from_le_bytes([row[5], row[6]])),
            ) else {
                continue;
            };
            entries.push(Transform {
                op,
                source,
                dest,
                level: i32_at(7),
                amount: i32_at(11),
            });
        }
        Some(Transforms {
            table_full,
            entries,
        })
    }
}
