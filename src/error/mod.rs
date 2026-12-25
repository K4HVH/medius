//! Crate-wide error type.

use crate::protocol::FrameError;
use crate::types::{CatchClass, Class};

/// Crate-wide error type.
#[derive(thiserror::Error, Debug)]
#[non_exhaustive]
pub enum Error {
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),

    #[error("no medius device found")]
    NotFound,

    #[error("no reply to version query during handshake")]
    NoReply,

    /// The control port is open in another process (Linux), named in `holders` as `"<name> (pid N)"`.
    #[error("the control port is open in {}: close it first", holders.join(", "))]
    PortBusy { holders: Vec<String> },

    #[error("unsupported protocol version {got} (expected {expected})", expected = crate::protocol::PROTO_VER)]
    BadProtoVer { got: u8 },

    #[error("query timed out")]
    QueryTimeout,

    #[error("device disconnected")]
    Disconnected,

    #[error("frame payload too long (max {max} bytes)", max = crate::protocol::MAX_PAYLOAD)]
    FrameTooLong,

    #[error(
        "lock scale {scale} is outside {min} to {max} (percent of the native value kept: 0 blocks, \
         100 passes, >100 amplifies, negative reverses)"
    )]
    LockScaleRange { scale: i16, min: i16, max: i16 },

    #[error(
        "lock scale {scale} reverses, but this control (class {class}) has no negative side; use 0 or \
         more. Only a mouse axis, a stick axis or a motion axis takes a negative scale"
    )]
    LockScaleUsage { scale: i16, class: u8 },

    #[error("{direction:?} names the negative side, which a {what} lacks; use Both or Positive")]
    LockDirection {
        direction: crate::types::Direction,
        what: &'static str,
    },

    #[error("a {what} takes {takes}")]
    OutputValue {
        what: &'static str,
        takes: &'static str,
    },

    #[error("{verb} doesn't take a {what}; use {instead}")]
    UnsupportedControl {
        what: &'static str,
        verb: &'static str,
        instead: &'static str,
    },

    #[error("a clip cannot auto-lock {what:?}; lock it with lock_all")]
    AutolockBlanket { what: crate::types::Blanket },

    #[error("subscription needs {needed} catch entries; the box holds {limit}")]
    CatchTableFull { needed: usize, limit: usize },

    #[error("a catch subscription needs at least one filter")]
    EmptySubscription,

    #[error(
        "advanced control (§3.14) needs the imperfect-clone opt-in, which the box reports off; call \
         allow_imperfect_clones(true) first"
    )]
    ImperfectRequired,

    #[error("rewrite match and mask differ in length (match {match_len}, mask {mask_len})")]
    RewriteMaskLength { match_len: usize, mask_len: usize },

    #[error("rewrite match has {len} bytes; at most {limit} are compared")]
    RewriteMatchTooLong { len: usize, limit: usize },

    #[error("all {limit} rewrite rules are in use; remove one first")]
    RewriteTableFull { limit: usize },

    #[error(
        "rewrite payload of {len} bytes exceeds the {free} bytes left in the {limit}-byte pool; \
         remove a rule or shorten a payload first"
    )]
    RewritePoolFull {
        len: usize,
        free: usize,
        limit: usize,
    },

    #[error("{action:?} is not valid on a {class:?} rewrite rule")]
    RewriteActionClass {
        action: crate::types::RewriteAction,
        class: crate::types::RewriteClass,
    },

    #[error(
        "{action:?} rewrite payload of {len} bytes at offset {offset} exceeds the {cap}-byte head \
         the box holds for a {class:?} rule"
    )]
    RewritePayloadTooLarge {
        action: crate::types::RewriteAction,
        class: crate::types::RewriteClass,
        len: usize,
        offset: usize,
        cap: usize,
    },

    #[error(
        "{op:?} transform cannot take {src:?} to {dst:?}: it needs two different controls, each a \
         switch, a mouse axis or a pad control with one number, and a swap needs two of one kind. To \
         weigh a control, use scale"
    )]
    TransformOpFields {
        op: crate::types::TransformOp,
        src: crate::types::LockTarget,
        dst: crate::types::LockTarget,
    },

    #[error("a transform {reason}")]
    TransformValue { reason: &'static str },

    #[error(
        "{limit} transforms already held for this device; remove one first. The count is host-side \
         and can include an entry the box refused for naming a control the clone does not declare; \
         query_transforms reports what the box has"
    )]
    TransformTableFull { limit: usize },

    #[error("{class:?} arrives decoded with no packet, so a capture on it does nothing")]
    CaptureNotApplicable { class: CatchClass },

    #[error("{class:?} is not input and cannot be decoded to an input event; use catch_events")]
    NotAnInputFilter { class: CatchClass },

    #[error(
        "CatchFilter::everything() covers traffic as well as input; use CatchFilter::all_input()"
    )]
    WildcardNotInput,

    #[error(
        "{direction:?} is measured against the bearing, which a {what} doesn't have; use {takes}"
    )]
    RelativeDirection {
        direction: crate::types::Direction,
        what: &'static str,
        takes: &'static str,
    },

    #[error(
        "raw injection needs one endpoint flow, Direction::IN or Direction::OUT; {direction:?} is \
         neither"
    )]
    RawDirection { direction: crate::types::Direction },

    #[error(
        "transfer needs {want} data bytes and has {got}: wLength for an OUT request, none for an \
         IN one"
    )]
    TransferData { want: usize, got: usize },

    #[error("transfer timeout {timeout:?} is outside the box's 1 ms to 65535 ms")]
    TransferTimeoutRange { timeout: std::time::Duration },

    #[error(
        "transfer reply arrived with {got} of its {len} bytes; a chunk was lost between the box's chips or on the control link"
    )]
    TransferReplyIncomplete { got: usize, len: usize },

    #[error("clip frame has {count} {what}, over the limit of {limit}")]
    ClipFrameCount {
        what: &'static str,
        count: usize,
        limit: usize,
    },

    #[error(
        "clip frame encodes to {len} bytes, over the {max} one append carries; split it across frames",
        max = crate::types::CLIP_ENTRY_MAX
    )]
    ClipFrameTooLong { len: usize },

    #[error("a clip trigger {reason}")]
    ClipTrigger { reason: &'static str },

    #[error("a clip packet trigger {reason}")]
    ClipPacketTrigger { reason: &'static str },

    #[error(
        "id 0x{id:04X} is the wire's blanket sentinel; an exact {class:?} subscription to it would \
         address the whole class"
    )]
    ReservedId { class: CatchClass, id: u16 },

    #[error("no {class:?} has the id {id}; use a {class:?} constant")]
    UnknownId { class: Class, id: u16 },

    #[error(
        "an input filter takes both edges of a usage and both signs of an axis. Drop its direction, \
         then match on Input::Press or the value's sign"
    )]
    HalfEdgeInputFilter,

    /// Firmware update op refused (§4.16). `arg`: the slot size for `TOO_BIG`, the expected chunk for
    /// `SEQ_GAP`, an `esp_err_t` for a write or image failure. If
    /// [`wait_firmware_confirmed`](crate::Device::wait_firmware_confirmed) runs out of time, it gives
    /// op 0 (begin) and `ON_PROBATION`: the refusal the next update would meet.
    #[error("{} failed: {}", crate::types::update_doing(*op), crate::types::update_reason(*op, *status, *arg))]
    Update {
        op: u8,
        status: crate::types::UpdateStatus,
        arg: u32,
    },
}

/// Crate-wide [`Result`](core::result::Result) alias.
pub type Result<T> = core::result::Result<T, Error>;

impl From<FrameError> for Error {
    fn from(err: FrameError) -> Self {
        match err {
            FrameError::PayloadTooLong { .. } => Error::FrameTooLong,
        }
    }
}
