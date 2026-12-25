//! Controller vocabulary: control ids, and a finger's position.

use crate::types::LockTarget;

// The discriminants are the wire ids.
macro_rules! pad_ids {
    ($(#[$meta:meta])* $name:ident { $($(#[$vmeta:meta])* $variant:ident = $id:literal,)+ }) => {
        $(#[$meta])*
        #[repr(u16)]
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub enum $name {
            $($(#[$vmeta])* $variant = $id,)+
        }

        impl $name {
            /// Every one, in wire-id order.
            pub const ALL: &'static [$name] = &[$($name::$variant,)+];

            /// Wire id.
            pub const fn as_u16(self) -> u16 {
                self as u16
            }

            /// Decodes a wire id; `None` for an id nothing here names.
            pub const fn from_u16(id: u16) -> Option<$name> {
                Some(match id {
                    $($id => $name::$variant,)+
                    _ => return None,
                })
            }
        }
    };
}

pad_ids! {
    /// Controller button.
    ///
    /// `South` to `Misc6` are the same buttons on every kind of controller the box knows the layout of. `N1`
    /// to `N32` are the numbered buttons of a generic controller, whose descriptor doesn't say which one is
    /// A. [`PadCaps::has_button`](crate::PadCaps::has_button) says which the cloned controller has.
    PadButton {
        /// A on an Xbox controller, cross on a PlayStation controller.
        South = 0,
        /// B, or circle.
        East = 1,
        /// X, or square.
        West = 2,
        /// Y, or triangle.
        North = 3,
        /// View, Create, Share or minus.
        Back = 4,
        /// The Xbox, PS or Home button.
        Guide = 5,
        /// Menu, Options or plus.
        Start = 6,
        /// Left stick click.
        LeftStick = 7,
        /// Right stick click.
        RightStick = 8,
        LeftShoulder = 9,
        RightShoulder = 10,
        DpadUp = 11,
        DpadDown = 12,
        DpadLeft = 13,
        DpadRight = 14,
        /// Share on an Xbox Series controller, mute on a DualSense, capture on a Switch Pro.
        Misc1 = 15,
        RightPaddle1 = 16,
        LeftPaddle1 = 17,
        RightPaddle2 = 18,
        LeftPaddle2 = 19,
        /// Touchpad click.
        Touchpad = 20,
        Misc2 = 21,
        Misc3 = 22,
        Misc4 = 23,
        Misc5 = 24,
        Misc6 = 25,
        /// Button 1 of a generic controller.
        N1 = 32,
        N2 = 33,
        N3 = 34,
        N4 = 35,
        N5 = 36,
        N6 = 37,
        N7 = 38,
        N8 = 39,
        N9 = 40,
        N10 = 41,
        N11 = 42,
        N12 = 43,
        N13 = 44,
        N14 = 45,
        N15 = 46,
        N16 = 47,
        N17 = 48,
        N18 = 49,
        N19 = 50,
        N20 = 51,
        N21 = 52,
        N22 = 53,
        N23 = 54,
        N24 = 55,
        N25 = 56,
        N26 = 57,
        N27 = 58,
        N28 = 59,
        N29 = 60,
        N30 = 61,
        N31 = 62,
        /// Button 32 of a generic controller.
        N32 = 63,
    }
}

pad_ids! {
    /// Stick axis or trigger of a controller. Full stick is -32768 to 32767; full trigger is 0 to 65535.
    PadAxis {
        /// Left stick X (right positive).
        LeftX = 0,
        /// Left stick Y (down positive).
        LeftY = 1,
        /// Right stick X (right positive).
        RightX = 2,
        /// Right stick Y (down positive).
        RightY = 3,
        /// Left trigger (0 at rest).
        LeftTrigger = 4,
        /// Right trigger (0 at rest).
        RightTrigger = 5,
    }
}

pad_ids! {
    /// Gyro axis, in thousandths of a degree a second, or accelerometer axis, in millionths of g. A
    /// controller lying flat reads about 1,000,000 on `AccelY`.
    PadMotion {
        GyroX = 0,
        GyroY = 1,
        GyroZ = 2,
        AccelX = 3,
        AccelY = 4,
        AccelZ = 5,
    }
}

pad_ids! {
    /// Finger on a controller's touchpad.
    PadTouch {
        /// First finger, or a Steam Controller's left trackpad.
        First = 0,
        /// Second finger, or a Steam Controller's right trackpad.
        Second = 1,
    }
}

pad_ids! {
    /// One axis of a finger's position, as an offset from the touchpad's centre: -32768 to 32767, and 0
    /// while the finger is up.
    PadTouchAxis {
        /// First finger's X (right positive).
        FirstX = 2,
        /// First finger's Y (down positive).
        FirstY = 3,
        /// Second finger's X (right positive).
        SecondX = 4,
        /// Second finger's Y (down positive).
        SecondY = 5,
    }
}

/// Stick of a controller, both axes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum PadStick {
    Left,
    Right,
}

impl PadStick {
    /// Both sticks.
    pub const ALL: &'static [PadStick] = &[PadStick::Left, PadStick::Right];
}

/// Trigger of a controller: its pull, or the effect on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum PadTrigger {
    Left,
    Right,
}

impl PadTrigger {
    /// Both triggers.
    pub const ALL: &'static [PadTrigger] = &[PadTrigger::Left, PadTrigger::Right];
}

pad_ids! {
    /// Motor of a controller. A level is 0 to 65535.
    PadMotor {
        /// The heavy motor.
        Low = 0,
        /// The light motor.
        High = 1,
        LeftTrigger = 2,
        RightTrigger = 3,
    }
}

pad_ids! {
    /// Haptic of a controller, driven by audio samples.
    PadHaptic {
        Left = 4,
        Right = 5,
    }
}

pad_ids! {
    /// Light on a controller.
    PadLight {
        Colour = 8,
        /// The player lights.
        Player = 9,
        /// The mute button's light.
        Mute = 10,
        /// The guide button's light.
        Guide = 11,
    }
}

pad_ids! {
    /// Anything the game sends a controller.
    PadOutput {
        /// The heavy motor.
        MotorLow = 0,
        /// The light motor.
        MotorHigh = 1,
        MotorLeftTrigger = 2,
        MotorRightTrigger = 3,
        HapticLeft = 4,
        HapticRight = 5,
        /// The left trigger's effect.
        EffectLeft = 6,
        /// The right trigger's effect.
        EffectRight = 7,
        LightColour = 8,
        /// The player lights.
        LightPlayer = 9,
        /// The mute button's light.
        LightMute = 10,
        /// The guide button's light.
        LightGuide = 11,
    }
}

impl From<PadMotor> for PadOutput {
    fn from(m: PadMotor) -> PadOutput {
        match m {
            PadMotor::Low => PadOutput::MotorLow,
            PadMotor::High => PadOutput::MotorHigh,
            PadMotor::LeftTrigger => PadOutput::MotorLeftTrigger,
            PadMotor::RightTrigger => PadOutput::MotorRightTrigger,
        }
    }
}

impl From<PadHaptic> for PadOutput {
    fn from(h: PadHaptic) -> PadOutput {
        match h {
            PadHaptic::Left => PadOutput::HapticLeft,
            PadHaptic::Right => PadOutput::HapticRight,
        }
    }
}

impl From<PadLight> for PadOutput {
    fn from(l: PadLight) -> PadOutput {
        match l {
            PadLight::Colour => PadOutput::LightColour,
            PadLight::Player => PadOutput::LightPlayer,
            PadLight::Mute => PadOutput::LightMute,
            PadLight::Guide => PadOutput::LightGuide,
        }
    }
}

/// Finger position across a controller's touchpad.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Touch {
    /// 0 at the left edge, 65535 at the right.
    pub x: u16,
    /// 0 at the top edge, 65535 at the bottom.
    pub y: u16,
}

impl Touch {
    /// Position from X and Y.
    pub const fn at(x: u16, y: u16) -> Touch {
        Touch { x, y }
    }
}

impl From<PadAxis> for LockTarget {
    fn from(a: PadAxis) -> LockTarget {
        LockTarget::PadAxis(a)
    }
}
impl From<PadMotion> for LockTarget {
    fn from(m: PadMotion) -> LockTarget {
        LockTarget::PadMotion(m)
    }
}
impl From<PadMotor> for LockTarget {
    fn from(m: PadMotor) -> LockTarget {
        LockTarget::PadMotor(m)
    }
}
impl From<PadHaptic> for LockTarget {
    fn from(h: PadHaptic) -> LockTarget {
        LockTarget::PadHaptic(h)
    }
}
impl From<PadTouchAxis> for LockTarget {
    fn from(a: PadTouchAxis) -> LockTarget {
        LockTarget::PadTouchAxis(a)
    }
}
impl From<PadLight> for LockTarget {
    fn from(l: PadLight) -> LockTarget {
        LockTarget::PadLight(l)
    }
}
impl From<PadOutput> for LockTarget {
    fn from(o: PadOutput) -> LockTarget {
        match o {
            PadOutput::MotorLow => PadMotor::Low.into(),
            PadOutput::MotorHigh => PadMotor::High.into(),
            PadOutput::MotorLeftTrigger => PadMotor::LeftTrigger.into(),
            PadOutput::MotorRightTrigger => PadMotor::RightTrigger.into(),
            PadOutput::HapticLeft => PadHaptic::Left.into(),
            PadOutput::HapticRight => PadHaptic::Right.into(),
            PadOutput::EffectLeft => LockTarget::PadEffect(PadTrigger::Left),
            PadOutput::EffectRight => LockTarget::PadEffect(PadTrigger::Right),
            PadOutput::LightColour => PadLight::Colour.into(),
            PadOutput::LightPlayer => PadLight::Player.into(),
            PadOutput::LightMute => PadLight::Mute.into(),
            PadOutput::LightGuide => PadLight::Guide.into(),
        }
    }
}
