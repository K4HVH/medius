use crate::error::Result;
use crate::protocol::FrameType;
use crate::protocol::command::move_payload;
use crate::types::{Motion, MoveTiming, PadStick, PadTouch, PadTrigger, PendingMotion};

use super::Device;

impl Device {
    /// `MOVE` (cursor): relative cursor motion; full `i16`, no clamp.
    pub fn move_rel(&self, dx: i16, dy: i16) -> Result<()> {
        self.move_axis(
            Motion::Cursor { dx, dy },
            MoveTiming::Ride,
            PendingMotion::Keep,
        )
    }

    /// `MOVE` (wheel): vertical scroll; full `i16`, no clamp.
    pub fn wheel(&self, delta: i16) -> Result<()> {
        self.move_axis(Motion::Wheel(delta), MoveTiming::Ride, PendingMotion::Keep)
    }

    /// `MOVE` (cursor) bypassing movement riding: emitted on the next mouse report, native or made
    /// by the box. Motion already held for a ride stays held.
    pub fn move_rel_now(&self, dx: i16, dy: i16) -> Result<()> {
        self.move_axis(
            Motion::Cursor { dx, dy },
            MoveTiming::Now,
            PendingMotion::Keep,
        )
    }

    /// `MOVE` (wheel) bypassing movement riding.
    pub fn wheel_now(&self, delta: i16) -> Result<()> {
        self.move_axis(Motion::Wheel(delta), MoveTiming::Now, PendingMotion::Keep)
    }

    /// `MOVE` (AC Pan): horizontal scroll; full `i16`, no clamp.
    pub fn pan(&self, delta: i16) -> Result<()> {
        self.move_axis(Motion::Pan(delta), MoveTiming::Ride, PendingMotion::Keep)
    }

    /// `MOVE` (AC Pan) bypassing movement riding.
    pub fn pan_now(&self, delta: i16) -> Result<()> {
        self.move_axis(Motion::Pan(delta), MoveTiming::Now, PendingMotion::Keep)
    }

    /// `MOVE` (stick): both axes of a stick to a value that stays until the next move of it; reverts on
    /// control-PC silence.
    ///
    /// The value is added to the native one and clamped to the stick's range, -32768 to 32767, with right
    /// and down positive. 0, 0 hands the stick back. To replace the native value,
    /// [`lock`](Self::lock) the axes too. Successive values are reached in a straight line over the
    /// learnt command interval; see [`set_spread`](Self::set_spread).
    ///
    /// A control the pad lacks is ignored with no reply; [`Caps::pad`](crate::Caps::pad) says what it
    /// has. With no pad connected (a wireless one that's asleep), the box discards the value, and the
    /// crate sends it again once the pad connects.
    ///
    /// ```no_run
    /// # use medius::{Device, PadStick, PadTouch, Result};
    /// # fn main() -> Result<()> {
    /// let device = Device::find()?;
    /// device.move_stick(PadStick::Right, 12000, 0)?;          // right stick 12000 further right
    /// device.move_finger(PadTouch::First, 30000, 20000)?;     // where the finger goes down
    /// device.press(PadTouch::First)?;
    /// # Ok(()) }
    /// ```
    pub fn move_stick(&self, stick: PadStick, x: i32, y: i32) -> Result<()> {
        self.move_pad(Motion::Stick { stick, x, y }, MoveTiming::Ride)
    }

    /// `MOVE` (stick), emitted whole in the next report.
    pub fn move_stick_now(&self, stick: PadStick, x: i32, y: i32) -> Result<()> {
        self.move_pad(Motion::Stick { stick, x, y }, MoveTiming::Now)
    }

    /// `MOVE` (trigger): a trigger's pull, added to the native one and clamped to 0 to 65535; as
    /// [`move_stick`](Self::move_stick).
    pub fn move_trigger(&self, trigger: PadTrigger, value: i32) -> Result<()> {
        self.move_pad(Motion::Trigger { trigger, value }, MoveTiming::Ride)
    }

    /// `MOVE` (trigger), emitted whole in the next report.
    pub fn move_trigger_now(&self, trigger: PadTrigger, value: i32) -> Result<()> {
        self.move_pad(Motion::Trigger { trigger, value }, MoveTiming::Now)
    }

    /// `MOVE` (gyro): thousandths of a degree a second, added to the native value; as
    /// [`move_stick`](Self::move_stick).
    pub fn move_gyro(&self, x: i32, y: i32, z: i32) -> Result<()> {
        self.move_pad(Motion::Gyro { x, y, z }, MoveTiming::Ride)
    }

    /// `MOVE` (gyro), emitted whole in the next report.
    pub fn move_gyro_now(&self, x: i32, y: i32, z: i32) -> Result<()> {
        self.move_pad(Motion::Gyro { x, y, z }, MoveTiming::Now)
    }

    /// `MOVE` (accelerometer): millionths of g, added to the native value; as
    /// [`move_stick`](Self::move_stick).
    pub fn move_accel(&self, x: i32, y: i32, z: i32) -> Result<()> {
        self.move_pad(Motion::Accel { x, y, z }, MoveTiming::Ride)
    }

    /// `MOVE` (accelerometer), emitted whole in the next report.
    pub fn move_accel_now(&self, x: i32, y: i32, z: i32) -> Result<()> {
        self.move_pad(Motion::Accel { x, y, z }, MoveTiming::Now)
    }

    /// `MOVE` (finger): where the injected finger is once [`press`](Self::press) puts it down, 0 to 65535
    /// across the touchpad, with right and down positive. 0, 0 is the top left corner, and the finger stays
    /// where it is until its next move. Successive positions are reached as in
    /// [`move_stick`](Self::move_stick).
    pub fn move_finger(&self, finger: PadTouch, x: u16, y: u16) -> Result<()> {
        self.move_pad(Motion::Finger { finger, x, y }, MoveTiming::Ride)
    }

    /// `MOVE` (finger), emitted whole in the next report.
    pub fn move_finger_now(&self, finger: PadTouch, x: u16, y: u16) -> Result<()> {
        self.move_pad(Motion::Finger { finger, x, y }, MoveTiming::Now)
    }

    fn move_pad(&self, motion: Motion, timing: MoveTiming) -> Result<()> {
        self.move_axis(motion, timing, PendingMotion::Keep)
    }

    /// `MOVE` (zero delta, `FLUSH`): emit motion held for a ride now, ignoring the ride window.
    pub fn flush_motion(&self) -> Result<()> {
        self.move_axis(
            Motion::Cursor { dx: 0, dy: 0 },
            MoveTiming::Ride,
            PendingMotion::Flush,
        )
    }

    /// `MOVE` (zero delta, `DISCARD`): drop motion held for a ride. Motion sent with
    /// [`move_rel_now`](Self::move_rel_now) is untouched.
    pub fn discard_motion(&self) -> Result<()> {
        self.move_axis(
            Motion::Cursor { dx: 0, dy: 0 },
            MoveTiming::Ride,
            PendingMotion::Discard,
        )
    }

    /// `MOVE`: drive any [`Motion`], choosing when it's emitted and what happens to motion already held
    /// for a ride.
    pub fn move_axis(
        &self,
        motion: Motion,
        timing: MoveTiming,
        pending: PendingMotion,
    ) -> Result<()> {
        let payload = move_payload(motion, timing.as_u8() | pending.as_u8());
        if !motion.is_pad() {
            return self.link.send(FrameType::Move, &payload);
        }
        // Serialised and recorded as `send_lock` does it.
        let guard = self.link.state_guard();
        let fields = motion.fields();
        let at_rest = fields[1..].iter().all(|&b| b == 0);
        let prior = self.link.desired().lock().apply_move(fields);
        let sent = if at_rest {
            guard.let_go(FrameType::Move, &payload)
        } else {
            guard.set(FrameType::Move, &payload)
        };
        if sent.is_err() {
            self.link.desired().lock().restore_move(payload[0], prior);
        }
        sent
    }
}
