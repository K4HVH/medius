//! The catch event frames, decoded; a controller's values are in `pad_event`.

use crate::protocol::opcode::{
    CATCH_CTRL_MASK, CATCH_CTRL_NAK, CATCH_CTRL_OK, CATCH_CTRL_STALL, CATCH_F_RULE, CATCH_F_ZLP,
};
use crate::types::{
    Axis, CatchClass, Class, ClockDomain, Direction, PadAxisEvent, PadMotionEvent, PadOutputEvent,
    PadTouchEvent, TransferStatus, Usage,
};

/// Catch event frame header width: `ts_us` (u32) then the clock domain.
pub(crate) const EVENT_HDR: usize = 5;

/// Relative-axis catch event, a `MOTION_EVENT` frame (§4.10).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MotionEvent {
    /// When the real device's report arrived, in that chip's microseconds.
    pub ts_us: u32,
    /// Always [`ClockDomain::HostChip`]: this event only exists for a report the real device sent.
    pub clock: ClockDomain,
    /// Relative X this report (right positive).
    pub dx: i16,
    /// Relative Y this report (down positive).
    pub dy: i16,
    /// Wheel delta this report (up positive).
    pub dz: i16,
    /// AC Pan (horizontal-scroll) delta this report (right positive).
    pub pan: i16,
}

impl MotionEvent {
    /// Decode a `MOTION_EVENT` payload (§4.10): `[ts u32][clk u8][dx i16][dy i16][dz i16][dpan i16]`.
    pub(crate) fn from_payload(p: &[u8]) -> Option<MotionEvent> {
        if p.len() < EVENT_HDR + 8 {
            return None;
        }
        Some(MotionEvent {
            ts_us: u32::from_le_bytes([p[0], p[1], p[2], p[3]]),
            clock: ClockDomain::from_u8(p[4]),
            dx: i16::from_le_bytes([p[5], p[6]]),
            dy: i16::from_le_bytes([p[7], p[8]]),
            dz: i16::from_le_bytes([p[9], p[10]]),
            pan: i16::from_le_bytes([p[11], p[12]]),
        })
    }

    /// Every axis and delta this report carries, moved or not.
    pub fn all_axes(&self) -> [(Axis, i16); 4] {
        [
            (Axis::X, self.dx),
            (Axis::Y, self.dy),
            (Axis::Wheel, self.dz),
            (Axis::Pan, self.pan),
        ]
    }

    /// Axes this report moved, with their deltas. Empty for a report that moved nothing, which the
    /// box never emits but a mock can.
    pub fn axes(&self) -> impl Iterator<Item = (Axis, i16)> + use<> {
        self.all_axes().into_iter().filter(|(_, d)| *d != 0)
    }
}

/// Held-usage snapshot catch event, a `USAGE_EVENT` frame (§4.10).
///
/// Lists every held usage of the class that the stream watches, so the release of usage U is the snapshot
/// without U.
///
/// Any change in the class gives one: a stream watching one key gets its list again, unchanged, when
/// another key goes down. [`Device::input_events`](crate::Device::input_events) yields press and release
/// edges instead.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct UsageSnapshot {
    /// When the real device's report arrived, the PC wrote a keyboard's lights, or the box sent the
    /// starting state, in the stamping chip's microseconds.
    pub ts_us: u32,
    /// [`ClockDomain::HostChip`], or [`ClockDomain::DeviceChip`] for a keyboard's lights, a starting state
    /// and a class emptied by a bus reset or a configuration switch.
    pub clock: ClockDomain,
    /// Snapshot class.
    pub class: Class,
    /// Edge that produced this snapshot: the subscribed set grew ([`Direction::PRESS`]) or shrank
    /// ([`Direction::RELEASE`]). [`Direction::Both`] is the state at the start of a subscription, which
    /// isn't an edge.
    pub direction: Direction,
    /// Held usages, all of `class`.
    pub usages: Vec<Usage>,
}

impl UsageSnapshot {
    pub(crate) fn from_payload(p: &[u8]) -> Option<UsageSnapshot> {
        if p.len() < EVENT_HDR + 2 {
            return None;
        }
        Some(UsageSnapshot {
            ts_us: u32::from_le_bytes([p[0], p[1], p[2], p[3]]),
            clock: ClockDomain::from_u8(p[4]),
            class: Class::from_u8(p[5])?,
            direction: Direction::from_u8(p[6])?,
            usages: Usage::decode_list(&p[EVENT_HDR + 2..])?,
        })
    }

    /// Whether `usage` is held in this snapshot.
    pub fn is_held(&self, usage: impl Into<Usage>) -> bool {
        let u = usage.into();
        self.usages.contains(&u)
    }
}

/// [`CatchClass::Bus`] event kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BusEvent {
    /// USB bus reset.
    Reset,
    /// The host suspended the bus; the box suspends the real device with it.
    Suspend,
    /// The host resumed the bus, and the box resumes the real device with it. Also follows a remote
    /// wakeup the box signals, for an injection or one from the real device.
    Resume,
    /// `SET_CONFIGURATION` selected this configuration index.
    Configured(u8),
    /// The clone left the configured state.
    Deconfigured,
    /// `SET_INTERFACE` selected this alternate setting on this interface.
    SetInterface { interface: u8, alt: u8 },
    /// Real device attached on the host chip.
    DeviceAttached,
    /// The real device detached.
    DeviceDetached,
    /// The clone started.
    CloneUp,
    /// The clone stopped.
    CloneDown,
}

impl BusEvent {
    /// The event without its fields.
    pub fn kind(self) -> BusEventKind {
        match self {
            BusEvent::Reset => BusEventKind::Reset,
            BusEvent::Suspend => BusEventKind::Suspend,
            BusEvent::Resume => BusEventKind::Resume,
            BusEvent::Configured(_) => BusEventKind::Configured,
            BusEvent::Deconfigured => BusEventKind::Deconfigured,
            BusEvent::SetInterface { .. } => BusEventKind::SetInterface,
            BusEvent::DeviceAttached => BusEventKind::DeviceAttached,
            BusEvent::DeviceDetached => BusEventKind::DeviceDetached,
            BusEvent::CloneUp => BusEventKind::CloneUp,
            BusEvent::CloneDown => BusEventKind::CloneDown,
        }
    }
}

/// [`BusEvent`] without its fields: what a [`ClipTrigger`](crate::ClipTrigger) names.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum BusEventKind {
    Reset = 0,
    Suspend = 1,
    Resume = 2,
    Configured = 3,
    Deconfigured = 4,
    SetInterface = 5,
    DeviceAttached = 6,
    DeviceDetached = 7,
    CloneUp = 8,
    CloneDown = 9,
}

impl BusEventKind {
    pub(crate) fn from_u8(v: u8) -> Option<BusEventKind> {
        Some(match v {
            0 => BusEventKind::Reset,
            1 => BusEventKind::Suspend,
            2 => BusEventKind::Resume,
            3 => BusEventKind::Configured,
            4 => BusEventKind::Deconfigured,
            5 => BusEventKind::SetInterface,
            6 => BusEventKind::DeviceAttached,
            7 => BusEventKind::DeviceDetached,
            8 => BusEventKind::CloneUp,
            9 => BusEventKind::CloneDown,
            _ => return None,
        })
    }
}

/// Handshake the game PC received for a control transaction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ControlStatus {
    /// Transaction completed.
    Ok,
    /// The real device STALLed, or a [`Stall`](crate::RewriteAction::Stall) rule refused the request.
    Stalled,
    /// NAKed until the PC gave up.
    Naked,
    /// Handshake value unknown to this build.
    Other(u8),
}

/// Byte-oriented catch event, a `TRAFFIC_EVENT` frame (§4.10): everything the box relays besides
/// parsed input.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TrafficEvent {
    /// When the tap fired, in the stamping chip's microseconds.
    pub ts_us: u32,
    /// Which chip's clock stamped it.
    pub clock: ClockDomain,
    /// Event class.
    pub class: CatchClass,
    /// Endpoint or interface number, per the class.
    pub id: u16,
    /// [`Direction::IN`] is device to PC, [`Direction::OUT`] is PC to device.
    pub direction: Direction,
    /// Class-specific; read through [`Self::control_status`], [`Self::rule_acted`],
    /// [`Self::transfer_status`], [`Self::bus_event`], [`Self::zlp`] or
    /// [`Self::bulk_end_of_transfer`].
    pub flags: u8,
    /// Packet length before the subscription's [`Capture`](crate::Capture) truncated it.
    pub true_len: u16,
    /// Packet bytes the subscription's [`Capture`](crate::Capture) kept.
    pub bytes: Vec<u8>,
}

impl TrafficEvent {
    pub(crate) fn from_payload(p: &[u8]) -> Option<TrafficEvent> {
        if p.len() < 12 {
            return None;
        }
        Some(TrafficEvent {
            ts_us: u32::from_le_bytes([p[0], p[1], p[2], p[3]]),
            clock: ClockDomain::from_u8(p[4]),
            class: CatchClass::from_u8(p[5])?,
            id: u16::from_le_bytes([p[6], p[7]]),
            direction: Direction::from_u8(p[8])?,
            flags: p[9],
            true_len: u16::from_le_bytes([p[10], p[11]]),
            bytes: p[12..].to_vec(),
        })
    }

    /// Whether the capture cut this packet short.
    pub fn truncated(&self) -> bool {
        (self.bytes.len() as u16) < self.true_len
    }

    // Classes whose bytes are `[setup 8][data]`.
    fn is_control_shaped(&self) -> bool {
        matches!(self.class, CatchClass::Control | CatchClass::ClipTransfer)
    }

    /// 8-byte setup packet of a [`CatchClass::Control`] or [`CatchClass::ClipTransfer`] event.
    pub fn setup(&self) -> Option<&[u8]> {
        if self.is_control_shaped() && self.bytes.len() >= 8 {
            Some(&self.bytes[..8])
        } else {
            None
        }
    }

    /// Data stage of a control event or reply of a clip transfer; the whole packet otherwise.
    pub fn data(&self) -> &[u8] {
        if !self.is_control_shaped() {
            return &self.bytes;
        }
        if self.bytes.len() >= 8 {
            &self.bytes[8..]
        } else {
            &[]
        }
    }

    /// Handshake the game PC received, for a [`CatchClass::Control`] event.
    pub fn control_status(&self) -> Option<ControlStatus> {
        if self.class != CatchClass::Control {
            return None;
        }
        Some(match self.flags & CATCH_CTRL_MASK {
            CATCH_CTRL_OK => ControlStatus::Ok,
            CATCH_CTRL_STALL => ControlStatus::Stalled,
            CATCH_CTRL_NAK => ControlStatus::Naked,
            v => ControlStatus::Other(v),
        })
    }

    /// Whether a rewrite rule at this event's class changed, dropped, answered or refused the packet.
    /// Carried only by classes a rule acts at; never set by a `Pass` rule or a `Patch` that changed
    /// nothing.
    pub fn rule_acted(&self) -> bool {
        let ruled = matches!(
            self.class,
            CatchClass::HidIn
                | CatchClass::HidOut
                | CatchClass::VendorInterrupt
                | CatchClass::VendorBulk
                | CatchClass::Control
                | CatchClass::Emit
        );
        ruled && self.flags & CATCH_F_RULE != 0
    }

    /// How a [`CatchClass::ClipTransfer`] event's transfer ended.
    pub fn transfer_status(&self) -> Option<TransferStatus> {
        (self.class == CatchClass::ClipTransfer).then(|| TransferStatus::from_u8(self.flags))
    }

    /// Lifecycle event of a [`CatchClass::Bus`] event.
    pub fn bus_event(&self) -> Option<BusEvent> {
        if self.class != CatchClass::Bus {
            return None;
        }
        let a = self.bytes.first().copied().unwrap_or(0);
        let b = self.bytes.get(1).copied().unwrap_or(0);
        Some(match BusEventKind::from_u8(self.flags)? {
            BusEventKind::Reset => BusEvent::Reset,
            BusEventKind::Suspend => BusEvent::Suspend,
            BusEventKind::Resume => BusEvent::Resume,
            BusEventKind::Configured => BusEvent::Configured(a),
            BusEventKind::Deconfigured => BusEvent::Deconfigured,
            BusEventKind::SetInterface => BusEvent::SetInterface {
                interface: a,
                alt: b,
            },
            BusEventKind::DeviceAttached => BusEvent::DeviceAttached,
            BusEventKind::DeviceDetached => BusEvent::DeviceDetached,
            BusEventKind::CloneUp => BusEvent::CloneUp,
            BusEventKind::CloneDown => BusEvent::CloneDown,
        })
    }

    /// Whether a [`CatchClass::VendorBulk`] event carries end-of-transfer.
    pub fn bulk_end_of_transfer(&self) -> bool {
        self.class == CatchClass::VendorBulk && self.flags & 0x01 != 0
    }

    /// Whether the event is, or ends with, a zero-length packet.
    pub fn zlp(&self) -> bool {
        let packets = matches!(
            self.class,
            CatchClass::HidIn
                | CatchClass::HidOut
                | CatchClass::VendorInterrupt
                | CatchClass::VendorBulk
                | CatchClass::Emit
        );
        packets && self.flags & CATCH_F_ZLP != 0
    }
}

/// Catch stream event.
///
/// Every variant carries `ts_us` and the stamping [`ClockDomain`]; both clocks are box-local and
/// wrap every ~71.6 minutes. [`Timeline`](crate::Timeline) turns a stamp into an
/// [`Instant`](std::time::Instant).
///
/// A stream starts with the box's state (the starting state): a snapshot for each class it watches, with
/// [`Direction::Both`], and the current sticks, triggers, fingers and outputs it watches, whatever direction
/// its filters name. A haptic gives nothing, and neither does an output the game hasn't set. For a class another stream already
/// watches, the state is the class's last event, with that event's stamp. After a reconnect or a session
/// release the box sends the state again, since the stream missed what changed meanwhile.
///
/// Idle polls are never reported: a device reporting at every poll interval produces events only when
/// something subscribed changes. The exception is [`PadMotion`](Self::PadMotion), which arrives with every
/// native report that carries motion.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum CatchEvent {
    /// Relative-axis event: cursor, wheel or pan motion.
    Motion(MotionEvent),
    /// Held-usage snapshot for one class (buttons, keys, media, controller buttons, fingers or a keyboard's
    /// lights).
    Usages(UsageSnapshot),
    /// Byte-oriented traffic: HID, vendor endpoints, control transactions, emitted bytes, or bus.
    Traffic(TrafficEvent),
    /// A controller's sticks and triggers.
    PadAxes(PadAxisEvent),
    /// A controller's gyro and accelerometer.
    PadMotion(PadMotionEvent),
    /// A finger on a controller's touchpad: its contact and position.
    PadTouch(PadTouchEvent),
    /// An output the game set on a controller.
    PadOutput(PadOutputEvent),
}

impl CatchEvent {
    /// Stamping chip's microsecond stamp, for any variant.
    pub fn ts_us(&self) -> u32 {
        match self {
            CatchEvent::Motion(m) => m.ts_us,
            CatchEvent::Usages(u) => u.ts_us,
            CatchEvent::Traffic(t) => t.ts_us,
            CatchEvent::PadAxes(p) => p.ts_us,
            CatchEvent::PadMotion(p) => p.ts_us,
            CatchEvent::PadTouch(p) => p.ts_us,
            CatchEvent::PadOutput(p) => p.ts_us,
        }
    }

    /// Chip whose clock stamped it; never subtract stamps from different domains.
    pub fn clock(&self) -> ClockDomain {
        match self {
            CatchEvent::Motion(m) => m.clock,
            CatchEvent::Usages(u) => u.clock,
            CatchEvent::Traffic(t) => t.clock,
            CatchEvent::PadAxes(p) => p.clock,
            CatchEvent::PadMotion(p) => p.clock,
            CatchEvent::PadTouch(p) => p.clock,
            CatchEvent::PadOutput(p) => p.clock,
        }
    }

    /// Event class, for any variant.
    pub fn class(&self) -> CatchClass {
        match self {
            CatchEvent::Motion(_) => CatchClass::Axis,
            CatchEvent::Usages(u) => u.class.into(),
            CatchEvent::Traffic(t) => t.class,
            CatchEvent::PadAxes(_) => CatchClass::PadAxis,
            CatchEvent::PadMotion(_) => CatchClass::PadMotion,
            CatchEvent::PadTouch(_) => CatchClass::PadTouch,
            CatchEvent::PadOutput(_) => CatchClass::PadOutput,
        }
    }

    /// Address within the class, when the event names one.
    ///
    /// `None` for a variant that carries its whole class: a motion report can move four axes at once, a
    /// snapshot is the class's whole held set, and [`PadAxes`](Self::PadAxes) and
    /// [`PadMotion`](Self::PadMotion) carry every axis. See [`MotionEvent::axes`] and
    /// [`UsageSnapshot::usages`].
    pub fn id(&self) -> Option<u16> {
        match self {
            CatchEvent::Motion(_)
            | CatchEvent::Usages(_)
            | CatchEvent::PadAxes(_)
            | CatchEvent::PadMotion(_) => None,
            CatchEvent::Traffic(t) => Some(t.id),
            CatchEvent::PadTouch(p) => Some(p.finger.as_u16()),
            CatchEvent::PadOutput(p) => Some(p.output().as_u16()),
        }
    }

    /// Edge, sign or flow this event arrived on. [`Direction::Both`] for motion, where one report can
    /// move X positive and Y negative; [`MotionEvent::axes`] gives per-axis signs. [`Direction::Both`]
    /// for the four controller variants, which carry values.
    pub fn direction(&self) -> Direction {
        match self {
            CatchEvent::Usages(u) => u.direction,
            CatchEvent::Traffic(t) => t.direction,
            CatchEvent::Motion(_)
            | CatchEvent::PadAxes(_)
            | CatchEvent::PadMotion(_)
            | CatchEvent::PadTouch(_)
            | CatchEvent::PadOutput(_) => Direction::Both,
        }
    }

    /// Captured packet bytes; empty for every variant but [`Traffic`](Self::Traffic), as the rest carry
    /// no packet.
    pub fn bytes(&self) -> &[u8] {
        match self {
            CatchEvent::Traffic(t) => &t.bytes,
            _ => &[],
        }
    }
}
