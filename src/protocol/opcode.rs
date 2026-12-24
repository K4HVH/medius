//! Frame opcodes and wire constants, pinned to `ctrl_proto.h` / `control-protocol.md`.

use core::fmt;

/// Start-of-frame byte; the receiver resyncs by scanning for it (§2).
pub const SOF: u8 = 0xA5;

/// Largest byte payload one control-link frame carries.
pub const MAX_PAYLOAD: usize = 512;

/// Control-protocol version this build speaks, reported in `RESP(VERSION)`.
pub const PROTO_VER: u8 = 12;

/// Oldest control protocol whose update path this build speaks.
pub const MIN_PROTO_VER: u8 = 5;

/// `INJECT` class byte: the momentary-usage field kind.
pub const INJ_BTN: u8 = 0;
pub const INJ_KEY: u8 = 1;
pub const INJ_MEDIA: u8 = 2;
/// Game pad and keyboard light classes (§3.16), one vocabulary across `INJECT`, `OUTPUT`, `LOCK`,
/// `CATCH`, `TRANSFORM` and clips.
pub const CLS_PAD_BTN: u8 = 12;
pub const CLS_PAD_AXIS: u8 = 13;
pub const CLS_PAD_MOTION: u8 = 14;
pub const CLS_PAD_TOUCH: u8 = 15;
pub const CLS_PAD_OUT: u8 = 16;
pub const CLS_KEY_LIGHT: u8 = 17;
/// Highest `KEY_LIGHT` id, an LED usage; the lowest is 1.
pub const KEY_LIGHT_MAX: u16 = 63;
/// `OUTPUT` action byte (§3.17).
pub const OUT_RELEASE: u8 = 0;
pub const OUT_SET: u8 = 1;
/// `MOVE` motion byte: which motion the fields are for (§3.1).
pub const INJ_MOTION_CURSOR: u8 = 0;
pub const INJ_MOTION_WHEEL: u8 = 1;
pub const INJ_MOTION_PAN: u8 = 2;
pub const INJ_MOTION_LEFT_STICK: u8 = 3;
pub const INJ_MOTION_RIGHT_STICK: u8 = 4;
pub const INJ_MOTION_LEFT_TRIGGER: u8 = 5;
pub const INJ_MOTION_RIGHT_TRIGGER: u8 = 6;
pub const INJ_MOTION_GYRO: u8 = 7;
pub const INJ_MOTION_ACCEL: u8 = 8;
pub const INJ_MOTION_FIRST_FINGER: u8 = 9;
pub const INJ_MOTION_SECOND_FINGER: u8 = 10;
/// `MOVE` flags byte: the per-command movement-riding override (§3.1).
pub const MV_F_NOW: u8 = 0x01;
pub const MV_F_FLUSH: u8 = 0x02;
pub const MV_F_DISCARD: u8 = 0x04;

/// `RESET` flag: also erase the persistent store and reboot to defaults. Without it, `RESET`
/// releases the session only.
pub const RST_F_NVS: u8 = 0x01;

pub const Q_VERSION: u8 = 0;
pub const Q_HEALTH: u8 = 1;
/// Cloned device identity: vid/pid/bcd + serial/bos flags + primary kind + product (§4.3).
pub const Q_DEVICE_INFO: u8 = 2;
/// Cloned device capabilities (mouse, keyboard, per-class change_driven, game pad) (§4.4).
pub const Q_CAPS: u8 = 3;
/// Live native report rate + clone poll period + confidence (§4.5).
pub const Q_RATE: u8 = 4;
/// Delivery/telemetry counters (§4.6).
pub const Q_STATS: u8 = 5;
/// Active locks (§4.8, v1.5.0).
pub const Q_LOCKS: u8 = 6;
/// Catch table, drop counts and inter-chip clock (§4.9, v1.6.0).
pub const Q_CATCH: u8 = 7;
// selector 8 retired (was Q_KBD_CAPS; keyboard caps folded into the unified Q_CAPS = 3).
pub const Q_OPTIONS: u8 = 9;

/// `OPTION` id: imperfect-clone opt-in. Set value `[allow u8]`; readback adds `over_capacity`/`clone_imperfect`.
pub const OPT_IMPERFECT: u8 = 0;
/// `OPTION` id: movement riding. Value `[timeout u16 LE ms]`; 0 = off, N = ride window in ms.
pub const OPT_MOVE_RIDE: u8 = 1;
/// `OPTION` id: emit pacing. Value `[mode u8][rate_hz u16 LE][force_hz u16 LE]`; mode 0 learnt /
/// 1 bInterval / 2 fixed.
pub const OPT_EMIT: u8 = 2;
/// `OPTION` id: box name. Value `[name ascii]`, 1..32 printable ASCII (0 bytes restores the
/// default); set-only, read back in `RESP(VERSION)`.
pub const OPT_NAME: u8 = 3;
/// `OPTION` id: bearing. Value `[window u16 LE ms][mode u8]`; the reference for
/// `LOCK_DIR_WITH`/`AGAINST` (§3.12).
pub const OPT_BEARING: u8 = 4;
/// `OPTION` id: render. Value `[mode u8][full u8]`; mode 0 off / 1 stock / 2 de-spiked /
/// 3 unsmoothed.
pub const OPT_RENDER: u8 = 5;
/// `OPTION` id: spread of an injected delta across the host's command interval. Value
/// `[percent u16 LE]`.
pub const OPT_SPREAD: u8 = 6;
/// `OPTION` id: how the box polls the real device. Value `[on u8]`; nonzero = in step with the PC's
/// reads (the default), 0 = every frame without waiting for the PC.
pub const OPT_EXACT_POLL: u8 = 7;
/// `OPTION(BEARING)` mode: each axis reads its sign against its bearing.
pub const BEARING_PER_AXIS: u8 = 0;
/// `OPTION(BEARING)` mode: the native delta is projected onto the injected XY vector; motion across
/// it is unscaled.
pub const BEARING_VECTOR: u8 = 1;

pub const Q_CLIP: u8 = 10;
pub const Q_FIRMWARE: u8 = 11;
pub const Q_REWRITE: u8 = 12;
/// One rewrite rule in full, in `REWRITE`'s shape: `QUERY [Q_REWRITE_ENTRY][index]` (§4.17).
pub const Q_REWRITE_ENTRY: u8 = 13;
pub const Q_PATCHES: u8 = 14;
/// One descriptor patch in full, in `PATCH`'s shape: `QUERY [Q_PATCH_ENTRY][index]` (§4.17).
pub const Q_PATCH_ENTRY: u8 = 15;

/// `UPDATE` sub-ops (§3.13).
pub const OTA_OP_BEGIN: u8 = 0;
pub const OTA_OP_DATA: u8 = 1;
pub const OTA_OP_END: u8 = 2;
pub const OTA_OP_ABORT: u8 = 3;
pub const OTA_OP_ACTIVATE: u8 = 4;
/// Image bytes per `DATA` frame: the frame's 512 minus op, target and a 2-byte chunk index, rounded
/// down to a multiple of four so every flash write on the box is aligned.
pub const OTA_CHUNK: usize = 504;
/// Default `DATA` frames the box accepts before it must acknowledge.
pub const OTA_CREDIT: usize = 16;
/// `UPDATE_RESP` payload length: op, target, status, arg.
pub const UPD_RESP_LEN: usize = 7;
/// `CLIP_CTRL` engine verbs. Ops 0..5 are the shared action space (also a trigger `action` byte).
pub const CLIP_OP_START: u8 = 0;
pub const CLIP_OP_STOP: u8 = 1;
pub const CLIP_OP_PAUSE: u8 = 2;
pub const CLIP_OP_RESUME: u8 = 3;
pub const CLIP_OP_RESTART: u8 = 4;
pub const CLIP_OP_TOGGLE: u8 = 5;
pub const CLIP_OP_CLEAR: u8 = 6;
pub const CLIP_OP_FINALIZE: u8 = 7;
/// `CLIP_SET` scalar setting ids (OPTION-shaped `[id][value]`).
pub const CLIP_SET_AUTOLOCK: u8 = 0;
pub const CLIP_SET_LOOP: u8 = 1;
pub const CLIP_SET_RETAIN: u8 = 2;
pub const CLIP_SET_RIDE: u8 = 3;
/// Most triggers on controls and bus events the box holds (`CLIP_TRIG_MAX`).
pub const CLIP_TRIG_MAX: usize = 32;
/// `RESP(CLIP_TRIGGERS)` bytes per entry: `[class][id u16][edge][action][flags][level i32]`.
pub const CLIP_TRIG_ENTRY: usize = 10;
/// `CLIP_TRIGGER` flags byte bits.
pub const CLIP_TRIG_F_PRESENT: u8 = 0x01;
pub const CLIP_TRIG_F_CONSUME: u8 = 0x02;
/// Motion or packet trigger: the verb runs on the first match of a run.
pub const CLIP_TRIG_F_RUN: u8 = 0x04;
/// Packet triggers the box holds beside the others (`CLIP_PKT_TRIG_MAX`).
pub const CLIP_PKT_TRIG_MAX: usize = 8;
/// Match bytes the box holds across every packet trigger (`CLIP_PKT_MATCH_POOL`); the pool keeps
/// `RESP(CLIP)` within one frame.
pub const CLIP_PKT_MATCH_POOL: usize = 112;
/// `CLIP_TRIGGER` bytes ahead of a packet trigger's match: `[class][id u16][dir][action][flags][slen][mlen]`.
pub const CLIP_PKT_TRIG_HDR: usize = 8;
/// `RESP(CLIP)` bytes ahead of a packet trigger entry's match: the command's eight and `hits u16`.
pub const CLIP_PKT_TRIG_ENTRY: usize = 10;
/// `RESP(CLIP)` config-section flags byte.
pub const CLIP_CFG_F_LOOP: u8 = 0x01;
pub const CLIP_CFG_F_RETAIN: u8 = 0x02;
pub const CLIP_CFG_F_FINALIZED: u8 = 0x04;
pub const CLIP_CFG_F_RIDE: u8 = 0x08;
/// Autolock scope bits (`CLIP_SET(AUTOLOCK)` value): native input classes the clip auto-locks
/// (0 = none).
pub const CLIP_LOCK_AIM: u8 = 0x01;
pub const CLIP_LOCK_WHEEL: u8 = 0x02;
pub const CLIP_LOCK_BUTTONS: u8 = 0x04;
pub const CLIP_LOCK_KEYS: u8 = 0x08;
pub const CLIP_LOCK_MEDIA: u8 = 0x10;
pub const CLIP_LOCK_PAD_BUTTONS: u8 = 0x20;
pub const CLIP_LOCK_PAD_AXES: u8 = 0x40;
/// The pad's motion axes and its fingers.
pub const CLIP_LOCK_PAD_MOTION: u8 = 0x80;
/// Trigger binding class/id wildcards: any class, any usage within a class.
pub const CLIP_COND_ANY_CLASS: u8 = 0xFF;
pub const CLIP_COND_ANY_ID: u16 = 0xFFFF;
/// Clip entry tags/flags (see [`ClipBuilder`](crate::ClipBuilder)).
pub const CLIP_TAG_GAP: u8 = 0x00;
pub const CLIP_F_XY: u8 = 0x01;
pub const CLIP_F_WHEEL: u8 = 0x02;
pub const CLIP_F_EDGES: u8 = 0x04;
pub const CLIP_F_PAN: u8 = 0x08;
pub const CLIP_F_RAW: u8 = 0x10;
pub const CLIP_F_XFER: u8 = 0x20;
pub const CLIP_F_MOVES: u8 = 0x40;
pub const CLIP_F_OUTPUTS: u8 = 0x80;
/// `RESP(CLIP)`: the scalar prefix length, whose last byte is the held-usage count (§4.15).
pub const RESP_CLIP_HDR: usize = 31;

pub const BTN_LEFT: u8 = 0;
pub const BTN_RIGHT: u8 = 1;
pub const BTN_MIDDLE: u8 = 2;
pub const BTN_SIDE1: u8 = 3;
pub const BTN_SIDE2: u8 = 4;
/// Count of *named* buttons; ids past it are numeric and drive up to the clone's declared count.
pub const BTN_COUNT: u8 = 5;
/// Ceiling on injectable/lockable/catchable buttons: the widest devices owned declare 16 in one run;
/// a wider device is capped here. Mirrors the firmware's `MAX_BUTTONS`.
pub const MAX_BUTTONS: u8 = 16;

/// Clear the injected press; the native state applies.
pub const ACT_SOFTREL: u8 = 0;
/// Force the button down regardless of native state.
pub const ACT_PRESS: u8 = 1;
/// Force the button up, masking a hold on the real device.
pub const ACT_FORCEREL: u8 = 2;

/// Inter-chip link to the host chip is up.
pub const H_LINK_UP: u8 = 0x01;
/// A real mouse is attached on the host chip.
pub const H_MOUSE_ATT: u8 = 0x02;
/// The game PC has configured the clone.
pub const H_CLONE_CFG: u8 = 0x04;
/// Injection is active.
pub const H_INJECT_ON: u8 = 0x08;
/// The native-rate estimator window is full, so the `RATE` value is trustworthy (§4.2, v1.4.0).
pub const H_RATE_CONFIDENT: u8 = 0x10;
/// At least one lock is active (§4.2, v1.5.0).
pub const H_LOCK_ON: u8 = 0x20;
/// A catch subscription is active; native input events are streaming (§4.2, v1.6.0).
pub const H_CATCH_ON: u8 = 0x40;
/// A keyboard is attached on the host chip, cloned and injectable (§4.2, v2.0.0).
pub const H_KBD_ATT: u8 = 0x80;

// `HEALTH` is a `u16` LE from `CTRL_PROTO_VER 7` (§4.2); these are in the high byte.
pub const H_REWRITE_ON: u16 = 0x0100;
pub const H_PATCH_ON: u16 = 0x0200;
pub const H_TRANSFORM_ON: u16 = 0x0400;
pub const H_PAD_ATT: u16 = 0x0800;

/// `CATCH` class: a mouse button (§3.9). Classes 0..3 are `LOCK`'s classes unchanged.
pub const CATCH_CLS_BTN: u8 = 0;
/// `CATCH` class: a keyboard key or modifier (§3.9).
pub const CATCH_CLS_KEY: u8 = 1;
/// `CATCH` class: a media (Consumer) usage (§3.9).
pub const CATCH_CLS_MEDIA: u8 = 2;
/// `CATCH` class: a relative axis (§3.9).
pub const CATCH_CLS_AXIS: u8 = 3;
/// `CATCH` class: raw HID input report bytes, keyed by interface number (§3.9).
pub const CATCH_CLS_HID_IN: u8 = 4;
/// `CATCH` class: interrupt-OUT report bytes, keyed by endpoint number, direction OUT (§3.9).
pub const CATCH_CLS_HID_OUT: u8 = 5;
/// `CATCH` class: vendor-interface interrupt traffic, keyed by endpoint number and direction (§3.9).
pub const CATCH_CLS_VEND_INTR: u8 = 6;
/// `CATCH` class: vendor-interface bulk traffic, keyed by endpoint number and direction (§3.9).
pub const CATCH_CLS_VEND_BULK: u8 = 7;
pub const CATCH_CLS_CONTROL: u8 = 8;
/// `CATCH` class: the bytes the clone emitted, keyed by endpoint number, direction IN (§3.9).
pub const CATCH_CLS_EMIT: u8 = 9;
/// `CATCH` class: bus lifecycle events (§3.9).
pub const CATCH_CLS_BUS: u8 = 10;
/// `CATCH` class: a control transfer a clip ran against the real device (§3.9).
pub const CATCH_CLS_CLIP_XFER: u8 = 11;
/// `CATCH` class wildcard: every class (§3.9).
pub const CATCH_CLS_ANY: u8 = 0xFF;
/// `CATCH` id wildcard: every id within the class (§3.9), the same sentinel `LOCK` uses.
pub const CATCH_ID_ANY: u16 = 0xFFFF;

/// Entries the box's subscription table holds (`CATCH_TAB_MAX`). The box refuses more and signals
/// it only in `RESP(CATCH).table_full`.
pub const CATCH_MAX_ENTRIES: usize = 32;

/// `TRAFFIC_EVENT.flags` bits 0-1 for a `CATCH_CLS_CONTROL` event: the handshake the game PC received.
pub const CATCH_CTRL_OK: u8 = 0x00;
/// The PC got a STALL.
pub const CATCH_CTRL_STALL: u8 = 0x01;
pub const CATCH_CTRL_NAK: u8 = 0x02;
/// The bits of a `CATCH_CLS_CONTROL` event's flags that carry the handshake.
pub const CATCH_CTRL_MASK: u8 = 0x03;
/// `TRAFFIC_EVENT.flags` bit 7 on a class the rewrite table acts at: a rule changed, dropped,
/// answered or refused the packet.
pub const CATCH_F_RULE: u8 = 0x80;
/// `TRAFFIC_EVENT.flags` bit 1 on a packet class: a zero-length packet. A `CATCH_CLS_HID_IN` or
/// `CATCH_CLS_EMIT` event on a HID endpoint carries a whole report of <=64 bytes; there the bit can
/// also mean a zero-length packet ended the report after the event's bytes.
pub const CATCH_F_ZLP: u8 = 0x02;

/// `RESP(CATCH).clk_rate_ppb` sentinel: no fitted drift rate. A fitted 0 means matched crystals.
pub const CLK_RATE_NONE: i32 = i32::MIN;

pub const XFER_OK: u8 = 0x00;
pub const XFER_BUSY: u8 = 0xF9;
pub const XFER_SUSPENDED: u8 = 0xFA;
pub const XFER_ERROR: u8 = 0xFB;
pub const XFER_REFUSED: u8 = 0xFC;
pub const XFER_STALL: u8 = 0xFD;
pub const XFER_NO_ANSWER: u8 = 0xFE;
pub const XFER_NO_DEVICE: u8 = 0xFF;
pub const XFER_STAGE_SETUP: u8 = 0;
pub const XFER_STAGE_DATA: u8 = 1;
pub const XFER_STAGE_STATUS: u8 = 2;
pub const XFER_LAST: u8 = 0x01;
pub const XFER_REQ_HDR: usize = 11;
pub const XFER_RESP_HDR: usize = 6;
/// Most OUT data one `TRANSFER` carries: one frame less its header.
pub const TRANSFER_OUT_MAX: usize = MAX_PAYLOAD - XFER_REQ_HDR;

// `REWRITE` action byte (§3.14): what the top-ranked matching rule does to the packet. A report
// class can `DROP`; only the control class may `ANSWER`/`STALL`/`NAK` or rewrite the native reply.
/// Leaves the matched packet untouched (shadows a broader rule).
pub const RW_PASS: u8 = 0;
/// Report class: the packet is not delivered.
pub const RW_DROP: u8 = 1;
/// Overwrite `plen` payload bytes at `off`, length preserved. On the control class, an OUT data
/// stage only.
pub const RW_PATCH: u8 = 2;
/// The packet becomes the payload. On the control class, the payload overwrites the start of an OUT
/// data stage and `wLength` is kept.
pub const RW_REPLACE: u8 = 3;
/// Control: answer with the payload, without forwarding the request to the real device.
pub const RW_ANSWER: u8 = 4;
/// Control: protocol STALL.
pub const RW_STALL: u8 = 5;
pub const RW_NAK: u8 = 6;
/// Control IN: overwrite the native reply at `off`.
pub const RW_REPLY_PATCH: u8 = 7;
/// Control IN: replace the native reply with the payload.
pub const RW_REPLY_REPLACE: u8 = 8;

// `PATCH` section byte (§3.14). `APPLY`/`CLEAR` are engine verbs in the same byte, handled before the
// store, never kept as section keys.
/// The 18-byte device descriptor (`cfg`/`index` ignored).
pub const PATCH_SEC_DEVICE: u8 = 0;
/// A configuration's descriptor (`cfg` = configuration index).
pub const PATCH_SEC_CONFIG: u8 = 1;
/// An interface's report descriptor (`cfg` = configuration index, `index` = interface number).
pub const PATCH_SEC_REPORT: u8 = 2;
/// A string descriptor (`index` = string index), the whole string.
pub const PATCH_SEC_STRING: u8 = 3;
/// The BOS descriptor (`cfg`/`index` ignored).
pub const PATCH_SEC_BOS: u8 = 4;
/// `PATCH` engine verb: re-present the clone with the stored set (one replug to the game PC).
pub const PATCH_APPLY: u8 = 0xFE;
/// `PATCH` engine verb: erase the real device's stored set; a patched clone re-presents unpatched.
pub const PATCH_CLEAR: u8 = 0xFF;

/// Entries the box's rewrite table holds (`REWRITE_TAB_MAX`); past it a rule is refused, flagged in
/// `RESP(REWRITE).table_full`.
pub const REWRITE_MAX_ENTRIES: usize = 32;
/// Payload bytes the rewrite table holds across all rules (`REWRITE_POOL`), match and mask bytes
/// excluded; a rule that does not fit is refused, flagged in `RESP(REWRITE).table_full`.
pub const REWRITE_PAYLOAD_POOL: usize = 2048;
/// Entries the box's descriptor-patch store holds (`PATCH_MAX`); past it a patch is refused, flagged
/// in `RESP(PATCHES).table_full`.
pub const PATCH_MAX_ENTRIES: usize = 16;
/// Max `match`/`mask` bytes the box compares against a packet head (`PKT_MATCH_MAX`), for rewrite
/// rules and clip packet triggers alike.
pub const PKT_MATCH_MAX: usize = 16;
/// Max `match`/`mask` bytes one rewrite rule compares (`REWRITE_MATCH_MAX`).
pub const REWRITE_MATCH_MAX: usize = PKT_MATCH_MAX;

// `TRANSFORM` op byte (§3.15, `CTRL_XF_*`): a field operation on the semantic path.
// `sclass`/`dclass` are `LOCK`'s classes and `CLS_KEY_LIGHT`.
pub const TF_REMAP: u8 = 0;
/// Two remaps, one each way.
pub const TF_SWAP: u8 = 1;
/// `TF_REMAP` that leaves the source.
pub const TF_COPY: u8 = 2;
/// Ops the box admits (`CTRL_XF_OP_COUNT`): a byte at or above it is refused.
pub const TF_OP_COUNT: u8 = 3;
/// A transform's `amount` as a factor of 1 (`CTRL_XF_UNIT`).
pub const TF_UNIT: i32 = 65536;
/// `RESP(TRANSFORMS)` bytes per entry.
pub const TF_ENTRY: usize = 15;

pub const Q_TRANSFORMS: u8 = 16;
/// Clip triggers on controls and bus events (§4.20).
pub const Q_CLIP_TRIGGERS: u8 = 17;
/// Entries the box's transform table holds (`CTRL_TRANSFORM_MAXN`); past it an entry is refused,
/// flagged in `RESP(TRANSFORMS).table_full`.
pub const TRANSFORM_MAX_ENTRIES: usize = 32;
/// `RESP(TRANSFORMS).flags` bit 0 (`CTRL_TRANSFORM_F_FULL`): the table is full.
pub const TF_F_FULL: u8 = 0x01;

/// `LOCK` class byte (§3.8): momentary usages share `INJECT`'s space, plus a relative-axis class.
pub const LOCK_CLS_BTN: u8 = 0;
pub const LOCK_CLS_KEY: u8 = 1;
pub const LOCK_CLS_MEDIA: u8 = 2;
pub const LOCK_CLS_AXIS: u8 = 3;
/// `LOCK` id sentinel: the whole class (a blanket lock).
pub const LOCK_ID_ALL: u16 = 0xFFFF;
/// `LOCK` axis ids (for `LOCK_CLS_AXIS`).
pub const LOCK_AXIS_X: u16 = 0;
pub const LOCK_AXIS_Y: u16 = 1;
pub const LOCK_AXIS_WHEEL: u16 = 2;
/// AC Pan (horizontal scroll), a relative axis peer to the wheel.
pub const LOCK_AXIS_PAN: u16 = 3;
/// `LOCK` direction byte: both / positive-or-press / negative-or-release, then the two measured
/// against the bearing (§3.12).
pub const LOCK_DIR_BOTH: u8 = 0;
pub const LOCK_DIR_POS: u8 = 1;
pub const LOCK_DIR_NEG: u8 = 2;
pub const LOCK_DIR_WITH: u8 = 3;
pub const LOCK_DIR_AGAINST: u8 = 4;
/// `LOCK` scale: percent of the native value kept; 0 blocks, 100 passes, >100 amplifies up to 2.55x.
pub const LOCK_SCALE_BLOCK: i16 = 0;
pub const LOCK_SCALE_PASS: i16 = 100;
pub const LOCK_SCALE_MAX: i16 = 255;
/// Most negative `LOCK` scale. A negative scale weighs the native value and reverses it: `-100`
/// inverts, `-50` keeps half, reversed. The slot is picked by the delta's sign before the weigh, so
/// a directional negative is well defined. A momentary usage carries one bit, so it takes
/// `0 ..= LOCK_SCALE_MAX`.
pub const LOCK_SCALE_MIN: i16 = -LOCK_SCALE_MAX;

/// `CAPS` kbd_flags: keys are an NKRO bitmap (`n_keys` = 0xFF), else a keycode array (§4.4).
pub const KBC_NKRO: u8 = 0x01;
/// `CAPS` kbd_flags: a Consumer (media-key) collection is present and injectable/catchable.
pub const KBC_CONSUMER: u8 = 0x02;
pub const KBC_SYSTEM: u8 = 0x04;
/// `CAPS` kbd_flags: the keyboard report sits behind a HID report ID.
pub const KBC_REPORT_ID: u8 = 0x08;

/// `CAPS` change_driven flag: the mouse class is change-driven (never set, mouse motion is continuous).
pub const CAPS_CD_MOUSE: u8 = 0x01;
/// `CAPS` change_driven flag: the keyboard/media class is change-driven (set when a keyboard is bound).
pub const CAPS_CD_KBD: u8 = 0x02;

/// `DEVICE_INFO` flag: the clone serves a serial string (§4.3).
pub const DI_HAS_SERIAL: u8 = 0x01;
/// `DEVICE_INFO` flag: the clone serves a BOS descriptor (§4.3).
pub const DI_HAS_BOS: u8 = 0x02;

/// `CAPS` axis flag: relative X present (§4.4).
pub const CAP_X: u8 = 0x01;
/// `CAPS` axis flag: relative Y present (§4.4).
pub const CAP_Y: u8 = 0x02;
/// `CAPS` axis flag: wheel present (§4.4).
pub const CAP_WHEEL: u8 = 0x04;
/// `CAPS` axis flag: the mouse report sits behind a HID report ID (§4.4).
pub const CAP_REPORT_ID: u8 = 0x08;
/// `CAPS` axis flag: AC Pan (horizontal scroll) present (§4.4).
pub const CAP_PAN: u8 = 0x10;

/// `CAPS` payload length (§4.4).
pub const RESP_CAPS_LEN: usize = 29;
/// `STATS` payload length (§4.6).
pub const RESP_STATS_LEN: usize = 41;

/// `PAD_EVENT` bytes ahead of the data: `[ts u32][clk u8][class u8][id u8]` (§4.19).
pub const PAD_EVENT_HDR: usize = 7;
/// `PAD_EVENT` motor `ms` value: the level lasts until the game changes it.
pub const PAD_MOTOR_MS_HELD: u16 = 65535;
/// Bytes of a trigger effect as the game wrote it.
pub const PAD_EFFECT_BYTES: usize = 11;

/// `RATE` flag: estimator window full (same source as [`H_RATE_CONFIDENT`], §4.5).
pub const RATE_CONFIDENT: u8 = 0x01;
/// `RATE` flag: the active input is change-driven (keyboard/media); no continuous cadence, so only
/// the poll period applies.
pub const RATE_CHANGE_DRIVEN: u8 = 0x02;

pub const LOG_ERROR: u8 = 0;
pub const LOG_WARN: u8 = 1;
pub const LOG_INFO: u8 = 2;
pub const LOG_DEBUG: u8 = 3;
pub const LOG_VERBOSE: u8 = 4;

/// A frame opcode (the `TYPE` byte, §3 / §4).
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FrameType {
    /// `MOVE`: a mouse axis by a delta, or a game pad control to a value, motion-tagged (PC->box).
    Move = 0x01,
    /// `INJECT`: set a momentary-usage override (button, key, media, pad button or pad finger), class-tagged (PC->box).
    Inject = 0x03,
    /// `RESET`: clear all injection (PC->box).
    Reset = 0x04,
    /// `QUERY`: request a state snapshot, elicits `RESP` (PC->box).
    Query = 0x05,
    /// `RESP`: reply to a `QUERY`, `SEQ` echoes the request (box->PC).
    Resp = 0x06,
    /// `REBOOT_DL`: reboot a chip to ROM download or to run (PC->box).
    RebootDl = 0x07,
    /// `LOG`: unsolicited device diagnostics (box->PC).
    Log = 0x08,
    /// `LED`: status LED override (PC->box).
    Led = 0x09,
    /// `LOCK`: lock/unlock an axis or button edge (PC->box).
    Lock = 0x0A,
    /// `CATCH`: add or remove one catch subscription entry (PC->box).
    Catch = 0x0B,
    /// `MOTION_EVENT`: one unsolicited relative-axis catch event; `SEQ` rolling (box->PC).
    MotionEvent = 0x0C,
    /// `USAGE_EVENT`: one unsolicited held-usage snapshot, class-tagged (box->PC).
    UsageEvent = 0x0F,
    /// `TRAFFIC_EVENT`: one unsolicited byte-oriented catch event (box->PC).
    TrafficEvent = 0x16,
    /// `OPTION`: set a persistent box option by id (PC->box).
    Option = 0x11,
    /// `CLIP_APPEND`: append buffered-clip entries to the box's ring; `SEQ` = append seq (PC->box).
    ClipAppend = 0x12,
    /// `CLIP_CTRL`: a clip engine verb (PC->box).
    ClipCtrl = 0x13,
    /// `CLIP_SET`: a clip scalar setting `[id][value]` (autolock/loop/retain/ride) (PC->box).
    ClipSet = 0x14,
    /// `CLIP_TRIGGER`: add/remove a clip trigger (PC->box).
    ClipTrigger = 0x15,
    /// `UPDATE`: stage and activate firmware on either chip (PC->box).
    Update = 0x17,
    /// `UPDATE_RESP`: reply to one `UPDATE` op (box->PC).
    UpdateResp = 0x18,
    /// `RAW`: put raw bytes on a cloned endpoint, fire-and-forget (PC->box).
    Raw = 0x19,
    /// `TRANSFER`: one control transfer against the real device (PC->box).
    Transfer = 0x1A,
    /// `TRANSFER_RESP`: one chunk of the reply to a `TRANSFER`; `SEQ` echoes the request (box->PC).
    TransferResp = 0x1B,
    /// `REWRITE`: add/overwrite/remove one on-box rewrite rule, fire-and-forget (PC->box).
    Rewrite = 0x1C,
    /// `PATCH`: store/apply/clear a descriptor patch, fire-and-forget (PC->box).
    Patch = 0x1D,
    /// `TRANSFORM`: add/overwrite/remove one transform, fire-and-forget (PC->box).
    Transform = 0x1E,
    /// `OUTPUT`: set or release a motor, trigger effect or light, fire-and-forget (PC->box).
    Output = 0x1F,
    /// `PAD_EVENT`: one unsolicited game pad value event (box->PC).
    PadEvent = 0x20,
}

/// A byte naming no known [`FrameType`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnknownFrameType(pub u8);

impl fmt::Display for UnknownFrameType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "unknown frame type 0x{:02X}", self.0)
    }
}

impl core::error::Error for UnknownFrameType {}

impl TryFrom<u8> for FrameType {
    type Error = UnknownFrameType;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        Ok(match value {
            0x01 => FrameType::Move,
            0x03 => FrameType::Inject,
            0x04 => FrameType::Reset,
            0x05 => FrameType::Query,
            0x06 => FrameType::Resp,
            0x07 => FrameType::RebootDl,
            0x08 => FrameType::Log,
            0x09 => FrameType::Led,
            0x0A => FrameType::Lock,
            0x0B => FrameType::Catch,
            0x0C => FrameType::MotionEvent,
            0x0F => FrameType::UsageEvent,
            0x16 => FrameType::TrafficEvent,
            0x11 => FrameType::Option,
            0x12 => FrameType::ClipAppend,
            0x13 => FrameType::ClipCtrl,
            0x14 => FrameType::ClipSet,
            0x15 => FrameType::ClipTrigger,
            0x17 => FrameType::Update,
            0x18 => FrameType::UpdateResp,
            0x19 => FrameType::Raw,
            0x1A => FrameType::Transfer,
            0x1B => FrameType::TransferResp,
            0x1C => FrameType::Rewrite,
            0x1D => FrameType::Patch,
            0x1E => FrameType::Transform,
            0x1F => FrameType::Output,
            0x20 => FrameType::PadEvent,
            other => return Err(UnknownFrameType(other)),
        })
    }
}

impl From<FrameType> for u8 {
    fn from(t: FrameType) -> u8 {
        t as u8
    }
}
