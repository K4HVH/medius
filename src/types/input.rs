//! Decoded input edges: what [`Device::input_events`](crate::Device::input_events) yields.

use crate::types::{Axis, ClockDomain, Direction, PadTouch, Touch, Usage};

/// One thing the real device did.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Input {
    /// A button, key, media usage, controller button or finger went down.
    Press(Usage),
    /// A button, key, media usage, controller button or finger came up.
    Release(Usage),
    /// A relative-motion report. Deltas are per report, not cumulative.
    Motion {
        /// Relative X (right positive).
        dx: i16,
        /// Relative Y (down positive).
        dy: i16,
        /// Wheel delta (up positive).
        dz: i16,
        /// AC Pan (horizontal-scroll) delta (right positive).
        pan: i16,
    },
    /// A controller's sticks and triggers, after one of them changed. An axis the controller lacks reads 0.
    PadAxes {
        /// Left stick X (right positive).
        left_x: i16,
        /// Left stick Y (down positive).
        left_y: i16,
        /// Right stick X (right positive).
        right_x: i16,
        /// Right stick Y (down positive).
        right_y: i16,
        /// Left trigger (0 at rest, 65535 fully pulled).
        left_trigger: u16,
        /// Right trigger (0 at rest, 65535 fully pulled).
        right_trigger: u16,
    },
    /// A controller's gyro, in thousandths of a degree a second, and accelerometer, in millionths of g.
    PadMotion {
        gyro_x: i32,
        gyro_y: i32,
        gyro_z: i32,
        accel_x: i32,
        accel_y: i32,
        accel_z: i32,
    },
    /// A finger's contact or position on a controller's touchpad.
    PadTouch {
        /// Which finger.
        finger: PadTouch,
        /// Whether the finger is on the touchpad.
        down: bool,
        /// Its position, or its last one once it lifts.
        at: Touch,
    },
}

impl Input {
    /// Usage the edge is on; `None` for anything else.
    pub fn usage(self) -> Option<Usage> {
        match self {
            Input::Press(u) | Input::Release(u) => Some(u),
            _ => None,
        }
    }

    /// Whether this is a press.
    pub fn is_press(self) -> bool {
        matches!(self, Input::Press(_))
    }

    /// Whether this is a release.
    pub fn is_release(self) -> bool {
        matches!(self, Input::Release(_))
    }

    /// The edge as a [`Direction`]; [`Direction::Both`] for anything else.
    pub fn direction(self) -> Direction {
        match self {
            Input::Press(_) => Direction::PRESS,
            Input::Release(_) => Direction::RELEASE,
            _ => Direction::Both,
        }
    }

    /// Axes a motion report moved, with their deltas; empty for anything else.
    pub fn axes(self) -> impl Iterator<Item = (Axis, i16)> + use<> {
        let d = match self {
            Input::Motion { dx, dy, dz, pan } => [
                (Axis::X, dx),
                (Axis::Y, dy),
                (Axis::Wheel, dz),
                (Axis::Pan, pan),
            ],
            _ => [(Axis::X, 0), (Axis::Y, 0), (Axis::Wheel, 0), (Axis::Pan, 0)],
        };
        d.into_iter().filter(|(_, v)| *v != 0)
    }
}

/// One [`Input`] and when the real device produced it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct InputEvent {
    /// When the report arrived, or the box sent the starting state, in the stamping chip's microseconds.
    pub ts_us: u32,
    /// [`ClockDomain::HostChip`], or [`ClockDomain::DeviceChip`] for what a starting state yields and the
    /// releases on a bus reset or a configuration switch.
    pub clock: ClockDomain,
    /// What happened.
    pub input: Input,
}
