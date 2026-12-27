//! Decoded `RESP(CAPS)`: capabilities of the whole cloned device (§4.4).

use super::{KbdCaps, MouseCaps, PadCaps, PadKind};
use crate::protocol::opcode::{
    CAP_PAN, CAP_REPORT_ID, CAP_WHEEL, CAP_X, CAP_Y, CAPS_CD_KBD, CAPS_CD_MOUSE, KBC_CONSUMER,
    KBC_NKRO, KBC_REPORT_ID, KBC_SYSTEM, RESP_CAPS_LEN,
};

/// Capability summary of the cloned device, mouse, keyboard and controller, from one
/// [`caps()`](crate::Device::caps) query.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Caps {
    /// Mouse capabilities (all-zero when no mouse is bound).
    pub mouse: MouseCaps,
    /// Keyboard capabilities (all-zero when no keyboard is bound).
    pub keyboard: KbdCaps,
    /// Mouse class is change-driven; always `false`, as mouse motion is continuous.
    pub mouse_change_driven: bool,
    /// Keyboard/media class is change-driven; `true` when a keyboard is bound, as it reports only on
    /// a key change.
    pub kbd_change_driven: bool,
    /// Controller capabilities (all-zero when the clone has no controller).
    pub pad: PadCaps,
}

impl Caps {
    /// Whether a mouse interface is bound.
    pub fn has_mouse(&self) -> bool {
        self.mouse.n_buttons > 0 || self.mouse.has_x || self.mouse.has_y || self.mouse.has_wheel
    }

    /// Whether a keyboard interface is bound.
    pub fn has_keyboard(&self) -> bool {
        self.keyboard.n_keys > 0 || self.keyboard.has_consumer || self.keyboard.has_system
    }

    /// Whether the clone has a controller. A keyboard that also presents one has both, and its
    /// [`DeviceInfo::kind`](crate::DeviceInfo::kind) stays keyboard.
    pub fn has_pad(&self) -> bool {
        self.pad.kind != PadKind::None
    }

    /// Whether the clone is a composite (multi-HID-interface) device.
    pub fn is_composite(&self) -> bool {
        self.mouse.n_hid > 1
    }

    /// `[what][n_buttons][axis_flags][n_hid][n_keys][kbd_flags][change_driven]`, the controller's 14 bytes,
    /// then `[key_lights u64]`.
    pub(crate) fn from_payload(p: &[u8]) -> Option<Caps> {
        if p.len() < RESP_CAPS_LEN {
            return None;
        }
        let axis = p[2];
        let kf = p[5];
        let cd = p[6];
        Some(Caps {
            mouse: MouseCaps {
                n_buttons: p[1],
                has_x: axis & CAP_X != 0,
                has_y: axis & CAP_Y != 0,
                has_wheel: axis & CAP_WHEEL != 0,
                pan: axis & CAP_PAN != 0,
                has_report_id: axis & CAP_REPORT_ID != 0,
                n_hid: p[3],
            },
            keyboard: KbdCaps {
                n_keys: p[4],
                nkro: kf & KBC_NKRO != 0,
                has_consumer: kf & KBC_CONSUMER != 0,
                has_system: kf & KBC_SYSTEM != 0,
                has_report_id: kf & KBC_REPORT_ID != 0,
                lights: u64::from_le_bytes(p[21..29].try_into().ok()?),
            },
            mouse_change_driven: cd & CAPS_CD_MOUSE != 0,
            kbd_change_driven: cd & CAPS_CD_KBD != 0,
            pad: PadCaps::from_payload(&p[7..])?,
        })
    }
}
