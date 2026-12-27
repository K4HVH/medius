use crate::error::Result;
use crate::link::reconcile::move_lets_go;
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

    /// `MOVE` (stick): offset added to both axes of a stick until its next move, with right and down
    /// positive; the sum is clamped to -32768 to 32767, and 0, 0 lets go.
    pub fn move_stick(&self, stick: PadStick, x: i32, y: i32) -> Result<()> {
        self.move_pad(Motion::Stick { stick, x, y }, MoveTiming::Ride)
    }

    /// `MOVE` (stick), emitted whole in the next report.
    pub fn move_stick_now(&self, stick: PadStick, x: i32, y: i32) -> Result<()> {
        self.move_pad(Motion::Stick { stick, x, y }, MoveTiming::Now)
    }

    /// `MOVE` (trigger): pull added to a trigger until its next move; the sum is clamped to 0 to 65535,
    /// and 0 lets go.
    pub fn move_trigger(&self, trigger: PadTrigger, value: i32) -> Result<()> {
        self.move_pad(Motion::Trigger { trigger, value }, MoveTiming::Ride)
    }

    /// `MOVE` (trigger), emitted whole in the next report.
    pub fn move_trigger_now(&self, trigger: PadTrigger, value: i32) -> Result<()> {
        self.move_pad(Motion::Trigger { trigger, value }, MoveTiming::Now)
    }

    /// `MOVE` (gyro): thousandths of a degree a second added to each axis until the next move; 0, 0, 0
    /// lets go.
    pub fn move_gyro(&self, x: i32, y: i32, z: i32) -> Result<()> {
        self.move_pad(Motion::Gyro { x, y, z }, MoveTiming::Ride)
    }

    /// `MOVE` (gyro), emitted whole in the next report.
    pub fn move_gyro_now(&self, x: i32, y: i32, z: i32) -> Result<()> {
        self.move_pad(Motion::Gyro { x, y, z }, MoveTiming::Now)
    }

    /// `MOVE` (accelerometer): millionths of g added to each axis until the next move; 0, 0, 0 lets go.
    pub fn move_accel(&self, x: i32, y: i32, z: i32) -> Result<()> {
        self.move_pad(Motion::Accel { x, y, z }, MoveTiming::Ride)
    }

    /// `MOVE` (accelerometer), emitted whole in the next report.
    pub fn move_accel_now(&self, x: i32, y: i32, z: i32) -> Result<()> {
        self.move_pad(Motion::Accel { x, y, z }, MoveTiming::Now)
    }

    /// `MOVE` (finger): position of an injected finger, 0 to 65535 from the touchpad's top left corner;
    /// [`press`](Self::press) puts it down there, or at the centre with no position set.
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
    /// for a ride. A control the clone lacks is ignored with no reply; [`Caps`](crate::Caps) says what it
    /// has.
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
        let lets_go = move_lets_go(&fields);
        let prior = self.link.desired().lock().apply_move(fields);
        let sent = if lets_go {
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
