//! Rust library for Medius, replacement firmware for the MAKCU box.

#![cfg_attr(not(windows), forbid(unsafe_code))]
#![cfg_attr(windows, deny(unsafe_code))]
#![warn(missing_debug_implementations)]

#[macro_use]
mod trace;

mod device;
mod error;
mod link;
pub(crate) mod protocol;
mod transport;
pub mod types;

#[cfg(feature = "mock")]
mod mock;

#[cfg(test)]
mod tests;

pub use device::Device;
pub use device::catch::EventStream;
pub use device::clip::ClipHandle;
pub use device::closer::StreamCloser;
pub use device::discover::BoxInfo;
pub use device::input::InputStream;
pub use device::logs::LogStream;
pub use device::options::{BEARING_WINDOW_DEFAULT, EMIT_MAX_HZ, NAME_MAX};
pub use device::raw::DEFAULT_TRANSFER_TIMEOUT;
pub use error::{Error, Result};
pub use link::{DEFAULT_KEEPALIVE_CADENCE, DEFAULT_QUERY_TIMEOUT};
pub use protocol::MAX_PAYLOAD;
pub use protocol::opcode::{
    CATCH_MAX_ENTRIES, CLIP_PKT_MATCH_POOL, CLIP_PKT_TRIG_MAX, CLIP_TRIG_MAX, LOCK_SCALE_BLOCK,
    LOCK_SCALE_MAX, LOCK_SCALE_MIN, LOCK_SCALE_PASS, PATCH_MAX_ENTRIES, PKT_MATCH_MAX,
    REWRITE_MATCH_MAX, REWRITE_MAX_ENTRIES, REWRITE_PAYLOAD_POOL, TRANSFER_OUT_MAX,
    TRANSFORM_MAX_ENTRIES,
};
pub use protocol::{DecodedFrame, FrameType};
pub use protocol::{MIN_PROTO_VER, PROTO_VER};
pub use transport::scan::find_medius;
pub use types::{
    Action, Axis, Bearing, BearingMode, Blanket, BusEvent, BusEventKind, Button, CLIP_EDGES_MAX,
    CLIP_ENTRY_MAX, CLIP_MOVES_MAX, CLIP_OUTPUTS_MAX, CLIP_RAW_MAX, Caps, Capture, CatchClass,
    CatchEntry, CatchEvent, CatchFilter, CatchState, ChipFirmware, Class, ClipAction, ClipBuilder,
    ClipFrame, ClipPacketTrigger, ClipPacketTriggerEntry, ClipSettings, ClipSource, ClipState,
    ClipStatus, ClipTrigger, ClockDomain, ClockEstimate, ControlStatus, CountersSnapshot,
    DeviceInfo, DeviceKind, Direction, DirectionMeaning, Edge, EmitPace, EmitPaceStatus,
    FirmwareInfo, Health, ImageState, ImperfectStatus, Input, InputEvent, KbdCaps, Key, KeyLight,
    LedMode, LedTarget, LockEntry, LockScope, LockTarget, Locks, LogLevel, LogLine, MediaKey,
    Motion, MotionEvent, MouseCaps, MoveTiming, OutputTarget, OutputValue, PadAxis, PadAxisEvent,
    PadButton, PadCaps, PadEffect, PadEffectKind, PadHaptic, PadKind, PadLight, PadMotion,
    PadMotionEvent, PadMotor, PadOutput, PadOutputEvent, PadOutputValue, PadStick, PadTouch,
    PadTouchAxis, PadTouchEvent, PadTrigger, Patch, PatchEntry, PatchKey, PatchSection, PatchSet,
    PendingMotion, PortInfo, Rate, RebootTarget, ReleaseTarget, RenderMode, RenderStatus,
    RewriteAction, RewriteClass, RewriteEntry, RewriteKey, RewriteRule, RewriteTable, Rgb, Setup,
    SpreadStatus, Stamped, Stats, Timeline, Timestamped, Touch, TrafficClass, TrafficEvent,
    TransferOutcome, TransferStage, TransferStatus, Transform, TransformKey, TransformOp,
    Transforms, TriggerEffect, UpdateProgress, UpdateStatus, UpdateTarget, Usage, UsageSnapshot,
    Version,
};

#[cfg(feature = "async")]
pub use device::asyncv::{AsyncClipHandle, AsyncDevice};
#[cfg(feature = "mock")]
pub use mock::MockBox;
