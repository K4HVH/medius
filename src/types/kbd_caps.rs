//! Keyboard capabilities: the keyboard half of the unified `RESP(CAPS)` (§4.4).

use crate::types::KeyLight;

/// Cloned keyboard's capabilities; the keyboard half of [`Caps`](crate::Caps).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct KbdCaps {
    /// Keycode-array slots the report carries, or `0xFF` when the keyboard uses an NKRO bitmap.
    pub n_keys: u8,
    /// Keys are an NKRO bitmap (no rollover limit), not a fixed keycode array.
    pub nkro: bool,
    /// A Consumer (media-key) collection is present; media injection and catch work.
    pub has_consumer: bool,
    /// A System-control collection is present (relayed only; not injectable).
    pub has_system: bool,
    /// The keyboard report sits behind a HID report ID.
    pub has_report_id: bool,
    /// Lights the keyboard has, one bit for each LED usage; [`has_light`](Self::has_light) reads it.
    pub lights: u64,
}

impl KbdCaps {
    /// Whether the keyboard has `light`.
    pub fn has_light(&self, light: KeyLight) -> bool {
        self.lights.checked_shr(light.as_u16().into()).unwrap_or(0) & 1 != 0
    }
}
