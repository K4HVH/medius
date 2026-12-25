//! `#[repr(C)]` mirror types: flat PODs, sized so nothing the wire carries is truncated.

use std::os::raw::c_char;

/// Most held usages in one catch snapshot.
pub const MEDIUS_MAX_USAGES: usize = 256;
/// Most entries in a decoded `RESP(LOCKS)`.
pub const MEDIUS_MAX_LOCKS: usize = 256;
/// Log line text capacity (the wire payload is <=512 bytes).
pub const MEDIUS_MAX_LOG_TEXT: usize = 512;
/// Discovered serial-port path capacity.
pub const MEDIUS_MAX_PATH: usize = 512;
/// Cloned device product string capacity (the wire caps it at 127 bytes).
pub const MEDIUS_MAX_PRODUCT: usize = 128;
/// Box name capacity: the wire's 32 bytes plus the NUL.
pub const MEDIUS_MAX_NAME: usize = 33;
/// Control adapter serial string capacity.
pub const MEDIUS_MAX_SERIAL: usize = 128;

/// Box CATCH subscription table size.
pub const MEDIUS_MAX_CATCH_ENTRIES: usize = 32;
/// Most traffic payload bytes per event.
pub const MEDIUS_MAX_TRAFFIC_BYTES: usize = 180;

/// Most rows in a decoded `RESP(REWRITE)` (firmware `REWRITE_TAB_MAX`).
pub const MEDIUS_MAX_REWRITE_ENTRIES: usize = 32;
/// Most rows in a decoded `RESP(PATCHES)` (firmware `PATCH_MAX`).
pub const MEDIUS_MAX_PATCH_ENTRIES: usize = 16;
/// Most entries in a decoded `RESP(TRANSFORMS)`.
pub const MEDIUS_MAX_TRANSFORM_ENTRIES: usize = 32;
/// Most `match`/`mask` bytes one rewrite rule compares (firmware `REWRITE_MATCH_MAX`).
pub const MEDIUS_MAX_REWRITE_MATCH: usize = 16;
/// Rewrite payload bytes the box holds across all rules (firmware `REWRITE_POOL`).
pub const MEDIUS_REWRITE_PAYLOAD_POOL: usize = 2048;

// Literals: cbindgen cannot constant-fold another crate's value into a `#define`.
const _: () = {
    assert!(MEDIUS_MAX_CATCH_ENTRIES == medius::CATCH_MAX_ENTRIES);
    assert!(MEDIUS_MAX_REWRITE_ENTRIES == medius::REWRITE_MAX_ENTRIES);
    assert!(MEDIUS_MAX_PATCH_ENTRIES == medius::PATCH_MAX_ENTRIES);
    assert!(MEDIUS_MAX_TRANSFORM_ENTRIES == medius::TRANSFORM_MAX_ENTRIES);
    assert!(MEDIUS_MAX_REWRITE_MATCH == medius::REWRITE_MATCH_MAX);
    assert!(MEDIUS_REWRITE_PAYLOAD_POOL == medius::REWRITE_PAYLOAD_POOL);
    assert!(MEDIUS_MAX_DEV_PAYLOAD == medius::MAX_PAYLOAD);
    assert!(MEDIUS_MAX_TRANSFER_OUT == medius::TRANSFER_OUT_MAX);
};
/// Largest byte payload one control-link frame carries (`MAX_PAYLOAD`).
pub const MEDIUS_MAX_DEV_PAYLOAD: usize = 512;
/// Most OUT data one `medius_device_transfer` carries: one frame less its header.
pub const MEDIUS_MAX_TRANSFER_OUT: usize = 501;
/// Longest control-transfer reply: wLength 65535 rounded up to whole 64-byte packets.
pub const MEDIUS_MAX_TRANSFER_REPLY: usize = 65536;

/// CATCH classes (`MediusCatchFilter::class`). 0-3 are a mouse's and a keyboard's `LOCK` and `INJECT`
/// classes; 4-11 are byte-oriented traffic; 12-16 are a controller's; 17 is a keyboard's lights.
pub const MEDIUS_CATCH_CLASS_BTN: u8 = 0;
pub const MEDIUS_CATCH_CLASS_KEY: u8 = 1;
pub const MEDIUS_CATCH_CLASS_MEDIA: u8 = 2;
pub const MEDIUS_CATCH_CLASS_AXIS: u8 = 3;
/// Raw HID input report bytes, keyed by interface number.
pub const MEDIUS_CATCH_CLASS_HID_IN: u8 = 4;
/// Interrupt-OUT report bytes the PC wrote, keyed by endpoint number, direction OUT.
pub const MEDIUS_CATCH_CLASS_HID_OUT: u8 = 5;
/// Vendor-interface interrupt traffic, keyed by endpoint number and direction.
pub const MEDIUS_CATCH_CLASS_VENDOR_INTERRUPT: u8 = 6;
/// Vendor-interface bulk traffic, keyed by endpoint number and direction.
pub const MEDIUS_CATCH_CLASS_VENDOR_BULK: u8 = 7;
/// A control transaction the game PC received, keyed by endpoint number (0 = EP0).
pub const MEDIUS_CATCH_CLASS_CONTROL: u8 = 8;
/// Bytes the clone emitted, keyed by endpoint number, direction IN.
pub const MEDIUS_CATCH_CLASS_EMIT: u8 = 9;
/// Bus lifecycle: reset, suspend, configuration and interface changes, attach and detach.
pub const MEDIUS_CATCH_CLASS_BUS: u8 = 10;
/// A control transfer a clip ran against the real device, keyed by endpoint number (0 = EP0).
pub const MEDIUS_CATCH_CLASS_CLIP_TRANSFER: u8 = 11;
/// Controller button edges, keyed by `MEDIUS_PAD_BUTTON_*`.
pub const MEDIUS_CATCH_CLASS_PAD_BTN: u8 = 12;
/// A controller's sticks and triggers, keyed by `MEDIUS_PAD_AXIS_*`.
pub const MEDIUS_CATCH_CLASS_PAD_AXIS: u8 = 13;
/// A controller's gyro and accelerometer, keyed by `MEDIUS_PAD_MOTION_*`.
pub const MEDIUS_CATCH_CLASS_PAD_MOTION: u8 = 14;
/// Fingers on a controller's touchpad, keyed by `MEDIUS_PAD_TOUCH_*`.
pub const MEDIUS_CATCH_CLASS_PAD_TOUCH: u8 = 15;
/// What the game sends a controller, keyed by `MEDIUS_PAD_OUTPUT_*`.
pub const MEDIUS_CATCH_CLASS_PAD_OUTPUT: u8 = 16;
/// A keyboard's lights, keyed by `MEDIUS_KEY_LIGHT_*`.
pub const MEDIUS_CATCH_CLASS_KEY_LIGHT: u8 = 17;
/// Wildcard: every class.
pub const MEDIUS_CATCH_CLASS_ANY: u8 = 0xFF;
/// Wildcard: every id within a class.
pub const MEDIUS_CATCH_ID_ANY: u16 = 0xFFFF;

/// How many filters `medius_catch_filter_all_input` writes.
pub const MEDIUS_ALL_INPUT_FILTERS: usize = 8;

/// `MediusPadOutputEvent::duration_ms` when a motor's level lasts until the game changes it.
pub const MEDIUS_PAD_DURATION_NONE: u16 = 65535;

/// `MediusClockEstimate::age_ms` when the box has no estimate yet.
pub const MEDIUS_CLOCK_AGE_NONE: u32 = u32::MAX;

/// `MediusClockEstimate::rate_ppb` when the box has fitted no drift rate.
pub const MEDIUS_CLOCK_RATE_NONE: i32 = i32::MIN;

/// A keyboard key as a HID Keyboard/Keypad usage; modifiers are `0xE0..=0xE7`.
pub type MediusKey = u8;
/// A media key as a 16-bit HID Consumer usage.
pub type MediusMediaKey = u16;
/// A CATCH class: a `MEDIUS_CATCH_CLASS_*` value.
pub type MediusCatchClass = u8;

/// A mouse button; values are the firmware button ids.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediusButton {
    Left = 0,
    Right = 1,
    Middle = 2,
    Side1 = 3,
    Side2 = 4,
}

/// A light on a keyboard; values are HID LED usages, the wire ids. Any other light is its usage number, 6
/// to 63.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediusKeyLight {
    NumLock = 1,
    CapsLock = 2,
    ScrollLock = 3,
    Compose = 4,
    Kana = 5,
}

/// A controller button; values are the wire ids. `SOUTH` to `MISC6` are the same buttons on every kind of
/// controller the box knows the layout of. `N1` to `N32` are the numbered buttons of a generic controller,
/// whose descriptor does not say which one is A. `MediusPadCaps::buttons` says which the cloned controller
/// has.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediusPadButton {
    /// A on an Xbox controller, cross on a PlayStation controller.
    South = 0,
    /// B, or circle.
    East = 1,
    /// X, or square.
    West = 2,
    /// Y, or triangle.
    North = 3,
    /// View, Create, Share or minus.
    Back = 4,
    /// The Xbox, PS or Home button.
    Guide = 5,
    /// Menu, Options or plus.
    Start = 6,
    /// Left stick click.
    LeftStick = 7,
    /// Right stick click.
    RightStick = 8,
    LeftShoulder = 9,
    RightShoulder = 10,
    DpadUp = 11,
    DpadDown = 12,
    DpadLeft = 13,
    DpadRight = 14,
    /// Share on an Xbox Series controller, mute on a DualSense, capture on a Switch Pro.
    Misc1 = 15,
    RightPaddle1 = 16,
    LeftPaddle1 = 17,
    RightPaddle2 = 18,
    LeftPaddle2 = 19,
    /// Touchpad click.
    Touchpad = 20,
    Misc2 = 21,
    Misc3 = 22,
    Misc4 = 23,
    Misc5 = 24,
    Misc6 = 25,
    /// Button 1 of a generic controller.
    N1 = 32,
    N2 = 33,
    N3 = 34,
    N4 = 35,
    N5 = 36,
    N6 = 37,
    N7 = 38,
    N8 = 39,
    N9 = 40,
    N10 = 41,
    N11 = 42,
    N12 = 43,
    N13 = 44,
    N14 = 45,
    N15 = 46,
    N16 = 47,
    N17 = 48,
    N18 = 49,
    N19 = 50,
    N20 = 51,
    N21 = 52,
    N22 = 53,
    N23 = 54,
    N24 = 55,
    N25 = 56,
    N26 = 57,
    N27 = 58,
    N28 = 59,
    N29 = 60,
    N30 = 61,
    N31 = 62,
    /// Button 32 of a generic controller.
    N32 = 63,
}

/// A stick axis or trigger of a controller; values are the wire ids. Full stick is -32768 to 32767; full
/// trigger is 0 to 65535.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediusPadAxis {
    /// Left stick X (right positive).
    LeftX = 0,
    /// Left stick Y (down positive).
    LeftY = 1,
    /// Right stick X (right positive).
    RightX = 2,
    /// Right stick Y (down positive).
    RightY = 3,
    /// Left trigger (0 at rest).
    LeftTrigger = 4,
    /// Right trigger (0 at rest).
    RightTrigger = 5,
}

/// A gyro axis, in thousandths of a degree a second, or an accelerometer axis, in millionths of g;
/// values are the wire ids. A controller lying flat reads about 1,000,000 on `MEDIUS_PAD_MOTION_ACCEL_Y`.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediusPadMotion {
    GyroX = 0,
    GyroY = 1,
    GyroZ = 2,
    AccelX = 3,
    AccelY = 4,
    AccelZ = 5,
}

/// A finger on a controller's touchpad; values are the wire ids.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediusPadTouch {
    /// First finger, or a Steam Controller's left trackpad.
    First = 0,
    /// Second finger, or a Steam Controller's right trackpad.
    Second = 1,
}

/// One axis of a finger's position; values are the wire ids. An offset from the touchpad's centre, -32768
/// to 32767 (right and down positive), and 0 while the finger is up.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediusPadTouchAxis {
    FirstX = 2,
    FirstY = 3,
    SecondX = 4,
    SecondY = 5,
}

/// A stick of a controller, both axes.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediusPadStick {
    Left = 0,
    Right = 1,
}

/// A trigger of a controller: its pull, or the effect on it.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediusPadTrigger {
    Left = 0,
    Right = 1,
}

/// A motor of a controller; values are the wire ids. A level is 0 to 65535.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediusPadMotor {
    /// The heavy motor.
    Low = 0,
    /// The light motor.
    High = 1,
    LeftTrigger = 2,
    RightTrigger = 3,
}

/// A haptic of a controller, driven by audio samples; values are the wire ids.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediusPadHaptic {
    Left = 4,
    Right = 5,
}

/// A light on a controller; values are the wire ids.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediusPadLight {
    Colour = 8,
    /// The player lights.
    Player = 9,
    /// The mute button's light.
    Mute = 10,
    /// The guide button's light.
    Guide = 11,
}

/// Anything the game sends a controller; values are the wire ids.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediusPadOutput {
    /// The heavy motor.
    MotorLow = 0,
    /// The light motor.
    MotorHigh = 1,
    MotorLeftTrigger = 2,
    MotorRightTrigger = 3,
    HapticLeft = 4,
    HapticRight = 5,
    /// The left trigger's effect.
    EffectLeft = 6,
    /// The right trigger's effect.
    EffectRight = 7,
    LightColour = 8,
    /// The player lights.
    LightPlayer = 9,
    /// The mute button's light.
    LightMute = 10,
    /// The guide button's light.
    LightGuide = 11,
}

/// The kind of controller the clone presents.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediusPadKind {
    /// No controller.
    None = 0,
    /// Xbox One, Xbox Series and licensed controllers.
    Gip = 1,
    /// Xbox 360, and controllers in that mode.
    Xinput = 2,
    /// DualSense and DualSense Edge.
    DualSense = 3,
    /// DualShock 4.
    Ds4 = 4,
    /// Switch Pro Controller.
    SwitchPro = 5,
    /// Steam Controller, 2015 and 2026.
    Steam = 6,
    /// A HID joystick or controller, its buttons numbered `MEDIUS_PAD_BUTTON_N1` on. A kind this build
    /// doesn't know reads as this too, so check `MediusPadCaps::buttons` before using numbered buttons.
    Generic = 7,
}

/// The kind of a `MediusPadEffect` or `MediusTriggerEffect`.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediusPadEffectKind {
    /// No resistance.
    Off = 0,
    /// Resistance from `start` to `end`.
    Feedback = 1,
    /// Resistance from `start` that gives way at `end`.
    Weapon = 2,
    /// Vibration from `start` to `end`, at `hz`.
    Vibration = 3,
    /// Any other effect the game set; read `raw`. `medius_device_output` refuses it.
    Other = 255,
}

/// An injection override action.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediusAction {
    SoftRelease = 0,
    Press = 1,
    ForceRelease = 2,
}

/// Reboot target: chip and mode.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediusRebootTarget {
    DeviceDownload = 0,
    HostDownload = 1,
    DeviceRun = 2,
    HostRun = 3,
}

/// What paces injected motion.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediusEmitMode {
    Learned = 0,
    Interval = 1,
    Fixed = 2,
}

/// Motion render texture: the paced fill (`MEDIUS_RENDER_MODE_OFF`) or the learned native texture.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediusRenderMode {
    Off = 0,
    Stock = 1,
    Despiked = 2,
    Unsmoothed = 3,
}

/// Which status LED a command addresses.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediusLedTarget {
    Device = 0,
    Host = 1,
    Both = 2,
}

/// LED drive mode.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediusLedMode {
    Auto = 0,
    Off = 1,
    Solid = 2,
    Blink = 3,
}

/// Which edge or side of a control a lock applies to.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediusDirection {
    /// Both edges, signs or flows.
    Both = 0,
    Positive = 1,
    Negative = 2,
    /// Axis sign along the bearing (the injected direction), not a fixed axis sign. Inert while no
    /// bearing is live. For anything but a button, key, media usage, finger or keyboard light. On a
    /// controller the bearing is the sign of the value a move set.
    With = 3,
    /// Axis sign opposing the bearing (the injected direction), not a fixed axis sign. Inert while
    /// no bearing is live. Takes the same targets as `MEDIUS_DIRECTION_WITH`.
    Against = 4,
}

/// How the box reads whether native motion runs with or against injected motion.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediusBearingMode {
    /// Each axis compares its sign against its bearing.
    PerAxis = 0,
    /// Projects the native delta onto the injected XY vector. One relative scale governs both
    /// axes: the lower of X's and Y's, which is also what reads back. Each axis's absolute scale
    /// then applies to what the projection left on that axis, not to the sign the report carried
    /// (an absolute scale governs what is emitted).
    Vector = 1,
}

/// The configured bearing: what `MEDIUS_DIRECTION_WITH` / `_AGAINST` are measured against.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MediusBearing {
    /// How long, in ms, the last injected delta's direction stays the bearing. 0 = off: the
    /// relative directions are inert whatever their scale.
    pub window_ms: u16,
    pub mode: MediusBearingMode,
}

/// `LOCK` scale: percent of the native value kept. 0 blocks, 100 passes, >100 amplifies up to 255
/// (2.55x), and a negative scale reverses what it keeps, down to `MEDIUS_LOCK_SCALE_MIN`.
pub const MEDIUS_LOCK_SCALE_BLOCK: i16 = 0;
pub const MEDIUS_LOCK_SCALE_PASS: i16 = 100;
pub const MEDIUS_LOCK_SCALE_MAX: i16 = 255;
/// Most negative `LOCK` scale: `-100` inverts, `-50` keeps half, reversed. A button, key, media usage, finger
/// or keyboard light has nothing to reverse, and takes 0 or more.
// A literal, not a negation, so the header's `#define` needs no parentheses in a C expression.
pub const MEDIUS_LOCK_SCALE_MIN: i16 = -255;
const _: () = assert!(MEDIUS_LOCK_SCALE_MIN == -MEDIUS_LOCK_SCALE_MAX);
/// Bearing window before any host sets one, in ms.
pub const MEDIUS_BEARING_WINDOW_DEFAULT_MS: u16 = 20;

/// A whole group of controls for a blanket lock. In a clip's auto-lock scope a group is the bit
/// `1 << MEDIUS_BLANKET_*`.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediusBlanket {
    Aim = 0,
    Wheel = 1,
    Buttons = 2,
    Keys = 3,
    Media = 4,
    /// Every controller button.
    PadButtons = 5,
    /// Every stick axis and trigger.
    PadAxes = 6,
    /// Every gyro and accelerometer axis.
    PadMotion = 7,
    /// Both fingers on a controller's touchpad, with their positions.
    PadTouch = 8,
    /// Every motor, haptic, trigger effect and light on a controller.
    PadOutputs = 9,
    /// Every light on a keyboard.
    KeyLights = 10,
}

/// A device log line's severity.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediusLogLevel {
    Error = 0,
    Warn = 1,
    Info = 2,
    Debug = 3,
    Verbose = 4,
}

/// A wire frame type (the `TYPE` byte), for the mock recorder.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediusFrameType {
    Move = 0x01,
    Inject = 0x03,
    Reset = 0x04,
    Query = 0x05,
    Resp = 0x06,
    RebootDl = 0x07,
    Log = 0x08,
    Led = 0x09,
    Lock = 0x0A,
    Catch = 0x0B,
    MotionEvent = 0x0C,
    UsageEvent = 0x0F,
    TrafficEvent = 0x16,
    Option = 0x11,
    ClipAppend = 0x12,
    ClipCtrl = 0x13,
    ClipSet = 0x14,
    ClipTrigger = 0x15,
    Update = 0x17,
    UpdateResp = 0x18,
    // v3.4.0 advanced control layer (§3.14) and transforms (§3.15).
    Raw = 0x19,
    Transfer = 0x1A,
    TransferResp = 0x1B,
    Rewrite = 0x1C,
    Patch = 0x1D,
    Transform = 0x1E,
    Output = 0x1F,
    PadEvent = 0x20,
}

/// Which arm of a [`MediusCatchEvent`] is populated.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediusCatchEventKind {
    /// A relative-axis event (`data.motion`).
    Motion = 0,
    /// A held-usage snapshot for one class (`data.usages`).
    Usages = 1,
    /// Byte-oriented traffic (`data.traffic`).
    Traffic = 2,
    /// A controller's sticks and triggers (`data.pad_axes`).
    PadAxes = 3,
    /// A controller's gyro and accelerometer (`data.pad_motion`).
    PadMotion = 4,
    /// A finger on a controller's touchpad (`data.pad_touch`).
    PadTouch = 5,
    /// An output the game set on a controller (`data.pad_output`).
    PadOutput = 6,
}

/// Which chip's clock stamped an event.
///
/// The chips boot independently and their timers are unrelated: compare a stamp only with one from
/// the same domain. For one timeline, apply `MediusClockEstimate::offset_us` within its error
/// bound.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediusClockDomain {
    /// The device-facing chip: every report the real device sent.
    HostChip = 0,
    /// The PC-facing chip: everything the PC produced, everything the clone emitted, and a starting state
    /// the box sends.
    DeviceChip = 1,
}

/// The class of a [`MediusUsage`].
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediusClass {
    Button = 0,
    Key = 1,
    Media = 2,
    PadButton = 12,
    PadTouch = 15,
    /// A keyboard's lights, where held means lit. `medius_device_output` sets one, not an inject.
    KeyLight = 17,
}

/// A relative axis; values are the wire axis ids in `CATCH` and `LOCK` entries.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediusAxis {
    X = 0,
    Y = 1,
    Wheel = 2,
    /// AC Pan (horizontal scroll), a full peer of the wheel.
    Pan = 3,
}

/// Whether a move obeys movement riding and spreading or bypasses them.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediusMoveTiming {
    Ride = 0,
    Now = 1,
}

/// What a move does to the motion already held for a ride. A move that flushes or discards skips spreading.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediusPendingMotion {
    Keep = 0,
    Flush = 1,
    Discard = 2,
}

/// Which arm of a [`MediusMotion`] is populated.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediusMotionKind {
    Cursor = 0,
    Wheel = 1,
    /// AC Pan (horizontal scroll); read `pan`.
    Pan = 2,
    /// Both axes of a stick; read `id` (`MEDIUS_PAD_STICK_*`), `x` and `y`.
    Stick = 3,
    /// A trigger's pull; read `id` (`MEDIUS_PAD_TRIGGER_*`) and `x`.
    Trigger = 4,
    /// The gyro; read `x`, `y` and `z`.
    Gyro = 5,
    /// The accelerometer; read `x`, `y` and `z`.
    Accel = 6,
    /// An injected finger's position; read `id` (`MEDIUS_PAD_TOUCH_*`), `x` and `y`.
    Finger = 7,
}

/// What a lock or a transform addresses: a mouse axis, a momentary usage, or anything on a controller that
/// has a number.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediusLockTargetKind {
    /// The X cursor axis, by its counts in one native report, as the three after it are.
    X = 0,
    /// The Y cursor axis.
    Y = 1,
    /// The wheel.
    Wheel = 2,
    /// AC Pan (horizontal scroll).
    Pan = 3,
    /// A button, key, media usage, controller button or finger, down or up, or a keyboard's light, lit or
    /// dark; read `usage`.
    Usage = 4,
    /// A stick axis, -32768 to 32767, or a trigger, 0 to 65535; `id` is a `MEDIUS_PAD_AXIS_*` value.
    PadAxis = 5,
    /// A gyro or accelerometer axis; `id` is a `MEDIUS_PAD_MOTION_*` value.
    PadMotion = 6,
    /// A motor's level, 0 to 65535; `id` is a `MEDIUS_PAD_MOTOR_*` value.
    PadMotor = 7,
    /// The loudest audio sample the game sent a haptic, 0 to 32768; `id` is a
    /// `MEDIUS_PAD_HAPTIC_*` value.
    PadHaptic = 8,
    /// One axis of a finger's position, -32768 to 32767 from the touchpad's centre; `id` is a
    /// `MEDIUS_PAD_TOUCH_AXIS_*` value.
    PadTouchAxis = 9,
    /// A controller's light: the colour's brightest part, 0 to 255, the player lights' mask, the mute light's
    /// mode, 0 to 2, or the guide light's brightness, 0 to 255; `id` is a `MEDIUS_PAD_LIGHT_*` value.
    PadLight = 10,
    /// The strength of a trigger's effect, 0 to 8; `id` is a `MEDIUS_PAD_TRIGGER_*` value.
    PadEffect = 11,
}

/// What `medius_device_output` sets.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediusOutputTargetKind {
    /// A controller's motor; `id` is a `MEDIUS_PAD_MOTOR_*` value.
    PadMotor = 0,
    /// The effect on a controller's trigger; `id` is a `MEDIUS_PAD_TRIGGER_*` value.
    PadTrigger = 1,
    /// A controller's light; `id` is a `MEDIUS_PAD_LIGHT_*` value.
    PadLight = 2,
    /// A keyboard's light; `id` is a `MEDIUS_KEY_LIGHT_*` value.
    KeyLight = 3,
}

/// Which arm of a [`MediusOutputValue`] is populated.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediusOutputValueKind {
    /// A motor's level, the player lights' mask, the mute light's mode or the guide light's brightness;
    /// read `level`.
    Level = 0,
    /// A keyboard's light, lit or dark; read `on`.
    On = 1,
    /// A controller light's colour; read `r`, `g` and `b`.
    Colour = 2,
    /// A trigger's effect; read `effect`.
    Effect = 3,
}

/// What fires a `MediusClipTrigger`.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediusClipSourceKind {
    /// A native button, key, media usage, controller button or finger, or a keyboard's light; read `usage`. A
    /// `usage.id` of `MEDIUS_CATCH_ID_ANY` is any usage of its class.
    Usage = 0,
    /// A mouse axis, by its counts in one native report; `id` is a `MEDIUS_AXIS_*` value.
    Axis = 1,
    /// A stick axis or trigger; `id` is a `MEDIUS_PAD_AXIS_*` value.
    PadAxis = 2,
    /// A gyro or accelerometer axis; `id` is a `MEDIUS_PAD_MOTION_*` value.
    PadMotion = 3,
    /// One axis of a finger's position; `id` is a `MEDIUS_PAD_TOUCH_AXIS_*` value.
    PadTouchAxis = 4,
    /// What the game sends a controller; `id` is a `MEDIUS_PAD_OUTPUT_*` value. Its number is a motor's
    /// level, a haptic's loudest sample, an effect's strength, the brightest of a colour's red, green and
    /// blue, the player lights' mask, the mute light's mode or the guide light's brightness.
    PadOutput = 5,
    /// A bus event; `id` is a `MEDIUS_BUS_EVENT_KIND_*` value.
    Bus = 6,
}

/// A momentary usage; build with the `medius_usage_*` helpers.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MediusUsage {
    /// A `MEDIUS_CLASS_*` value.
    pub kind: u8,
    pub id: u16,
}

/// Which edge of a clip trigger's source fires it (matches the lock direction wire values).
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediusEdge {
    /// Either edge.
    Both = 0,
    /// A usage pressed or a light lit, or a number that goes past its level.
    Press = 1,
    /// A usage released or a light dark, or a number that comes back.
    Release = 2,
}

/// The clip action a `MediusClipTrigger` or `MediusClipPacketTrigger` drives.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediusClipAction {
    Start = 0,
    Stop = 1,
    Pause = 2,
    Resume = 3,
    Restart = 4,
    Toggle = 5,
}

/// What fires a `MediusClipTrigger`; build with the `medius_clip_source_*` helpers.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MediusClipSource {
    /// A `MEDIUS_CLIP_SOURCE_KIND_*` value.
    pub kind: u8,
    /// Read where `kind` is `MEDIUS_CLIP_SOURCE_KIND_USAGE`.
    pub usage: MediusUsage,
    /// The control's id, read for any other `kind`.
    pub id: u16,
}

/// One clip trigger: `on`'s `edge` drives `action`. The box keys triggers by `on`, `edge` and `level`'s
/// sign.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MediusClipTrigger {
    pub on: MediusClipSource,
    /// The level a number goes past, with a sign: 16000 is 16000 and up, -16000 is -16000 and down. 0 for a
    /// usage or a bus event.
    pub level: i32,
    /// A `MEDIUS_EDGE_*` value. A mouse axis or a bus event has one edge, and any value names it.
    pub edge: u8,
    /// A `MEDIUS_CLIP_ACTION_*` value.
    pub action: u8,
    /// Hide the control until it's released or comes back from the level. A controller output or a keyboard's
    /// light is hidden from the real device, anything else from the game PC. It does nothing with
    /// `MEDIUS_EDGE_RELEASE`; 0 for a bus event.
    pub consume: u8,
    /// Fire on the first of several native reports in a row that reach the level, instead of on each. For a
    /// mouse axis only.
    pub once_per_run: u8,
}

/// The clip triggers the box holds: `entries[0..n]` (`medius_device_query_clip_triggers`).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MediusClipTriggers {
    /// Valid entries in `entries`.
    pub n: u16,
    pub entries: [MediusClipTrigger; MEDIUS_CLIP_TRIG_MAX],
}

/// What `medius_device_move_axis` moves: a mouse axis by a delta, or a stick, trigger, motion
/// sensor or finger to a value that stays until its next move. Build with the `medius_motion_*` helpers.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MediusMotion {
    /// A `MEDIUS_MOTION_KIND_*` value.
    pub kind: u8,
    pub dx: i16,
    pub dy: i16,
    pub wheel: i16,
    pub pan: i16,
    /// The stick, trigger or finger.
    pub id: u8,
    /// X, or a trigger's pull.
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

/// A lock or transform target; build with the `medius_lock_target_*` helpers.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MediusLockTarget {
    /// A `MEDIUS_LOCK_TARGET_KIND_*` value.
    pub kind: u8,
    /// Read where `kind` is `MEDIUS_LOCK_TARGET_KIND_USAGE`.
    pub usage: MediusUsage,
    /// The control's id, read where `kind` is one of the `MEDIUS_LOCK_TARGET_KIND_PAD_*` values.
    pub id: u16,
}

/// What `medius_device_output` sets; build with the `medius_output_target_*` helpers.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MediusOutputTarget {
    /// A `MEDIUS_OUTPUT_TARGET_KIND_*` value.
    pub kind: u8,
    pub id: u16,
}

/// A trigger effect to set; build with the `medius_trigger_effect_*` helpers. A zone is a tenth of the
/// trigger's travel, 0 to 9 from rest.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MediusTriggerEffect {
    /// Any `MEDIUS_PAD_EFFECT_KIND_*` value but `MEDIUS_PAD_EFFECT_KIND_OTHER`.
    pub kind: u8,
    /// First zone of the effect.
    pub start: u8,
    /// Last zone of the effect.
    pub end: u8,
    /// 1 to 8.
    pub strength: u8,
    /// 1 to 255, for a vibration only.
    pub hz: u8,
}

/// Value `medius_device_output` sets; build with the `medius_output_value_*` helpers.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MediusOutputValue {
    /// A `MEDIUS_OUTPUT_VALUE_KIND_*` value.
    pub kind: u8,
    pub level: i32,
    pub on: u8,
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub effect: MediusTriggerEffect,
}

/// The cloned device's primary kind, from its descriptors.
///
/// A device with a mouse and a keyboard reads keyboard if it has a full key bitmap (unless it
/// declares Boot for both) or declares Boot for its keyboard only. Otherwise it reads mouse. With no
/// full key bitmap and no Boot mouse, its first use settles it (motion: mouse; typing: keyboard),
/// kept per device. A mouse or keyboard that also presents a controller keeps its kind;
/// `medius_caps_has_pad` finds the controller.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediusDeviceKind {
    Unknown = 0,
    Keyboard = 1,
    Mouse = 2,
    /// A controller.
    Pad = 3,
}

/// Decoded firmware version; `mac` is the device chip's base MAC, a stable per-box identity.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MediusVersion {
    pub proto_ver: u8,
    pub fw_major: u8,
    pub fw_minor: u8,
    pub fw_patch: u8,
    pub mac: [u8; 6],
    pub name: [c_char; MEDIUS_MAX_NAME],
}

/// One chip's firmware version and booted app slot.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MediusChipFirmware {
    pub major: u8,
    pub minor: u8,
    pub patch: u8,
    /// 0 = ota_0, 1 = ota_1.
    pub slot: u8,
    /// 0 new, 1 pending-verify, 2 valid, 3 invalid, 4 aborted, 0xFF unknown.
    pub state: u8,
}

/// The detail of a `MEDIUS_STATUS_ERR_UPDATE`: the update op the box refused and its status.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MediusUpdateError {
    /// The op: 0 begin, 1 data, 2 end, 3 abort, 4 activate.
    pub op: u8,
    /// The update status byte (protocol §4.16), such as 0x1B for a chip on probation.
    pub status: u8,
    /// The status argument; what it holds depends on the status (§4.16).
    pub arg: u32,
}

/// Both chips' firmware state (`RESP(FIRMWARE)`).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MediusFirmwareInfo {
    pub device: MediusChipFirmware,
    /// 0 when the host chip has not replied over the inter-chip link; `host` is then meaningless.
    pub host_present: u8,
    pub host: MediusChipFirmware,
    /// Usable bytes per spare slot, the same on both chips.
    pub slot_size: u32,
    pub device_staged: u8,
    pub host_staged: u8,
}

/// Box health flags, each 0 or 1.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MediusHealth {
    pub link_up: u8,
    pub mouse_attached: u8,
    pub clone_configured: u8,
    pub injection_active: u8,
    pub rate_confident: u8,
    pub lock_on: u8,
    pub catch_on: u8,
    pub kbd_attached: u8,
    /// The rewrite-rule table is non-empty.
    pub rewrite_on: u8,
    /// The clone serves a patched descriptor set.
    pub patch_on: u8,
    /// The transform table is non-empty.
    pub transform_on: u8,
    /// A controller is attached, cloned and injectable. On a dongle, a controller is connected to it.
    pub pad_attached: u8,
}

/// Cloned device mouse capabilities.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MediusMouseCaps {
    pub n_buttons: u8,
    pub has_x: u8,
    pub has_y: u8,
    pub has_wheel: u8,
    /// AC Pan (horizontal scroll) present.
    pub pan: u8,
    pub has_report_id: u8,
    pub n_hid: u8,
}

/// Cloned device keyboard capabilities; `n_keys == 0xFF` means an NKRO bitmap.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MediusKbdCaps {
    pub n_keys: u8,
    pub nkro: u8,
    pub has_consumer: u8,
    pub has_system: u8,
    pub has_report_id: u8,
    /// `MEDIUS_KEY_LIGHT_*` usages the keyboard has, one bit each:
    /// `caps.keyboard.lights >> MEDIUS_KEY_LIGHT_CAPS_LOCK & 1`.
    pub lights: u64,
}

/// Cloned controller capabilities. Each mask holds one bit per wire id:
/// `caps.pad.buttons >> MEDIUS_PAD_BUTTON_GUIDE & 1`.
///
/// The fields read the same while a dongle has no controller connected; `MediusHealth::pad_attached` says
/// whether one is.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MediusPadCaps {
    /// A `MEDIUS_PAD_KIND_*` value.
    pub kind: u8,
    /// `MEDIUS_PAD_BUTTON_*` ids the controller has.
    pub buttons: u64,
    /// `MEDIUS_PAD_AXIS_*` ids the controller has.
    pub axes: u8,
    /// `MEDIUS_PAD_MOTION_*` ids the controller has.
    pub motion: u8,
    /// `MEDIUS_PAD_TOUCH_*` ids the controller has.
    pub touch: u8,
    /// `MEDIUS_PAD_OUTPUT_*` ids the controller has.
    pub outputs: u16,
}

/// Cloned device capabilities.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MediusCaps {
    pub mouse: MediusMouseCaps,
    pub keyboard: MediusKbdCaps,
    pub mouse_change_driven: u8,
    pub kbd_change_driven: u8,
    /// All-zero when the clone has no controller.
    pub pad: MediusPadCaps,
}

/// The cloned device's USB identity, primary kind, and product string.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MediusDeviceInfo {
    pub vid: u16,
    pub pid: u16,
    pub bcd_device: u16,
    pub bcd_usb: u16,
    pub has_serial: u8,
    pub has_bos: u8,
    /// A `MEDIUS_DEVICE_KIND_*` value.
    pub kind: u8,
    pub product: [c_char; MEDIUS_MAX_PRODUCT],
}

/// Native report rate measured off the live report stream, and the clone's poll period.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MediusRate {
    pub native_period_us: u16,
    pub poll_period_us: u16,
    pub confident: u8,
    pub change_driven: u8,
}

/// Box-side delivery and telemetry counters.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MediusStats {
    pub inject_emits: u32,
    /// Input reports never emitted to the game PC; should stay 0.
    pub tx_drops: u16,
    pub tx_merges: u16,
    pub tx_maxdepth: u8,
    pub tx_wedges: u8,
    pub wakeups: u16,
    pub reset_count: u16,
    pub config_count: u16,
    /// Input-carrying frames the device chip could not take off the inter-chip link: each a mouse
    /// report or injected delta never emitted. Should stay 0.
    pub link_rx_drops: u32,
    /// The same count for the host chip, relayed over the link.
    pub host_rx_drops: u32,
    /// Relayed traffic and commands that went no further, never native input.
    pub relay_drops: u32,
    /// Times the box released host-set session state. A controller connecting after the box discarded a
    /// press, move or output for want of one counts too. 0 at boot; wraps, so compare for inequality.
    pub session: u16,
    /// Restarts of the host chip since the device chip booted.
    pub host_restarts: u16,
    /// Audio packets lost from the real device to the PC (a controller's microphone).
    pub audio_in_drops: u32,
    /// Audio packets lost from the PC to the real device (a controller's speaker, headset and
    /// haptics).
    pub audio_out_drops: u32,
}

/// One entry in a decoded `RESP(LOCKS)`: what is weighed, in which direction, by how much.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MediusLockEntry {
    pub target: MediusLockTarget,
    /// Every key, or every media usage (`target.usage.kind`). The box reports any other blanket control by
    /// control.
    pub is_blanket: bool,
    /// A `MEDIUS_DIRECTION_*` value: the direction of the target this entry weighs, `BOTH` where the two
    /// fixed directions hold one scale and the relative pair passes. A byte, not `MediusDirection`, so the
    /// boundary can validate it; C++ (`enum : uint8_t`) needs a cast to assign it to one.
    pub direction: u8,
    /// Percent of the native value kept: 0 blocks, 100 passes, >100 amplifies, and a negative scale
    /// reverses what it keeps. A momentary usage carries one bit, so the box stores a block or a
    /// pass and never reports a value between.
    ///
    /// This is the figure the box applies, which can differ from the one sent. In
    /// `MEDIUS_BEARING_MODE_VECTOR` one relative scale (the lower of X's and Y's) governs both
    /// axes, and both relative entries carry it. Each stick of a controller does the same.
    pub scale: i16,
}

/// The active locks: `entries[0..n]`. Use `medius_locks_is_locked` to test a target/direction.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MediusLocks {
    pub n: u16,
    pub entries: [MediusLockEntry; MEDIUS_MAX_LOCKS],
}

/// One CATCH subscription entry; build with a `medius_catch_filter_*` helper.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MediusCatchFilter {
    /// One of `MEDIUS_CATCH_CLASS_*`, or `MEDIUS_CATCH_CLASS_ANY`.
    pub class: MediusCatchClass,
    /// The class-specific id, or `MEDIUS_CATCH_ID_ANY`.
    pub id: u16,
    /// A `MEDIUS_DIRECTION_*` value: press/release edge, sign of a delta or value, or IN/OUT on traffic
    /// classes.
    pub direction: u8,
    /// Bytes kept per event; 0 keeps the whole packet. Traffic classes only: any other class carries
    /// no packet, so a non-zero capture on one is refused at subscribe time.
    pub capture: u8,
}

/// One `MediusCatchState` row: a live subscription and its drop count.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MediusCatchEntry {
    pub filter: MediusCatchFilter,
    /// Events this entry could not queue.
    pub dropped: u16,
}

/// Measured offset between the two chips' clocks, from `RESP(CATCH)`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MediusClockEstimate {
    /// The host chip's clock minus the device chip's, in microseconds.
    pub offset_us: i32,
    /// Relative crystal drift in parts per billion, or `MEDIUS_CLOCK_RATE_NONE` when the box has
    /// fitted none (as on a link too busy for enough clean exchanges). A fitted 0 means the
    /// crystals match.
    pub rate_ppb: i32,
    /// Best round trip in the window; the offset is good to ~half of it.
    pub delay_us: u16,
    /// Estimate age, or `MEDIUS_CLOCK_AGE_NONE` before the first estimate. An unmeasured offset
    /// reads 0, and applying it would shift every cross-domain stamp.
    pub age_ms: u32,
}

/// Decoded `RESP(CATCH)`: the live subscription table in `entries[0..n]`, its drop counts, and the
/// measured inter-chip clock estimate. A filter on one usage is in the table as its whole class.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MediusCatchState {
    /// The box refused an entry because its table is full.
    pub table_full: u8,
    /// Box-wide events dropped under back-pressure.
    pub dropped: u32,
    pub clock: MediusClockEstimate,
    /// Valid entries in `entries`.
    pub n: u16,
    pub entries: [MediusCatchEntry; MEDIUS_MAX_CATCH_ENTRIES],
}

/// Imperfect-clone opt-in and over-capacity status, each 0 or 1.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MediusImperfectStatus {
    /// The opt-in: the box may clone a device it can't clone faithfully.
    pub allowed: u8,
    /// The attached device has >6 HID interfaces, or more IN endpoints live at once than the box's 4
    /// transmit FIFOs.
    pub over_capacity: u8,
    /// The live clone is imperfect: an opted-in device the box can't clone faithfully, a forced
    /// rate, or a served descriptor-patch set. Also set with nothing cloned, if the box refused the
    /// attached device because it could only clone it imperfectly.
    pub clone_imperfect: u8,
}

// Advanced control layer (§3.14): raw injection, control transfers, rewrite rules, descriptor
// patches. Gated on `medius_device_allow_imperfect_clones`.

/// A traffic class a rewrite rule addresses, as the `class` byte of a `MediusRewriteRule`.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediusRewriteClass {
    HidIn = 4,
    HidOut = 5,
    VendorInterrupt = 6,
    VendorBulk = 7,
    Control = 8,
    Emit = 9,
    Any = 0xFF,
}

/// What the top-ranked matching rewrite rule does to the packet, as the `action` byte.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediusRewriteAction {
    Pass = 0,
    Drop = 1,
    Patch = 2,
    Replace = 3,
    Answer = 4,
    Stall = 5,
    Nak = 6,
    ReplyPatch = 7,
    ReplyReplace = 8,
}

/// Which descriptor a patch overwrites (§3.14), as the `section` byte of a
/// `MediusPatch`/`MediusPatchEntry`.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediusPatchSection {
    Device = 0,
    Config = 1,
    Report = 2,
    String = 3,
    Bos = 4,
}

/// How a control transfer ended: the `status` byte of a `MediusTransferOutcome`.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediusTransferStatus {
    /// Completed.
    Ok = 0x00,
    /// The game PC held the pipe until the timeout, or took it from the transfer in `stage`.
    Busy = 0xF9,
    /// The game PC has suspended the clone, and with it the real device: nothing was sent.
    Suspended = 0xFA,
    /// Native packets were corrupt or overran the buffer, or the host chip had no free channel.
    Error = 0xFB,
    /// Never sent: the opt-in is off, `ep` is undeclared, or the box had no room for it.
    Refused = 0xFC,
    /// The real device STALLed, in `stage`.
    Stall = 0xFD,
    /// No answer: the real device NAKed until the timeout, or the host chip's reply was lost.
    NoAnswer = 0xFE,
    /// No device attached.
    NoDevice = 0xFF,
}

/// Where a control transfer ended: the `stage` byte of a `MediusTransferOutcome`.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediusTransferStage {
    Setup = 0,
    Data = 1,
    /// The status stage, where a completed transfer ends.
    Status = 2,
}

/// A USB setup packet: the eight `<BBHHH>` little-endian bytes of `bmRequestType`, `bRequest`,
/// `wValue`, `wIndex`, `wLength` (USB spec §9.3). `length` is the data stage: bytes to read for IN,
/// the OUT data length otherwise.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MediusSetup {
    pub request_type: u8,
    pub request: u8,
    pub value: u16,
    pub index: u16,
    pub length: u16,
}

/// Outcome of `medius_device_transfer`: how and where it ended, and the native reply's length.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MediusTransferOutcome {
    /// How the transfer ended: a `MEDIUS_TRANSFER_STATUS_*` value, or a byte no constant names.
    pub status: u8,
    /// Where the transfer ended: a `MEDIUS_TRANSFER_STAGE_*` value, or a byte no constant names.
    pub stage: u8,
    /// The native reply's length; bytes past `reply_cap` were not written to `reply`.
    pub len: usize,
}

/// A rewrite rule, keyed by `(class, id, direction, match, mask)`.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MediusRewriteRule {
    /// One of `MEDIUS_REWRITE_CLASS_*`. A byte, not `MediusRewriteClass`, so the boundary can
    /// validate it; C++ (`enum : uint8_t`) needs a cast to assign it to one.
    pub class: u8,
    /// Address within the class: interface or endpoint number.
    pub id: u16,
    /// A `MEDIUS_DIRECTION_*` value: `BOTH`, `POSITIVE` or `NEGATIVE`. A byte, not
    /// `MediusDirection`, so the boundary can validate it; C++ needs a cast to assign it to one.
    pub direction: u8,
    /// One of `MEDIUS_REWRITE_ACTION_*`. A byte, not `MediusRewriteAction`, so the boundary can
    /// validate it; C++ needs a cast to assign it to one.
    pub action: u8,
    /// Where a `MEDIUS_REWRITE_ACTION_PATCH`/`_REPLY_PATCH` writes; other actions ignore it.
    pub offset: u16,
    /// Valid bytes in `match_bytes` (must equal `mask_len`).
    pub match_len: u16,
    /// Valid bytes in `mask` (must equal `match_len`).
    pub mask_len: u16,
    /// Valid bytes in `payload`.
    pub payload_len: u16,
    pub match_bytes: [u8; MEDIUS_MAX_REWRITE_MATCH],
    pub mask: [u8; MEDIUS_MAX_REWRITE_MATCH],
    pub payload: [u8; MEDIUS_MAX_DEV_PAYLOAD],
}

/// One decoded `RESP(REWRITE)` row (§4.17): a rule's address, action and live counters, without its
/// match/mask/payload bytes (read those with `medius_device_query_rewrite_entry`).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MediusRewriteEntry {
    /// One of `MEDIUS_REWRITE_CLASS_*`. A byte, not `MediusRewriteClass`; C++ needs a cast to assign it to one.
    pub class: u8,
    /// Address within the class.
    pub id: u16,
    /// A `MEDIUS_DIRECTION_*` value. A byte, not `MediusDirection`; C++ needs a cast to assign it to one.
    pub direction: u8,
    /// One of `MEDIUS_REWRITE_ACTION_*`. A byte, not `MediusRewriteAction`; C++ needs a cast to assign it to one.
    pub action: u8,
    /// `match`/`mask` bytes the rule compares.
    pub match_len: u8,
    /// Write offset for a patching action.
    pub offset: u16,
    /// Payload bytes the rule carries.
    pub payload_len: u16,
    /// Packets matched as the top-ranked rule since install or last overwrite (saturating). A
    /// `MEDIUS_REWRITE_ACTION_PASS` rule counts too.
    pub hits: u16,
}

/// Decoded `RESP(REWRITE)` (§4.17): the rewrite table summary in `entries[0..n]`, in installation
/// order. The box picks the most specific matching rule, whatever its order here.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MediusRewriteTable {
    /// The box refused the last new rule or overwrite for lack of room (all 32 entries in use, or
    /// the 2048-byte payload pool full). The next table change or a clear resets it.
    pub table_full: u8,
    /// Bumps on a table change. A reset, detach, link loss, re-clone or the opt-in going off
    /// returns it to 0.
    pub generation: u8,
    /// Valid entries in `entries`.
    pub n: u16,
    pub entries: [MediusRewriteEntry; MEDIUS_MAX_REWRITE_ENTRIES],
}

/// A descriptor patch, keyed by `(section, cfg, index, offset)`.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MediusPatch {
    /// One of `MEDIUS_PATCH_SECTION_*`. A byte, not `MediusPatchSection`, so the boundary can
    /// validate it; C++ (`enum : uint8_t`) needs a cast to assign it to one.
    pub section: u8,
    /// Configuration index for `MEDIUS_PATCH_SECTION_CONFIG`/`_REPORT`, not `bConfigurationValue`.
    pub cfg: u8,
    /// Interface or string index, for `MEDIUS_PATCH_SECTION_REPORT`/`_STRING`.
    pub index: u8,
    /// Byte offset in the descriptor where the overwrite starts.
    pub offset: u16,
    /// Valid bytes in `bytes`; 0 removes the patch at this key.
    pub len: u16,
    pub bytes: [u8; MEDIUS_MAX_DEV_PAYLOAD],
}

/// One decoded `RESP(PATCHES)` row (§4.17): a stored patch's key and length, without its bytes
/// (read those with `medius_device_query_patch_entry`).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MediusPatchEntry {
    /// One of `MEDIUS_PATCH_SECTION_*`. A byte, not `MediusPatchSection`; C++ needs a cast to assign it to one.
    pub section: u8,
    /// Configuration index.
    pub cfg: u8,
    /// Interface or string index.
    pub index: u8,
    /// Byte offset in the descriptor.
    pub offset: u16,
    /// Bytes the patch overwrites.
    pub len: u16,
}

/// Decoded `RESP(PATCHES)` (§4.17): the stored patch set in `entries[0..n]` plus its apply state.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MediusPatchSet {
    /// The clone serves a non-empty patched set: the one it was presented with. A later store
    /// leaves it alone until the next presentation.
    pub applied: u8,
    /// The stored set differs from the served one in patches, bytes or order: not applied yet,
    /// changed or emptied since, refused, or held back with the opt-in off.
    pub pending: u8,
    /// The stored set failed a check at the last presentation and is unchanged since, so the clone
    /// serves the descriptors unpatched. The failed check is a clone check, or a consistency check
    /// the unpatched descriptors pass (a descriptor's length or type fields, `bcdUSB` >=0x0201 with
    /// no BOS, a HID `wDescriptorLength`, an interrupt-IN `wMaxPacketSize` smaller than the
    /// report).
    pub refused: u8,
    /// The box refused the last new patch or overwrite for lack of room (16 entries in use, or the
    /// 1024-byte pool full). The next set change or a clear resets it.
    pub table_full: u8,
    /// Valid entries in `entries`.
    pub n: u16,
    pub entries: [MediusPatchEntry; MEDIUS_MAX_PATCH_ENTRIES],
}

// Transforms (§3.15): one control the clone declares given to another, on the semantic path. Not gated on
// the imperfect-clone opt-in.

/// What a `MediusTransform` does, as its `op` byte.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediusTransformOp {
    /// The destination gets the source, and the source reads as untouched.
    Remap = 0,
    /// Two controls exchanged: two remaps, one each way.
    Swap = 1,
    /// The destination gets the source, and the source stays.
    Copy = 2,
}

// `op` crosses as a `u8` the crate's `TransformOp` decodes: a mismatch is a wrong transform on the
// wire, not a type error.
const _: () = {
    assert!(MediusTransformOp::Remap as u8 == medius::TransformOp::Remap.as_u8());
    assert!(MediusTransformOp::Swap as u8 == medius::TransformOp::Swap.as_u8());
    assert!(MediusTransformOp::Copy as u8 == medius::TransformOp::Copy.as_u8());
};

/// One transform: an `op`, the `source` control it reads and the `dest` control it writes. Build with the
/// `medius_transform_*` helpers, which set the pair's default `amount`.
///
/// What it does depends on the kind of control at each end. A switch is down or up: a button, key, media
/// usage, finger or keyboard light. Motion is a mouse axis. A value is any other `MediusLockTargetKind`, by
/// the number given there.
///
/// | Source | To a switch | To a value | To motion |
/// |---|---|---|---|
/// | Switch | down while the source is | `amount` while down | `amount` counts a second while down |
/// | Value | down while past `level` | source x factor | source x factor, in counts a second |
/// | Motion | one press for each `level` counts | counts a second x factor | source x factor |
///
/// A swap runs both ways. `level` is for the way that ends at a switch, and `amount` for the way that ends at
/// a value or motion. Between a value and motion, the way back takes the factor's inverse; between two values
/// or two mouse axes, both ways take the factor.
///
/// A trigger effect keeps the game's zones and type at the strength given, or is feedback over the whole pull
/// where the game set none. A colour light keeps the game's colour at the brightness given, or is white where
/// the game's is black. Nothing sets the audio a haptic plays, so one is only the source of a remap
/// or copy.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MediusTransform {
    /// One of `MEDIUS_TRANSFORM_OP_*`. A byte, not `MediusTransformOp`, so the boundary can
    /// validate it; C++ (`enum : uint8_t`) needs a cast to assign it to one.
    pub op: u8,
    /// The control read.
    pub source: MediusLockTarget,
    /// The control written.
    pub dest: MediusLockTarget,
    /// Level a value is past, or the counts for each press, with a sign; 0 where no way ends at a switch from
    /// a number.
    pub level: i32,
    /// What a switch gives, or a factor in 65536ths; 0 where every way ends at a switch.
    pub amount: i32,
}

/// Decoded `RESP(TRANSFORMS)` (§4.18): the transform table in `entries[0..n]`, each in the shape
/// `medius_device_transform` takes. Each reads the native value, and what several give one control adds
/// up, so their order doesn't matter.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MediusTransforms {
    /// The box refused an entry because its table was full; removing any entry clears this.
    pub table_full: u8,
    /// Valid entries in `entries`.
    pub n: u16,
    pub entries: [MediusTransform; MEDIUS_MAX_TRANSFORM_ENTRIES],
}

/// Emit pacing mode, the rate in effect, and the rate the clone advertises.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MediusEmitPaceStatus {
    pub mode: MediusEmitMode,
    pub fixed_hz: u16,
    pub resolved_hz: u16,
    /// Requested forced poll rate, in Hz; 0 keeps the native interval.
    pub force_hz: u16,
    /// What the clone's input endpoints advertise now, in Hz; 0 = no clone.
    pub advertised_hz: u16,
    /// 1 when the served descriptor carries a forced interval.
    pub force_active: u8,
}

/// Render mode, whether native motion is rendered, and whether the real device's profile is
/// learned.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MediusRenderStatus {
    pub mode: MediusRenderMode,
    /// 1 when the model renders native motion, 0 when it is relayed.
    pub full: u8,
    /// 1 once the box has learned the real device's profile; nothing renders before that.
    pub ready: u8,
}

/// Injection spread: percent of the host's command interval, and the span the box releases across.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MediusSpreadStatus {
    /// Percent of the learned command interval. 0 is off; >100 overlaps.
    pub percent: u16,
    /// Release span in microseconds. 0 while `percent` is 0, until the box learns the host's
    /// command period, and until the two chips agree which one holds the motion. While 0, the whole
    /// delta is emitted on the next report.
    pub span_us: u32,
}

/// Box-side clip lifecycle state (`medius_clip_query_status`).
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediusClipState {
    /// No clip playing: empty, or a loaded clip at its start.
    Idle = 0,
    /// Draining the ring, one entry per native frame.
    Playing = 1,
    /// Halted mid-clip; cursor and held usages kept.
    Paused = 2,
    /// An append was dropped or the ring overflowed; recover with `medius_clip_clear`.
    Faulted = 3,
}

/// Box-side clip ring and playback counters (the `RESP(CLIP)` runtime view).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MediusClipStatus {
    /// A `MEDIUS_CLIP_STATE_*` value.
    pub state: u8,
    pub free: u32,
    /// Retained clip size in bytes (streaming: undrained bytes).
    pub total: u32,
    /// Bytes played from the clip start (retained progress; ~0 while streaming).
    pub played: u32,
    pub ticks: u32,
    pub underruns: u16,
    pub overruns: u16,
    pub seq_gaps: u16,
    /// Clip transfers the real device completed.
    pub xfers: u16,
    /// Clip transfers that ended otherwise: refused, no reply, no room in the box's queue, or
    /// dropped behind one the real device did not reply to.
    pub xfer_errs: u16,
    /// Raw reports and transfers discarded with the imperfect-clone opt-in off.
    pub gated: u16,
    pub held_n: u16,
    pub held: [MediusUsage; MEDIUS_MAX_USAGES],
}

/// Most triggers in a `MediusClipTriggers` (firmware `CLIP_TRIG_MAX`).
pub const MEDIUS_CLIP_TRIG_MAX: usize = 32;
/// Most packet triggers in a `MediusClipSettings` (firmware `CLIP_PKT_TRIG_MAX`).
pub const MEDIUS_CLIP_PKT_TRIG_MAX: usize = 8;
/// Match bytes the box holds across all clip packet triggers (firmware `CLIP_PKT_MATCH_POOL`).
pub const MEDIUS_CLIP_PKT_MATCH_POOL: usize = 112;
/// Most `match`/`mask` bytes one clip packet trigger compares (firmware `PKT_MATCH_MAX`).
pub const MEDIUS_MAX_PKT_MATCH: usize = 16;
/// Most edges per `MediusClipFrame` (firmware `CLIP_EDGES_MAX`).
pub const MEDIUS_CLIP_EDGES_MAX: usize = 8;
/// Most raw reports per `MediusClipFrame` (firmware `CLIP_RAW_MAX`).
pub const MEDIUS_CLIP_RAW_MAX: usize = 8;
/// Most controller moves per `MediusClipFrame` (firmware `CLIP_MOVES_MAX`).
pub const MEDIUS_CLIP_MOVES_MAX: usize = 16;
/// Most outputs per `MediusClipFrame` (firmware `CLIP_OUTS_MAX`).
pub const MEDIUS_CLIP_OUTPUTS_MAX: usize = 16;
/// Most bytes a `MediusClipFrame` encodes to: one `CLIP_APPEND` payload.
pub const MEDIUS_CLIP_ENTRY_MAX: usize = 512;

const _: () = {
    assert!(MEDIUS_CLIP_EDGES_MAX == medius::CLIP_EDGES_MAX);
    assert!(MEDIUS_CLIP_RAW_MAX == medius::CLIP_RAW_MAX);
    assert!(MEDIUS_CLIP_MOVES_MAX == medius::CLIP_MOVES_MAX);
    assert!(MEDIUS_CLIP_OUTPUTS_MAX == medius::CLIP_OUTPUTS_MAX);
    assert!(MEDIUS_CLIP_TRIG_MAX == medius::CLIP_TRIG_MAX);
    assert!(MEDIUS_CLIP_ENTRY_MAX == medius::CLIP_ENTRY_MAX);
    assert!(MEDIUS_CLIP_PKT_TRIG_MAX == medius::CLIP_PKT_TRIG_MAX);
    assert!(MEDIUS_CLIP_PKT_MATCH_POOL == medius::CLIP_PKT_MATCH_POOL);
    assert!(MEDIUS_MAX_PKT_MATCH == medius::PKT_MATCH_MAX);
};

/// One clip packet trigger, keyed by `(class, id, direction, match, mask)`. A traffic packet whose
/// head matches under the mask drives `action` on the box's next tick, with no host round trip. The
/// other trigger kind is `MediusClipTrigger`.
///
/// `match_bytes[0..match_len]` and `mask[0..mask_len]` are one length. A packet matches when
/// `head[i] & mask[i] == match_bytes[i]` for every match byte; an empty match takes every packet on
/// the address. For `MEDIUS_CATCH_CLASS_CONTROL` the head is the 8 setup bytes, then the first 8
/// bytes of OUT data. A `MEDIUS_CATCH_CLASS_EMIT` trigger matches the clip's frames as well as
/// native and injected ones, but not the clip's raw reports.
///
/// `medius_clip_bind_packet` and the box refuse a trigger no packet can match: a match bit outside
/// its mask (packet bytes are masked before the compare), or a direction the class never carries.
/// `HID_IN` and `EMIT` flow `POSITIVE` (IN), `HID_OUT` flows `NEGATIVE` (OUT), the vendor classes
/// and `CONTROL` carry either, and every class takes `MEDIUS_DIRECTION_BOTH`.
///
/// The box checks triggers against the packet as it arrived, ahead of the rewrite table and
/// independently of it: one packet can fire a trigger and have a rewrite rule act on it. Of the
/// triggers a packet matches, only the most specific acts: an exact `id` over
/// `MEDIUS_CATCH_ID_ANY`, more masked bits over fewer, `POSITIVE` or `NEGATIVE` over
/// `MEDIUS_DIRECTION_BOTH`, then the earlier-bound trigger.
///
/// `medius_clip_query_config` reads back this shape, so a read trigger replays as a bind.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MediusClipPacketTrigger {
    /// Traffic surface: `MEDIUS_CATCH_CLASS_HID_IN`, `_HID_OUT`, `_VENDOR_INTERRUPT`,
    /// `_VENDOR_BULK`, `_CONTROL` or `_EMIT`.
    pub class: u8,
    /// Address within the class: interface number for `HID_IN`, endpoint number for the rest, or
    /// `MEDIUS_CATCH_ID_ANY`.
    pub id: u16,
    /// A `MEDIUS_DIRECTION_*` value: `BOTH`, or whichever of `POSITIVE` (IN) and `NEGATIVE` (OUT)
    /// the class carries.
    pub direction: u8,
    /// A `MEDIUS_CLIP_ACTION_*` value.
    pub action: u8,
    /// Drop each packet the trigger matches as the top-ranked trigger, ahead of the rewrite table.
    /// Dropping makes the clone imperfect, so the box holds a consuming trigger only under
    /// `medius_device_allow_imperfect_clones`, on any class but `CONTROL`.
    pub consume: u8,
    /// Drive `action` on the first of a run of matching packets, so a device repeating a held state
    /// every poll fires once per hold; 0 drives it on each packet. A run needs one stream: a class
    /// other than `CONTROL`, a concrete `id`, and `POSITIVE` or `NEGATIVE`.
    pub once_per_run: u8,
    /// With `once_per_run`, how many leading match bytes select the run's stream within the address
    /// (a report ID); 0 without. The rest are the condition. So `selector_len` is below
    /// `match_len`, and the mask past it has >=1 bit set: a condition every packet of the stream
    /// meets would make a run that never ends.
    pub selector_len: u8,
    /// Valid bytes in `match_bytes` (must equal `mask_len`).
    pub match_len: u16,
    /// Valid bytes in `mask` (must equal `match_len`).
    pub mask_len: u16,
    /// Every set bit of `match_bytes[0..match_len]` is set in `mask`; both are sent as given.
    pub match_bytes: [u8; MEDIUS_MAX_PKT_MATCH],
    pub mask: [u8; MEDIUS_MAX_PKT_MATCH],
    /// Packets matched as the top-ranked trigger since bind or overwrite (saturating). A
    /// `once_per_run` trigger counts every packet of a run. Filled by `medius_clip_query_config`,
    /// read by `medius_mock_set_clip_settings`, not sent by `medius_clip_bind_packet`.
    pub hits: u16,
}

/// Clip configuration from `RESP(CLIP)`: autolock scope, loop/retain scalars and packet triggers.
/// `medius_device_query_clip_triggers` reads the other trigger kind.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct MediusClipSettings {
    /// Autolock scope, a bit `1 << MEDIUS_BLANKET_*` a group (`medius_clip_set_autolock`).
    pub autolock_bits: u16,
    pub loop_: u8,
    pub retain: u8,
    pub finalized: u8,
    /// Whether clip motion rides native reports (`medius_clip_set_ride`). 0 (the default) emits it
    /// at once.
    pub ride: u8,
    /// Packet triggers in box order, each with its `hits`.
    pub packet_triggers: [MediusClipPacketTrigger; MEDIUS_CLIP_PKT_TRIG_MAX],
    /// Valid entries in `packet_triggers`.
    pub packet_n: u8,
}

/// Host-side always-on counters.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MediusCountersSnapshot {
    pub frames_tx: u64,
    pub frames_rx: u64,
    pub crc_drops: u64,
    pub reconnects: u64,
    /// Device-chip restarts the library recovered from by re-sending its held state.
    pub restarts: u64,
}

/// A discovered medius serial port. `path` is NUL-terminated.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MediusPortInfo {
    pub path: [c_char; MEDIUS_MAX_PATH],
    pub vid: u16,
    pub pid: u16,
    /// Control adapter serial, NUL-terminated; empty with `has_serial == 0` if the adapter has
    /// none.
    pub serial: [c_char; MEDIUS_MAX_SERIAL],
    pub has_serial: u8,
}

/// One discovered box: control port, firmware version (with the box MAC), and cloned device.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MediusBoxInfo {
    pub port: MediusPortInfo,
    pub version: MediusVersion,
    /// Zeroed when `has_device` is 0.
    pub device: MediusDeviceInfo,
    /// 0 for a box on another control protocol (`version.proto_ver`); opening it returns
    /// `MEDIUS_STATUS_ERR_BAD_PROTO_VER`.
    pub has_device: u8,
}

/// One relative-axis catch event: native motion at the merge point, before lock suppression or
/// injection.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MediusMotionEvent {
    /// Relative X this report (right positive).
    pub dx: i16,
    /// Relative Y this report (down positive).
    pub dy: i16,
    /// Wheel delta this report (up positive).
    pub dz: i16,
    /// AC Pan (horizontal-scroll) delta this report (right positive).
    pub pan: i16,
}

/// One held-usage snapshot: every held usage of one class that the stream watches, in `usages[0..n]`. Any
/// change in the class gives one, so a list can repeat.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MediusUsageEvent {
    /// The snapshot's class, a `MEDIUS_CLASS_*` value; set even when `n == 0` (the snapshot for the
    /// release of the last held usage).
    pub class: u8,
    /// A `MEDIUS_DIRECTION_*` value: the edge that produced this snapshot, or `MEDIUS_DIRECTION_BOTH` for
    /// what is held as the stream starts.
    pub direction: u8,
    pub n: u16,
    pub usages: [MediusUsage; MEDIUS_MAX_USAGES],
}

/// One byte-oriented catch event: HID reports, vendor endpoints, control transactions, clone emits,
/// bus lifecycle, or a clip's control transfers. `bytes[0..len]` is what `capture` kept of the
/// packet.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MediusTrafficEvent {
    /// One of `MEDIUS_CATCH_CLASS_*`.
    pub class: MediusCatchClass,
    /// Endpoint address, interface number, or endpoint number, per the class.
    pub id: u16,
    /// A `MEDIUS_DIRECTION_*` value: `MEDIUS_DIRECTION_POSITIVE` is IN, `_NEGATIVE` is OUT.
    pub direction: u8,
    /// Class-specific; read it with `medius_traffic_event_control_status`, `..._rule_acted`,
    /// `..._bus_event`, `..._transfer_status`, `..._zlp` or `..._bulk_end_of_transfer`.
    pub flags: u8,
    /// The packet's length before `capture` truncated it.
    pub true_len: u16,
    /// Valid bytes in `bytes`.
    pub len: u16,
    pub bytes: [u8; MEDIUS_MAX_TRAFFIC_BYTES],
}

/// The handshake the game PC received for a control transaction.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediusControlStatus {
    /// The transaction completed.
    Ok = 0,
    /// The real device STALLed, or a `MEDIUS_REWRITE_ACTION_STALL` rule refused the request.
    Stalled = 1,
    /// NAKed until the PC gave up.
    Naked = 2,
    /// A handshake value this build does not know; `MediusTrafficEvent::flags` bits 0-1 hold it.
    Other = 3,
}

/// What a `MEDIUS_CATCH_CLASS_BUS` event describes.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediusBusEventKind {
    Reset = 0,
    /// The host suspended the bus; the box suspends the real device with it.
    Suspend = 1,
    /// The host resumed the bus, and the box resumes the real device with it. Also follows a remote
    /// wakeup the box signals, for an injection or one from the real device.
    Resume = 2,
    /// `SET_CONFIGURATION` selected `configuration`.
    Configured = 3,
    Deconfigured = 4,
    /// `SET_INTERFACE` selected `alt` on `interface`.
    SetInterface = 5,
    DeviceAttached = 6,
    DeviceDetached = 7,
    CloneUp = 8,
    CloneDown = 9,
}

/// A decoded bus lifecycle event; payload fields are 0 for kinds that carry none.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MediusBusEvent {
    pub kind: MediusBusEventKind,
    pub configuration: u8,
    pub interface: u8,
    pub alt: u8,
}

/// A controller's sticks and triggers. Carries all six; an axis the controller lacks reads 0.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MediusPadAxisEvent {
    /// Left stick X (right positive).
    pub left_x: i16,
    /// Left stick Y (down positive).
    pub left_y: i16,
    /// Right stick X (right positive).
    pub right_x: i16,
    /// Right stick Y (down positive).
    pub right_y: i16,
    /// Left trigger (0 at rest, 65535 fully pulled).
    pub left_trigger: u16,
    /// Right trigger (0 at rest, 65535 fully pulled).
    pub right_trigger: u16,
}

/// A controller's gyro, in thousandths of a degree a second, and accelerometer, in millionths of g.
/// Carries all six; an axis the controller lacks reads 0.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MediusPadMotionEvent {
    pub gyro_x: i32,
    pub gyro_y: i32,
    pub gyro_z: i32,
    pub accel_x: i32,
    pub accel_y: i32,
    pub accel_z: i32,
}

/// A finger's contact and position on a controller's touchpad.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MediusPadTouchEvent {
    /// A `MEDIUS_PAD_TOUCH_*` value.
    pub finger: u8,
    /// 1 when the finger is on the touchpad.
    pub down: u8,
    /// 0 at the left edge, 65535 at the right. The last position once the finger lifts, as `y` is.
    pub x: u16,
    /// 0 at the top edge, 65535 at the bottom.
    pub y: u16,
}

/// Bytes of a trigger effect as the game wrote it (`MediusPadEffect::raw`).
pub const MEDIUS_PAD_EFFECT_BYTES: usize = 11;

/// A trigger effect the game set. A zone is a tenth of the trigger's travel, 0 to 9 from rest.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MediusPadEffect {
    /// A `MEDIUS_PAD_EFFECT_KIND_*` value.
    pub kind: u8,
    /// First zone of the effect.
    pub start: u8,
    /// Last zone of the effect.
    pub end: u8,
    /// 1 to 8, the strongest zone's; 0 when the kind has none.
    pub strength: u8,
    /// Vibration frequency in Hz; 0 for any other kind.
    pub hz: u8,
    /// A mode byte and ten parameters.
    pub raw: [u8; MEDIUS_PAD_EFFECT_BYTES],
}

/// An output as the game set it on a controller, before a lock, a transform or `medius_device_output`
/// changes it. A field `output` doesn't use reads 0.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MediusPadOutputEvent {
    /// A `MEDIUS_PAD_OUTPUT_*` value.
    pub output: u8,
    /// A motor's level (0 to 65535), a haptic's loudest sample since the event before (0 to
    /// 32768), the player lights (one bit a light), the mute light (0 off, 1 on, 2 pulsing), or the
    /// guide light's brightness.
    pub level: u16,
    /// How long a motor's level lasts, or `MEDIUS_PAD_DURATION_NONE`.
    pub duration_ms: u16,
    /// Red, for `MEDIUS_PAD_OUTPUT_LIGHT_COLOUR`.
    pub r: u8,
    /// Green, for `MEDIUS_PAD_OUTPUT_LIGHT_COLOUR`.
    pub g: u8,
    /// Blue, for `MEDIUS_PAD_OUTPUT_LIGHT_COLOUR`.
    pub b: u8,
    /// The effect in force, for `MEDIUS_PAD_OUTPUT_EFFECT_LEFT` and `_RIGHT`.
    pub effect: MediusPadEffect,
}

/// The populated arm of a [`MediusCatchEvent`]; read the field matching the event's `kind`.
#[repr(C)]
#[derive(Clone, Copy)]
pub union MediusCatchEventData {
    pub motion: MediusMotionEvent,
    pub usages: MediusUsageEvent,
    pub traffic: MediusTrafficEvent,
    pub pad_axes: MediusPadAxisEvent,
    pub pad_motion: MediusPadMotionEvent,
    pub pad_touch: MediusPadTouchEvent,
    pub pad_output: MediusPadOutputEvent,
}

/// One catch-stream event. Read the arm of `data` that `kind` names.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MediusCatchEvent {
    pub kind: MediusCatchEventKind,
    /// Stamp in the `clock` chip's microseconds. That box-local clock is unrelated to this
    /// machine's, so compare only within one domain. It wraps every ~71.6 minutes and restarts at 0
    /// when that chip reboots. A value below the previous one is a wrap, reboot or domain change,
    /// and the delta is meaningless.
    pub ts_us: u32,
    /// Which chip's clock stamped `ts_us`.
    pub clock: MediusClockDomain,
    pub data: MediusCatchEventData,
}

/// Which arm of a [`MediusInputEvent`] is populated.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediusInputKind {
    /// A momentary usage went down; read `usage`.
    Press = 0,
    /// A momentary usage came up; read `usage`.
    Release = 1,
    /// A relative-motion report; read `dx`/`dy`/`dz`/`pan`.
    Motion = 2,
    /// A controller's sticks and triggers, after one of them changed; read `pad_axes`.
    PadAxes = 3,
    /// A controller's gyro and accelerometer; read `pad_motion`.
    PadMotion = 4,
    /// A finger's contact or position on a controller's touchpad; read `pad_touch`.
    PadTouch = 5,
}

/// One decoded input event: a press or release edge, a motion report, or a controller's values.
/// `medius_device_input_events` diffs the box's held-usage snapshots into these.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MediusInputEvent {
    pub kind: MediusInputKind,
    /// When the report arrived, or the box sent the starting state, in the `clock` chip's microseconds.
    pub ts_us: u32,
    /// `MEDIUS_CLOCK_DOMAIN_HOST_CHIP`, or `MEDIUS_CLOCK_DOMAIN_DEVICE_CHIP` for what a starting state yields
    /// and the releases on a bus reset or a configuration switch.
    pub clock: MediusClockDomain,
    /// The usage this is an edge on; unset unless `kind` is `MEDIUS_INPUT_KIND_PRESS` or `_RELEASE`.
    pub usage: MediusUsage,
    /// Relative X this report (right positive); 0 unless `kind` is `MEDIUS_INPUT_KIND_MOTION`.
    pub dx: i16,
    /// Relative Y this report (down positive); 0 unless `kind` is `MEDIUS_INPUT_KIND_MOTION`.
    pub dy: i16,
    /// Wheel delta this report (up positive); 0 unless `kind` is `MEDIUS_INPUT_KIND_MOTION`.
    pub dz: i16,
    /// AC Pan delta this report (right positive); 0 unless `kind` is `MEDIUS_INPUT_KIND_MOTION`.
    pub pan: i16,
    /// All-zero unless `kind` is `MEDIUS_INPUT_KIND_PAD_AXES`.
    pub pad_axes: MediusPadAxisEvent,
    /// All-zero unless `kind` is `MEDIUS_INPUT_KIND_PAD_MOTION`.
    pub pad_motion: MediusPadMotionEvent,
    /// All-zero unless `kind` is `MEDIUS_INPUT_KIND_PAD_TOUCH`.
    pub pad_touch: MediusPadTouchEvent,
}

/// One event placed on this machine's clock by a `MediusTimeline`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MediusStamped {
    /// When the event happened, on the monotonic clock the caller passes as `now_ns`.
    pub host_ns: u64,
    /// The event's box stamp, unwrapped past the 32-bit rollover.
    pub box_us: u64,
    /// How much later than the measured floor this event reached the caller. Jitter, not latency.
    pub excess_ns: u64,
}

/// One device log line. `text` is NUL-terminated.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MediusLogLine {
    pub level: MediusLogLevel,
    pub text: [c_char; MEDIUS_MAX_LOG_TEXT],
}
