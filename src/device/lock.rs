use crate::error::{Error, Result};
use crate::protocol::FrameType;
use crate::protocol::command::lock_payload;
use crate::protocol::opcode::{
    CLS_KEY_LIGHT, CLS_PAD_AXIS, CLS_PAD_BTN, CLS_PAD_MOTION, CLS_PAD_OUT, CLS_PAD_TOUCH,
    LOCK_AXIS_WHEEL, LOCK_AXIS_X, LOCK_AXIS_Y, LOCK_CLS_AXIS, LOCK_CLS_BTN, LOCK_CLS_KEY,
    LOCK_CLS_MEDIA, LOCK_ID_ALL, LOCK_SCALE_BLOCK, LOCK_SCALE_MAX, LOCK_SCALE_MIN, LOCK_SCALE_PASS,
};
use crate::types::lock::lock_ids;
use crate::types::{Axis, Blanket, Direction, LockTarget};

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
        // The box skips the switches of a blanket that can't take the direction or scale, and drops a
        // frame no control takes, with no reply.
        let any = |direction, scale| {
            lock_ids(class, id)
                .filter_map(|i| LockTarget::from_class_id(class, i))
                .any(|t| t.kind().takes(direction, scale))
        };
        if !any(Direction::Both, scale) {
            return Err(Error::LockScaleUsage { scale, class });
        }
        if !any(direction, LOCK_SCALE_PASS) {
            return Err(Error::RelativeDirection {
                direction,
                what: lock_name(class),
                takes: "Both, Positive or Negative",
            });
        }
        let dir = direction.as_u8();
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

    /// `LOCK`: weigh a target while host injection still drives it; reverts on control-PC silence.
    ///
    /// `scale` is the percent kept in that direction: 0 ([`LOCK_SCALE_BLOCK`]) blocks, 100
    /// ([`LOCK_SCALE_PASS`]) passes, more amplifies, up to [`LOCK_SCALE_MAX`](crate::LOCK_SCALE_MAX), and
    /// a negative scale reverses what it keeps, down to [`LOCK_SCALE_MIN`](crate::LOCK_SCALE_MIN). The
    /// result is clamped to what the control holds.
    ///
    /// | Target | What the scale weighs |
    /// |---|---|
    /// | button, key, media usage, finger or keyboard light | one edge: `Positive` going down or lit, `Negative` coming up or going dark. <100 blocks it, 100 or more passes it |
    /// | mouse axis | the counts in each native report |
    /// | stick, trigger, motion or finger axis | its value |
    /// | motor, trigger effect or guide light | the level or strength the PC set |
    /// | haptic | each audio sample the PC sent |
    /// | colour light | each of red, green and blue |
    /// | player lights, mute light | <100 turns them off, 100 or more leaves them as the PC set them |
    ///
    /// The sign of the value picks the direction, so a `Positive` of `-100` on X turns rightward motion
    /// left and leaves leftward motion alone. A direction a value never has, such as `Negative` on a
    /// trigger, weighs nothing. [`Direction::With`] and [`Direction::Against`] are measured against the
    /// bearing, and weigh nothing until one is live; see [`set_bearing`](Self::set_bearing). An output and a
    /// finger's position have no bearing.
    ///
    /// A value takes at most two scales, one for its fixed direction and one for its relative direction,
    /// and they multiply: with a rightward bearing, a `Negative` of 50 and an `Against` of 40 put leftward
    /// motion at 20%. [`Direction::Both`] writes the scale to the two fixed directions and a full pass to
    /// the two relative ones.
    ///
    /// ```no_run
    /// # use medius::{Axis, Device, Direction, PadAxis, PadMotor, Result};
    /// # fn main() -> Result<()> {
    /// let device = Device::find()?;
    /// device.scale(Axis::X, Direction::Against, 40)?;   // 40% of native motion opposing the injection
    /// device.scale(Axis::X, Direction::With, 130)?;     // 130% of native motion along it
    /// device.scale(PadAxis::RightX, Direction::Against, 40)?; // the same on a controller's right stick
    /// device.scale(PadMotor::Low, Direction::Both, 50)?;      // the PC's rumble at half strength
    /// # Ok(()) }
    /// ```
    ///
    /// # Errors
    ///
    /// [`Error::LockScaleRange`](crate::Error::LockScaleRange) for a scale past either limit. A button,
    /// key, media usage, finger or keyboard light has no bearing and nothing to reverse:
    /// [`Error::RelativeDirection`](crate::Error::RelativeDirection) for `With` or `Against` on one, and
    /// [`Error::LockScaleUsage`](crate::Error::LockScaleUsage) for a negative scale.
    pub fn scale(
        &self,
        target: impl Into<LockTarget>,
        direction: Direction,
        scale: i16,
    ) -> Result<()> {
        let target = target.into();
        validate_target(target)?;
        let (class, id) = target.class_id();
        self.send_lock(class, id, direction, scale)
    }

    /// `LOCK`: block a target while host injection still drives it; reverts on control-PC silence.
    /// [`scale`](Self::scale) at [`LOCK_SCALE_BLOCK`].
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

    /// `LOCK` a [`Blanket`] group: every control in it, in one direction. On [`Blanket::PadTouch`],
    /// `With`, `Against` or a negative scale weighs the fingers' positions alone.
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
            Blanket::PadOutputs => self.send_lock(CLS_PAD_OUT, LOCK_ID_ALL, direction, scale),
            Blanket::KeyLights => self.send_lock(CLS_KEY_LIGHT, LOCK_ID_ALL, direction, scale),
        }
    }
}

pub(crate) fn validate_target(t: LockTarget) -> Result<()> {
    match t {
        LockTarget::Usage(u) => validate_usage(u),
        _ => Ok(()),
    }
}

fn lock_name(class: u8) -> &'static str {
    match class {
        LOCK_CLS_BTN => "button lock",
        LOCK_CLS_KEY => "key lock",
        LOCK_CLS_MEDIA => "media lock",
        CLS_PAD_BTN => "controller button lock",
        CLS_PAD_TOUCH => "finger lock",
        _ => "keyboard light lock",
    }
}
