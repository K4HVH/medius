use crate::error::{Error, Result};
use crate::protocol::FrameType;
use crate::protocol::command::lock_payload;
use crate::protocol::opcode::{
    CLS_PAD_AXIS, CLS_PAD_BTN, CLS_PAD_MOTION, CLS_PAD_OUT, CLS_PAD_TOUCH, LOCK_AXIS_WHEEL,
    LOCK_AXIS_X, LOCK_AXIS_Y, LOCK_CLS_AXIS, LOCK_CLS_BTN, LOCK_CLS_KEY, LOCK_CLS_MEDIA,
    LOCK_ID_ALL, LOCK_SCALE_BLOCK, LOCK_SCALE_MAX, LOCK_SCALE_MIN, LOCK_SCALE_PASS,
};
use crate::types::lock::{LockShape, lock_ids};
use crate::types::{Axis, Blanket, Class, Direction, LockTarget, PadMotor};

use super::Device;
use super::inject::validate_usage;

impl Device {
    fn send_lock(&self, class: u8, id: u16, direction: Direction, scale: i16) -> Result<()> {
        if !(LOCK_SCALE_MIN..=LOCK_SCALE_MAX).contains(&scale) {
            return Err(Error::LockScaleRange {
                scale,
                min: LOCK_SCALE_MIN,
                max: LOCK_SCALE_MAX,
            });
        }
        // The box skips each control of a blanket that can't take the direction or scale, and drops a
        // frame no control takes, with no reply.
        let any = |takes: fn(LockShape) -> bool| {
            lock_ids(class, id).any(|i| LockShape::of(class, i).is_some_and(takes))
        };
        if scale < 0 && !any(|s| s == LockShape::Signed) {
            return Err(Error::LockScaleUsage { scale, class });
        }
        if direction.is_relative() && !any(LockShape::has_bearing) {
            return Err(Error::RelativeDirection {
                direction,
                what: lock_name(class),
                takes: if any(LockShape::has_negative_side) {
                    "Both, Positive or Negative"
                } else {
                    "Both or Positive"
                },
            });
        }
        if direction == Direction::Negative && !any(LockShape::has_negative_side) {
            return Err(Error::LockDirection {
                direction,
                what: one_sided_name(class, id),
            });
        }
        // A media usage is suppressed whole; the box has no edge for it.
        let dir = if class == LOCK_CLS_MEDIA {
            Direction::Both.as_u8()
        } else {
            direction.as_u8()
        };
        // Serialised against recovery re-sends; otherwise a stale lock can land after this one.
        // Recorded before the write so a racing reconnect replays it. Rolled back if the frame was
        // never sent; otherwise the keepalive stays open for a lock nothing applies.
        let guard = self.link.state_guard();
        let undo = self
            .link
            .desired()
            .lock()
            .apply_lock((class, id, dir), scale);
        let payload = lock_payload(class, id, dir, scale);
        let sent = if undo.unlock {
            guard.let_go(FrameType::Lock, &payload)
        } else {
            guard.set(FrameType::Lock, &payload)
        };
        if sent.is_err() {
            self.link.desired().lock().restore_lock(undo);
        }
        sent
    }

    /// `LOCK`: weigh native input on a target while host injection still drives it; reverts on
    /// control-PC silence.
    ///
    /// `scale` is the percent of the native value kept on that direction: [`LOCK_SCALE_BLOCK`]
    /// blocks, [`LOCK_SCALE_PASS`] relays it unchanged, and values above that amplify, up to
    /// [`LOCK_SCALE_MAX`](crate::LOCK_SCALE_MAX) = 2.55x. [`lock`](Self::lock) is `scale`
    /// at [`LOCK_SCALE_BLOCK`], and [`unlock`](Self::unlock) is `scale` at [`LOCK_SCALE_PASS`].
    ///
    /// Signed down to [`LOCK_SCALE_MIN`](crate::LOCK_SCALE_MIN): a negative scale weighs the native
    /// value and reverses it (`-100` inverts). The delta's sign picks the slot before the weigh, so
    /// a `Positive` of `-100` turns rightward motion leftward and leaves leftward motion alone. A
    /// negative scale is for mouse axes, stick axes and motion axes, else
    /// [`Error::LockScaleUsage`](crate::Error::LockScaleUsage); a scale outside the range gives
    /// [`Error::LockScaleRange`](crate::Error::LockScaleRange).
    ///
    /// A delta takes at most two scales, one for its absolute direction and one for its relative
    /// direction, and they multiply. With a rightward bearing, a `Negative` of 50 and an `Against`
    /// of 40 put leftward motion at 20%. A block in either zeroes the product.
    ///
    /// [`Direction::Both`] writes the scale to the two absolute directions and a full pass to the
    /// two relative ones. Name a relative direction to weigh it.
    ///
    /// [`Direction::With`] and [`Direction::Against`] are measured against the bearing and do
    /// nothing until a bearing is live; see [`set_bearing`](Self::set_bearing). A momentary usage,
    /// motor or haptic actuator has no bearing, so a relative direction on one gives
    /// [`Error::RelativeDirection`](crate::Error::RelativeDirection) (the box would discard the
    /// frame). A momentary usage carries one bit: a scale below full pass locks it, and full pass
    /// or more unlocks it.
    ///
    /// On a game pad, the scale weighs a stick's distance from its centre, a trigger's pull, a motion
    /// axis's value, or what the game sent a motor or haptic actuator. The bearing is the sign of the
    /// value [`move_stick`](Self::move_stick) and the other pad moves set. A trigger, motor or haptic
    /// actuator has no negative side, so `Negative` on one gives
    /// [`Error::LockDirection`](crate::Error::LockDirection).
    ///
    /// A keyboard's light, a pad's light and a finger's axis have no lock, and give
    /// [`Error::UnsupportedControl`](crate::Error::UnsupportedControl).
    ///
    /// A media usage has no edges (it is suppressed whole), so an edge direction on one is sent as
    /// [`Direction::Both`], and `RESP(LOCKS)` reports it as `Both`.
    ///
    /// ```no_run
    /// # use medius::{Axis, Device, Direction, PadAxis, Result};
    /// # fn main() -> Result<()> {
    /// let device = Device::find()?;
    /// device.scale(Axis::X, Direction::Against, 40)?;   // 40% of native motion opposing the injection
    /// device.scale(Axis::X, Direction::With, 130)?;     // 130% of native motion along it
    /// device.scale(PadAxis::RightX, Direction::Against, 40)?; // the same on a pad's right stick
    /// # Ok(()) }
    /// ```
    pub fn scale(
        &self,
        target: impl Into<LockTarget>,
        direction: Direction,
        scale: i16,
    ) -> Result<()> {
        let target = target.into();
        validate_target(target)?;
        let unlockable = match target {
            LockTarget::Usage(u) if u.class == Class::KeyLight => {
                Some(("keyboard light", "output to set it"))
            }
            LockTarget::PadLight(_) => Some(("pad light", "output to set it")),
            LockTarget::PadTouchAxis(_) => Some(("finger axis", "its PadTouch to lock the finger")),
            _ => None,
        };
        if let Some((what, instead)) = unlockable {
            return Err(Error::UnsupportedControl {
                what,
                verb: "a lock",
                instead,
            });
        }
        let (class, id) = target.class_id();
        self.send_lock(class, id, direction, scale)
    }

    /// `LOCK`: block native input on a target while host injection still drives it; reverts on
    /// control-PC silence. [`scale`](Self::scale) at [`LOCK_SCALE_BLOCK`].
    pub fn lock(&self, target: impl Into<LockTarget>, direction: Direction) -> Result<()> {
        self.scale(target, direction, LOCK_SCALE_BLOCK)
    }

    /// Release a lock, back to passing untouched: [`scale`](Self::scale) at [`LOCK_SCALE_PASS`].
    ///
    /// [`Direction::Both`] clears every direction of the target, the relative pair included, so no
    /// bearing scale is left weighing motion. At any scale, `Both` writes only full pass to the
    /// relative pair.
    pub fn unlock(&self, target: impl Into<LockTarget>, direction: Direction) -> Result<()> {
        self.scale(target, direction, LOCK_SCALE_PASS)
    }

    /// `LOCK` a relative axis by sign; `lock(axis, direction)`.
    pub fn lock_axis(&self, axis: Axis, direction: Direction) -> Result<()> {
        self.lock(axis, direction)
    }

    /// Release an axis lock.
    pub fn unlock_axis(&self, axis: Axis, direction: Direction) -> Result<()> {
        self.unlock(axis, direction)
    }

    /// Weigh a relative axis by sign; `scale(axis, direction, scale)`.
    pub fn scale_axis(&self, axis: Axis, direction: Direction, scale: i16) -> Result<()> {
        self.scale(axis, direction, scale)
    }

    /// `LOCK` a [`Blanket`] group (X and Y, the wheel, every button / key / media usage, or a group of
    /// a game pad's controls).
    ///
    /// [`Blanket::Keys`] honours the direction: `Positive` blocks press edges only, `Negative`
    /// release edges only. On a pad group, the box skips each control that doesn't take the direction
    /// or scale: `Negative` on [`Blanket::PadAxes`] locks one side of each stick axis and no trigger.
    pub fn lock_all(&self, what: Blanket, direction: Direction) -> Result<()> {
        self.blanket(what, direction, LOCK_SCALE_BLOCK)
    }

    /// Release a blanket lock.
    pub fn unlock_all(&self, what: Blanket, direction: Direction) -> Result<()> {
        self.blanket(what, direction, LOCK_SCALE_PASS)
    }

    /// Weigh a [`Blanket`] group; see [`scale`](Self::scale) for the number.
    pub fn scale_all(&self, what: Blanket, direction: Direction, scale: i16) -> Result<()> {
        self.blanket(what, direction, scale)
    }

    fn blanket(&self, what: Blanket, direction: Direction, scale: i16) -> Result<()> {
        match what {
            Blanket::Aim => {
                // Y is recorded even if X fails to send, or a reconnect locks it again after an unlock.
                let x = self.send_lock(LOCK_CLS_AXIS, LOCK_AXIS_X, direction, scale);
                x.and(self.send_lock(LOCK_CLS_AXIS, LOCK_AXIS_Y, direction, scale))
            }
            Blanket::Wheel => self.send_lock(LOCK_CLS_AXIS, LOCK_AXIS_WHEEL, direction, scale),
            Blanket::Buttons => self.send_lock(LOCK_CLS_BTN, LOCK_ID_ALL, direction, scale),
            Blanket::Keys => self.send_lock(LOCK_CLS_KEY, LOCK_ID_ALL, direction, scale),
            Blanket::Media => self.send_lock(LOCK_CLS_MEDIA, LOCK_ID_ALL, direction, scale),
            Blanket::PadButtons => self.send_lock(CLS_PAD_BTN, LOCK_ID_ALL, direction, scale),
            Blanket::PadAxes => self.send_lock(CLS_PAD_AXIS, LOCK_ID_ALL, direction, scale),
            Blanket::PadMotion => self.send_lock(CLS_PAD_MOTION, LOCK_ID_ALL, direction, scale),
            Blanket::PadTouch => self.send_lock(CLS_PAD_TOUCH, LOCK_ID_ALL, direction, scale),
            Blanket::PadMotors => self.send_lock(CLS_PAD_OUT, LOCK_ID_ALL, direction, scale),
        }
    }
}

pub(crate) fn validate_target(t: LockTarget) -> Result<()> {
    match t {
        LockTarget::Usage(u) => validate_usage(u),
        _ => Ok(()),
    }
}

// A class whose locks have no bearing.
fn lock_name(class: u8) -> &'static str {
    match class {
        LOCK_CLS_BTN => "button lock",
        LOCK_CLS_KEY => "key lock",
        LOCK_CLS_MEDIA => "media lock",
        CLS_PAD_BTN => "pad button lock",
        CLS_PAD_TOUCH => "pad finger lock",
        _ => "motor or haptic actuator lock",
    }
}

// A control with no negative side.
fn one_sided_name(class: u8, id: u16) -> &'static str {
    match LockShape::of(class, id) {
        _ if class == CLS_PAD_AXIS => "trigger",
        _ if PadMotor::from_u16(id).is_some() => "motor",
        _ => "haptic actuator",
    }
}
