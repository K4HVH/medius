//! Input vocabulary: a momentary [`Usage`] (`(class, id)`) and a relative [`Axis`].

use crate::protocol::opcode::{
    CLS_KEY_LIGHT, CLS_PAD_BTN, CLS_PAD_TOUCH, INJ_BTN, INJ_KEY, INJ_MEDIA, LOCK_AXIS_PAN,
    LOCK_AXIS_WHEEL, LOCK_AXIS_X, LOCK_AXIS_Y,
};
use crate::types::{Button, Key, KeyLight, MediaKey, PadButton, PadTouch};

/// Class of a momentary [`Usage`]; the discriminant is the wire `class` byte (as in `INJECT`).
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Class {
    /// Mouse button (id = button id, 0=Left..4=Side2).
    Button = INJ_BTN,
    /// Keyboard key (id = HID keycode; 0xE0..0xE7 = modifier).
    Key = INJ_KEY,
    /// Media / Consumer usage (id = 16-bit Consumer usage).
    Media = INJ_MEDIA,
    /// Game pad button (id = [`PadButton`]).
    PadButton = CLS_PAD_BTN,
    /// Finger on a game pad's touchpad (id = [`PadTouch`]).
    PadTouch = CLS_PAD_TOUCH,
    /// Light on a keyboard (id = HID LED usage), held while it's lit. The PC sets it, so injects and locks
    /// refuse one: set it with [`output`](crate::Device::output).
    KeyLight = CLS_KEY_LIGHT,
}

impl Class {
    /// Wire `class` byte.
    pub fn as_u8(self) -> u8 {
        self as u8
    }

    /// Decodes a wire `class` byte; `None` if unknown.
    pub fn from_u8(v: u8) -> Option<Class> {
        Some(match v {
            INJ_BTN => Class::Button,
            INJ_KEY => Class::Key,
            INJ_MEDIA => Class::Media,
            CLS_PAD_BTN => Class::PadButton,
            CLS_PAD_TOUCH => Class::PadTouch,
            CLS_KEY_LIGHT => Class::KeyLight,
            _ => return None,
        })
    }
}

/// Momentary usage: a `(class, id)` pair (button, key, media usage, pad button, pad finger or keyboard
/// light).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Usage {
    /// Input class.
    pub class: Class,
    /// Class-specific id (button id / HID keycode / 16-bit Consumer usage / pad button / pad finger / HID
    /// LED usage).
    pub id: u16,
}

impl Usage {
    /// Usage from an explicit class and id. Injects, locks, clips and transforms refuse a pad id no
    /// constant names, and a light outside 1 to 63.
    pub const fn new(class: Class, id: u16) -> Usage {
        Usage { class, id }
    }

    /// Wire `(class, id)`.
    pub fn class_id(self) -> (u8, u16) {
        (self.class as u8, self.id)
    }

    // Appends `[class u8][id u16 LE]`.
    #[cfg(feature = "mock")]
    pub(crate) fn push_le(self, out: &mut Vec<u8>) {
        out.push(self.class as u8);
        out.extend_from_slice(&self.id.to_le_bytes());
    }

    // `[n u8]` then `n × [class u8][id u16 LE]`; `None` on a malformed buffer.
    pub(crate) fn decode_list(p: &[u8]) -> Option<Vec<Usage>> {
        let n = *p.first()? as usize;
        let mut out = Vec::with_capacity(n);
        for i in 0..n {
            let off = 1 + 3 * i;
            let class = Class::from_u8(*p.get(off)?)?;
            let id = u16::from_le_bytes([*p.get(off + 1)?, *p.get(off + 2)?]);
            out.push(Usage::new(class, id));
        }
        Some(out)
    }
}

impl From<Button> for Usage {
    fn from(b: Button) -> Usage {
        Usage::new(Class::Button, b.as_id() as u16)
    }
}
impl From<Key> for Usage {
    fn from(k: Key) -> Usage {
        Usage::new(Class::Key, k.usage() as u16)
    }
}
impl From<MediaKey> for Usage {
    fn from(m: MediaKey) -> Usage {
        Usage::new(Class::Media, m.usage())
    }
}
impl From<PadButton> for Usage {
    fn from(b: PadButton) -> Usage {
        Usage::new(Class::PadButton, b.as_u16())
    }
}
impl From<PadTouch> for Usage {
    fn from(t: PadTouch) -> Usage {
        Usage::new(Class::PadTouch, t.as_u16())
    }
}
impl From<KeyLight> for Usage {
    fn from(l: KeyLight) -> Usage {
        Usage::new(Class::KeyLight, l.as_u16())
    }
}

/// Relative axis: continuous, signed, no press/release edge.
#[repr(u16)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Axis {
    /// X cursor axis.
    X = LOCK_AXIS_X,
    /// Y cursor axis.
    Y = LOCK_AXIS_Y,
    /// Wheel (vertical scroll).
    Wheel = LOCK_AXIS_WHEEL,
    /// AC Pan (horizontal scroll): signed and detented like the wheel, a full peer of it.
    Pan = LOCK_AXIS_PAN,
}

impl Axis {
    /// Every relative axis, in wire-id order: X, Y, wheel, pan.
    pub const ALL: [Axis; 4] = [Axis::X, Axis::Y, Axis::Wheel, Axis::Pan];

    /// Wire axis id (0=X, 1=Y, 2=wheel, 3=pan).
    pub fn as_u16(self) -> u16 {
        self as u16
    }

    /// Decodes a wire axis id; `None` for an id no axis names. Total over `u16`.
    pub fn from_u16(id: u16) -> Option<Axis> {
        Some(match id {
            LOCK_AXIS_X => Axis::X,
            LOCK_AXIS_Y => Axis::Y,
            LOCK_AXIS_WHEEL => Axis::Wheel,
            LOCK_AXIS_PAN => Axis::Pan,
            _ => return None,
        })
    }
}
