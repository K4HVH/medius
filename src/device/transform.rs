use crate::error::{Error, Result};
use crate::link::reconcile::TransformWireKey;
use crate::protocol::command::transform_payload;
use crate::protocol::opcode::{Q_TRANSFORMS, TRANSFORM_MAX_ENTRIES};
use crate::protocol::{FrameType, Resp, parse_resp};
use crate::types::{LockTarget, Transform, TransformOp, Transforms};

use super::Device;
use super::inject::validate_table_usage;
use super::lock::validate_target;

const SET: u8 = 1;
const REMOVE: u8 = 0;

impl Device {
    /// `TRANSFORM`: add or overwrite one transform.
    ///
    /// Gives one control the clone declares to another; [`Transform`] says what each pair does. To weigh or
    /// reverse a control in place, use [`scale`](Device::scale); it runs first and passes the transform
    /// what it kept. Every emitted report stays one the real device could produce, so
    /// [`allow_imperfect_clones`](Device::allow_imperfect_clones) isn't needed.
    ///
    /// Keyed by the source, the destination and the level's sign. Setting an existing key overwrites its
    /// op, level and amount. Every entry reads the native value, never another entry's result, and what
    /// several give one control adds up.
    ///
    /// Transforms are session state, kept by the keepalive like a [`lock`](Device::lock) and
    /// re-asserted after a reconnect, a device-chip restart or any session release the box counts.
    /// The box clears them on control-PC silence, [`reset`](Device::reset), a device detach, a link
    /// drop or a re-clone.
    ///
    /// Fire-and-forget; [`query_transforms`](Device::query_transforms) confirms what the box holds,
    /// and omits an entry naming a control the clone does not declare.
    ///
    /// ```no_run
    /// # use medius::{Axis, Device, Key, PadAxis, PadButton, PadMotor, Result, Transform};
    /// # fn main() -> Result<()> {
    /// let device = Device::find()?;
    /// device.transform(&Transform::swap(Axis::X, Axis::Y))?;   // X and Y exchanged
    /// device.transform(&Transform::copy(PadAxis::RightTrigger, PadMotor::Low))?;
    /// device.transform(&Transform::remap(PadAxis::LeftX, PadButton::DpadLeft).past(-16000))?;
    /// device.transform(&Transform::remap(Key::W, PadAxis::LeftY).amount(-32768))?;
    /// # Ok(()) }
    /// ```
    ///
    /// # Errors
    ///
    /// [`Error::UnknownId`] for a usage no device has, [`Error::TransformOpFields`] for a pair the op
    /// doesn't take, [`Error::TransformValue`] for a level or an amount the pair needs and lacks, or has and
    /// doesn't use, and [`Error::TransformTableFull`] past [`Transforms::CAPACITY`].
    pub fn transform(&self, t: &Transform) -> Result<()> {
        validate_transform(t)?;
        let key = wire_key(t);
        // One guard over the capacity read and the send: it is not reentrant, and releasing it
        // between them lets a concurrent set take the last slot.
        let guard = self.link.state_guard();
        {
            let d = self.link.desired().lock();
            if !d.holds_transform(key) && d.transform_count() >= TRANSFORM_MAX_ENTRIES {
                return Err(Error::TransformTableFull {
                    limit: TRANSFORM_MAX_ENTRIES,
                });
            }
        }
        let payload = set_payload(t);
        // Recorded for replay before the write, and rolled back if the frame was never sent.
        let prior = self
            .link
            .desired()
            .lock()
            .apply_transform(key, payload.clone());
        let sent = guard.set(FrameType::Transform, &payload);
        if sent.is_err() {
            self.link.desired().lock().restore_transform(key, prior);
        }
        sent
    }

    /// `TRANSFORM` remove: drop the transforms with this source and destination, or with a
    /// [`level`](Transform::level), the one on that side of 0. The op and amount are ignored. A no-op on
    /// the box if it holds none.
    pub fn untransform(&self, t: &Transform) -> Result<()> {
        validate_control(t.source)?;
        validate_control(t.dest)?;
        // A removal ignores the op, and a swap takes a level wherever another op does.
        validate_level(&Transform {
            op: TransformOp::Swap,
            ..*t
        })?;
        let guard = self.link.state_guard();
        self.link.desired().lock().remove_transform(wire_key(t));
        let level = (t.level != 0).then_some((t.level, 0));
        guard.let_go(
            FrameType::Transform,
            &transform_payload(
                t.op.as_u8(),
                t.source.class_id(),
                t.dest.class_id(),
                REMOVE,
                level,
            ),
        )
    }

    /// `TRANSFORM` clear: drop the whole table (the `class 0xFF, id 0xFFFF, state 0`
    /// blanket).
    pub fn clear_transforms(&self) -> Result<()> {
        let guard = self.link.state_guard();
        self.link.desired().lock().clear_transforms();
        // Clear sentinel: op ignored, both classes 0xFF, both ids 0xFFFF, state 0.
        guard.let_go(
            FrameType::Transform,
            &transform_payload(0, (0xFF, 0xFFFF), (0xFF, 0xFFFF), REMOVE, None),
        )
    }

    /// Exchange two controls: [`transform`](Device::transform) of [`Transform::swap`]. A pair that needs a
    /// level or an amount goes through [`transform`](Device::transform).
    pub fn transform_swap(&self, a: impl Into<LockTarget>, b: impl Into<LockTarget>) -> Result<()> {
        self.transform(&Transform::swap(a, b))
    }

    /// Give the destination the source, which then reads as untouched:
    /// [`transform`](Device::transform) of [`Transform::remap`]. A pair that needs a level or an amount
    /// goes through [`transform`](Device::transform).
    pub fn transform_remap(
        &self,
        source: impl Into<LockTarget>,
        dest: impl Into<LockTarget>,
    ) -> Result<()> {
        self.transform(&Transform::remap(source, dest))
    }

    /// Give the destination the source, which stays: [`transform`](Device::transform) of
    /// [`Transform::copy`].
    pub fn transform_copy(
        &self,
        source: impl Into<LockTarget>,
        dest: impl Into<LockTarget>,
    ) -> Result<()> {
        self.transform(&Transform::copy(source, dest))
    }

    /// `QUERY(TRANSFORMS)` → [`Transforms`]: the table as the entries that rebuild it, and the
    /// table-full flag.
    pub fn query_transforms(&self) -> Result<Transforms> {
        let payload = self.link.query(Q_TRANSFORMS)?;
        match parse_resp(&payload) {
            Some(Resp::Transforms(t)) => Ok(t),
            _ => Err(Error::NoReply),
        }
    }
}

fn wire_key(t: &Transform) -> TransformWireKey {
    (
        t.source.class_id(),
        t.dest.class_id(),
        t.level.signum() as i8,
    )
}

// `TRANSFORM` adding or overwriting `t`.
pub(crate) fn set_payload(t: &Transform) -> Vec<u8> {
    transform_payload(
        t.op.as_u8(),
        t.source.class_id(),
        t.dest.class_id(),
        SET,
        t.wire_level_amount(),
    )
}

fn validate_control(t: LockTarget) -> Result<()> {
    validate_target(t)?;
    match t {
        LockTarget::Usage(u) => validate_table_usage(u),
        _ => Ok(()),
    }
}

// Mirrors what the box refuses with no reply, apart from which controls the clone declares.
fn validate_transform(t: &Transform) -> Result<()> {
    let refuse = |reason| Err(Error::TransformValue { reason });
    validate_control(t.source)?;
    validate_control(t.dest)?;
    if !t.op.admits(t.source, t.dest) {
        return Err(Error::TransformOpFields {
            op: t.op,
            src: t.source,
            dst: t.dest,
        });
    }
    if t.takes_level() && t.level == 0 {
        return refuse("from a number to a switch needs a level other than 0");
    }
    validate_level(t)?;
    if t.takes_amount() && t.amount == 0 {
        return refuse(
            "to a number needs an amount other than 0: what the switch gives, or a factor in 65536ths",
        );
    }
    if !t.takes_amount() && t.amount != 0 {
        return refuse("to a switch takes no amount");
    }
    Ok(())
}

fn validate_level(t: &Transform) -> Result<()> {
    if t.level == 0 || t.takes_level() {
        return Ok(());
    }
    Err(Error::TransformValue {
        reason: "takes a level only from a number to a switch",
    })
}
