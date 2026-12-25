//! Drive for the injection verbs: `move` drives a [`Motion`], `inject` sets a momentary
//! [`Usage`](crate::Usage).

use crate::protocol::opcode::{
    INJ_MOTION_ACCEL, INJ_MOTION_CURSOR, INJ_MOTION_FIRST_FINGER, INJ_MOTION_GYRO,
    INJ_MOTION_LEFT_STICK, INJ_MOTION_LEFT_TRIGGER, INJ_MOTION_PAN, INJ_MOTION_RIGHT_STICK,
    INJ_MOTION_RIGHT_TRIGGER, INJ_MOTION_SECOND_FINGER, INJ_MOTION_WHEEL, MV_F_DISCARD, MV_F_FLUSH,
    MV_F_NOW,
};
use crate::types::{PadStick, PadTouch, PadTrigger};

/// What a [`move_axis`](crate::Device::move_axis) moves: a mouse axis by a delta, or a stick, trigger,
/// motion sensor or finger to a value that stays until its next move.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Motion {
    /// X and Y cursor axes together.
    Cursor { dx: i16, dy: i16 },
    /// Wheel (vertical scroll).
    Wheel(i16),
    /// AC Pan (horizontal scroll), a full peer of the wheel.
    Pan(i16),
    /// Both axes of a stick; see [`move_stick`](crate::Device::move_stick).
    Stick { stick: PadStick, x: i32, y: i32 },
    /// A trigger's pull; see [`move_trigger`](crate::Device::move_trigger).
    Trigger { trigger: PadTrigger, value: i32 },
    /// The gyro; see [`move_gyro`](crate::Device::move_gyro).
    Gyro { x: i32, y: i32, z: i32 },
    /// The accelerometer; see [`move_accel`](crate::Device::move_accel).
    Accel { x: i32, y: i32, z: i32 },
    /// An injected finger's position; see [`move_finger`](crate::Device::move_finger).
    Finger { finger: PadTouch, x: u16, y: u16 },
}

impl Motion {
    pub(crate) fn is_pad(self) -> bool {
        !matches!(
            self,
            Motion::Cursor { .. } | Motion::Wheel(_) | Motion::Pan(_)
        )
    }

    // `[motion u8][fields]` (§3.1), without `MOVE`'s flags.
    pub(crate) fn fields(self) -> Vec<u8> {
        fn le<const N: usize, const M: usize>(motion: u8, values: [[u8; N]; M]) -> Vec<u8> {
            [&[motion], values.as_flattened()].concat()
        }
        match self {
            Motion::Cursor { dx, dy } => le(INJ_MOTION_CURSOR, [dx, dy].map(i16::to_le_bytes)),
            Motion::Wheel(dz) => le(INJ_MOTION_WHEEL, [dz.to_le_bytes()]),
            Motion::Pan(dpan) => le(INJ_MOTION_PAN, [dpan.to_le_bytes()]),
            Motion::Stick { stick, x, y } => {
                let motion = match stick {
                    PadStick::Left => INJ_MOTION_LEFT_STICK,
                    PadStick::Right => INJ_MOTION_RIGHT_STICK,
                };
                le(motion, [x, y].map(i32::to_le_bytes))
            }
            Motion::Trigger { trigger, value } => {
                let motion = match trigger {
                    PadTrigger::Left => INJ_MOTION_LEFT_TRIGGER,
                    PadTrigger::Right => INJ_MOTION_RIGHT_TRIGGER,
                };
                le(motion, [value.to_le_bytes()])
            }
            Motion::Gyro { x, y, z } => le(INJ_MOTION_GYRO, [x, y, z].map(i32::to_le_bytes)),
            Motion::Accel { x, y, z } => le(INJ_MOTION_ACCEL, [x, y, z].map(i32::to_le_bytes)),
            Motion::Finger { finger, x, y } => {
                let motion = match finger {
                    PadTouch::First => INJ_MOTION_FIRST_FINGER,
                    PadTouch::Second => INJ_MOTION_SECOND_FINGER,
                };
                le(motion, [x, y].map(u16::to_le_bytes))
            }
        }
    }
}

/// Whether a move obeys [`set_movement_riding`](crate::Device::set_movement_riding) and
/// [`set_spread`](crate::Device::set_spread) or bypasses them: the `NOW` bit of the `MOVE` flags byte.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum MoveTiming {
    /// Follow both options. With riding on, a delta waits for a native cursor-motion report to carry
    /// it. Off (the box default): nothing waits. A controller's value never waits.
    #[default]
    Ride = 0,
    /// Emit whole in the next report, native or one the box makes, whatever the options.
    Now = MV_F_NOW,
}

/// What a move does to motion the box already holds for a ride: the `FLUSH` and `DISCARD` bits of
/// the `MOVE` flags byte. A move with either skips spreading.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum PendingMotion {
    /// Leave held motion for its ride.
    #[default]
    Keep = 0,
    /// Emit held motion now, ignoring the ride window.
    Flush = MV_F_FLUSH,
    /// Drop held motion. Motion sent with [`MoveTiming::Now`] is untouched.
    Discard = MV_F_DISCARD,
}

impl MoveTiming {
    /// Bit contributed to the wire `flags` byte.
    pub fn as_u8(self) -> u8 {
        self as u8
    }

    /// Decodes a wire `flags` byte's `NOW` bit.
    pub fn from_flags(flags: u8) -> MoveTiming {
        if flags & MV_F_NOW != 0 {
            MoveTiming::Now
        } else {
            MoveTiming::Ride
        }
    }
}

impl PendingMotion {
    /// Bits contributed to the wire `flags` byte.
    pub fn as_u8(self) -> u8 {
        self as u8
    }

    /// Decodes a wire `flags` byte; `None` if it sets both `FLUSH` and `DISCARD`, which the box
    /// refuses as contradictory.
    pub fn from_flags(flags: u8) -> Option<PendingMotion> {
        Some(match flags & (MV_F_FLUSH | MV_F_DISCARD) {
            0 => PendingMotion::Keep,
            MV_F_FLUSH => PendingMotion::Flush,
            MV_F_DISCARD => PendingMotion::Discard,
            _ => return None,
        })
    }
}
