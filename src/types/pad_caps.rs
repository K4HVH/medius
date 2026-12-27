//! Controller capabilities: the controller half of the unified `RESP(CAPS)`.

use crate::types::{PadAxis, PadButton, PadMotion, PadOutput, PadTouch};

/// Kind of controller the clone presents.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum PadKind {
    /// No controller.
    #[default]
    None = 0,
    /// Xbox One, Xbox Series and licensed controllers.
    Gip = 1,
    /// Xbox 360, and controllers in that mode.
    XInput = 2,
    /// DualSense and DualSense Edge.
    DualSense = 3,
    /// DualShock 4.
    Ds4 = 4,
    /// Switch Pro Controller.
    SwitchPro = 5,
    /// Steam Controller, 2015 and 2026.
    Steam = 6,
    /// A HID joystick or controller, its buttons numbered [`PadButton::N1`] on. A kind this build doesn't
    /// know reads as this too, so check [`PadCaps::has_button`] before using numbered buttons.
    Generic = 7,
}

impl PadKind {
    /// Wire `pad_kind` byte.
    pub const fn as_u8(self) -> u8 {
        self as u8
    }

    /// Decodes a wire `pad_kind` byte; `None` if unknown.
    pub const fn from_u8(v: u8) -> Option<PadKind> {
        Some(match v {
            0 => PadKind::None,
            1 => PadKind::Gip,
            2 => PadKind::XInput,
            3 => PadKind::DualSense,
            4 => PadKind::Ds4,
            5 => PadKind::SwitchPro,
            6 => PadKind::Steam,
            7 => PadKind::Generic,
            _ => return None,
        })
    }
}

/// Cloned controller's capabilities; the controller half of [`Caps`](crate::Caps). Each mask holds one bit
/// per wire id.
///
/// The fields read the same while a dongle has no controller connected;
/// [`Health::pad_attached`](crate::Health::pad_attached) says whether one is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct PadCaps {
    /// Kind of controller.
    pub kind: PadKind,
    /// [`PadButton`] ids the controller has.
    pub buttons: u64,
    /// [`PadAxis`] ids the controller has.
    pub axes: u8,
    /// [`PadMotion`] ids the controller has.
    pub motion: u8,
    /// [`PadTouch`] ids the controller has.
    pub touch: u8,
    /// [`PadOutput`] ids the controller has.
    pub outputs: u16,
}

impl PadCaps {
    /// Whether the controller has `button`.
    pub fn has_button(&self, button: PadButton) -> bool {
        self.buttons >> button.as_u16() & 1 != 0
    }

    /// Whether the controller has `axis`.
    pub fn has_axis(&self, axis: PadAxis) -> bool {
        self.axes >> axis.as_u16() & 1 != 0
    }

    /// Whether the controller has the motion axis `axis`.
    pub fn has_motion(&self, axis: PadMotion) -> bool {
        self.motion >> axis.as_u16() & 1 != 0
    }

    /// Whether the controller reports `finger`.
    pub fn has_touch(&self, finger: PadTouch) -> bool {
        self.touch >> finger.as_u16() & 1 != 0
    }

    /// Whether the controller has `output`.
    pub fn has_output(&self, output: impl Into<PadOutput>) -> bool {
        self.outputs >> output.into().as_u16() & 1 != 0
    }

    // `[kind u8][buttons u64][axes u8][motion u8][touch u8][outputs u16]` (§4.4), 14 bytes. A kind a
    // newer box added reads as generic: the masks still say what the controller has.
    pub(crate) fn from_payload(p: &[u8]) -> Option<PadCaps> {
        let p: &[u8; 14] = p.get(..14)?.try_into().ok()?;
        Some(PadCaps {
            kind: PadKind::from_u8(p[0]).unwrap_or(PadKind::Generic),
            buttons: u64::from_le_bytes([p[1], p[2], p[3], p[4], p[5], p[6], p[7], p[8]]),
            axes: p[9],
            motion: p[10],
            touch: p[11],
            outputs: u16::from_le_bytes([p[12], p[13]]),
        })
    }
}
