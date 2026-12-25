"""Value types as dataclasses, the ctypes converters, and the parameter helpers."""

from __future__ import annotations

import ctypes
from dataclasses import dataclass, field
from enum import IntEnum
from typing import List, NamedTuple, Optional, Tuple, Union

from . import _enums, _native
from ._enums import (
    Axis,
    ImageState,
    UpdateTarget,
    BEARING_WINDOW_DEFAULT_MS,
    BearingMode,
    Blanket,
    BusEventKind,
    CatchClass,
    CatchEventKind,
    Class,
    ClipAction,
    ClipSourceKind,
    ClipState,
    ClockDomain,
    ControlStatus,
    DeviceKind,
    Direction,
    Edge,
    EmitMode,
    RenderMode,
    InputKind,
    KeyLight,
    LockTargetKind,
    LogLevel,
    MotionKind,
    PadAxis,
    PadButton,
    PadEffectKind,
    PadHaptic,
    PadKind,
    PadLight,
    PadMotion,
    PadMotor,
    PadOutput,
    PadStick,
    PadTouch,
    PadTouchAxis,
    PadTrigger,
    PatchSection,
    RewriteAction,
    RewriteClass,
    TrafficClass,
    TransferStage,
    TransferStatus,
    TransformOp,
    Button,
    Key,
    MediaKey,
)


_ENUMS = tuple(
    e
    for e in vars(_enums).values()
    if isinstance(e, type) and issubclass(e, IntEnum) and e is not IntEnum
)
# These share one numbering, so a member of one names the same class in another.
_CLASSES = (CatchClass, Class, RewriteClass, TrafficClass)


# Scalar checks for the parameters that reach ctypes.
def _is_other_enum(value, kind) -> bool:
    if not isinstance(value, _ENUMS) or isinstance(value, kind):
        return False
    return not (kind in _CLASSES and isinstance(value, _CLASSES))


def _enum(value, kind, what):
    """`value` as `kind`, or ValueError: the library would read a stray byte as whichever member its
    low bits happen to name. A member of another of these enums means nothing in this one."""
    try:
        if _is_other_enum(value, kind):
            raise ValueError
        return kind(value)
    except ValueError:
        raise ValueError(f"{what} must be a {kind.__name__}, got {value!r}") from None


def _u8(value, what):
    v = int(value)
    if not 0 <= v <= 0xFF:
        raise ValueError(f"{what} must be 0..255, got {value!r}")
    return v


def _u16(value, what):
    v = int(value)
    if not 0 <= v <= 0xFFFF:
        raise ValueError(f"{what} must be 0..65535, got {value!r}")
    return v


def _u32(value, what):
    v = int(value)
    if not 0 <= v <= 0xFFFFFFFF:
        raise ValueError(f"{what} must be 0..4294967295, got {value!r}")
    return v


def _i16(value, what):
    v = int(value)
    if not -0x8000 <= v <= 0x7FFF:
        raise ValueError(f"{what} must be -32768..32767, got {value!r}")
    return v


def _i32(value, what):
    v = int(value)
    if not -0x80000000 <= v <= 0x7FFFFFFF:
        raise ValueError(f"{what} must be -2147483648..2147483647, got {value!r}")
    return v


def _finger_at(x, y):
    return _u16(x, "x"), _u16(y, "y")


def _as_bytes(data, what) -> bytes:
    """`data` as bytes, or TypeError. `bytes(3)` is three zero bytes, so an int never reaches it."""
    if isinstance(data, (bytes, bytearray, memoryview)):
        return bytes(data)
    refusal = f"{what} must be bytes-like or an iterable of ints, got {type(data).__name__}"
    if isinstance(data, str) or hasattr(data, "__index__"):
        raise TypeError(refusal)
    try:
        return bytes(data)
    except TypeError:
        raise TypeError(refusal) from None


def _bytes_buf(data, what):
    """A ``(c_uint8 * n)`` buffer copied from `data`, and its length, for a ``POINTER(u8)``
    argument. An empty payload is a zero-length buffer the C side never reads (len 0 maps to an
    empty slice)."""
    raw = _as_bytes(data, what)
    return (ctypes.c_uint8 * len(raw)).from_buffer_copy(raw), len(raw)


def _window_ms(window_ms):
    """A window in whole ms for the wire `u16`: `None` = 0 (off), saturating like the Rust API."""
    if window_ms is None:
        return 0
    v = int(window_ms)
    if v < 0:
        raise ValueError(f"window_ms must not be negative, got {window_ms!r}")
    return min(v, 0xFFFF)


def _as_usage(
    usage, expected="a Usage, Button, Key, MediaKey, PadButton, PadTouch or KeyLight"
) -> "Usage":
    """A `Usage`, a `Button` / `Key` / `MediaKey` / `PadButton` / `PadTouch` / `KeyLight`, or a raw
    ctypes usage, as a `Usage`.

    The enums are accepted directly: `CatchFilter.watch(Key.A)`. Each is a separate type, so a bare
    id's class is unambiguous.
    """
    if isinstance(usage, Usage):
        return usage
    if isinstance(usage, _native.MediusUsage):
        return Usage(usage)
    if isinstance(usage, Button):
        return Usage.button(usage)
    if isinstance(usage, Key):
        return Usage.key(usage)
    if isinstance(usage, MediaKey):
        return Usage.media(usage)
    if isinstance(usage, PadButton):
        return Usage.pad_button(usage)
    if isinstance(usage, PadTouch):
        return Usage.pad_touch(usage)
    if isinstance(usage, KeyLight):
        return Usage.key_light(usage)
    raise TypeError(f"expected {expected}, got {type(usage).__name__}")


def _as_lock_target(field) -> "LockTarget":
    """A `LockTarget`, an `Axis` / `PadAxis` / `PadMotion` / `PadMotor` / `PadHaptic` /
    `PadTouchAxis` / `PadLight` / `PadOutput`, or a usage as `_as_usage` takes one, as a
    `LockTarget`."""
    if isinstance(field, LockTarget):
        return field
    if isinstance(field, PadOutput):
        return LockTarget.pad_output(field)
    if isinstance(field, Axis):
        return LockTarget.axis(field)
    if isinstance(field, PadAxis):
        return LockTarget.pad_axis(field)
    if isinstance(field, PadMotion):
        return LockTarget.pad_motion(field)
    if isinstance(field, PadMotor):
        return LockTarget.pad_motor(field)
    if isinstance(field, PadHaptic):
        return LockTarget.pad_haptic(field)
    if isinstance(field, PadTouchAxis):
        return LockTarget.pad_touch_axis(field)
    if isinstance(field, PadLight):
        return LockTarget.pad_light(field)
    expected = "a LockTarget, or a control such as Key.A or PadAxis.LEFT_X"
    return LockTarget.usage(_as_usage(field, expected))


def _as_clip_source(on) -> "ClipSource":
    """A `ClipSource`, or the control or bus event it names, as a `ClipSource`."""
    if isinstance(on, ClipSource):
        return on
    if isinstance(on, Axis):
        return ClipSource.axis(on)
    if isinstance(on, PadAxis):
        return ClipSource.pad_axis(on)
    if isinstance(on, PadMotion):
        return ClipSource.pad_motion(on)
    if isinstance(on, PadTouchAxis):
        return ClipSource.pad_touch_axis(on)
    if isinstance(on, (PadOutput, PadMotor, PadHaptic, PadLight)):
        return ClipSource.pad_output(on)
    if isinstance(on, BusEventKind):
        return ClipSource.bus(on)
    expected = "a ClipSource, or a control or bus event such as PadAxis.LEFT_X"
    return ClipSource.usage(_as_usage(on, expected))


def _pad_output(output) -> PadOutput:
    """A `PadOutput`, or the `PadMotor` / `PadHaptic` / `PadLight` with the same id, as a
    `PadOutput`."""
    if isinstance(output, (PadMotor, PadHaptic, PadLight)):
        return PadOutput(int(output))
    return _enum(output, PadOutput, "output")


def _cstr(buf) -> str:
    raw = bytes(buf)
    return raw.split(b"\x00", 1)[0].decode("utf-8", "replace")


@dataclass
class ChipFirmware:
    major: int
    minor: int
    patch: int
    slot: int
    state: ImageState

    def __str__(self) -> str:
        return f"{self.major}.{self.minor}.{self.patch} on ota_{self.slot} ({self.state.name.lower()})"


@dataclass
class FirmwareInfo:
    device: ChipFirmware
    host: "ChipFirmware | None"
    slot_size: int
    device_staged: bool
    host_staged: bool

    def any_pending(self) -> bool:
        """True while either chip has not confirmed the image it booted (updates are refused)."""
        pend = ImageState.PENDING_VERIFY
        return self.device.state == pend or (self.host is not None and self.host.state == pend)


@dataclass
class Version:
    proto_ver: int
    fw_major: int
    fw_minor: int
    fw_patch: int
    mac: bytes = b"\x00" * 6
    name: str = ""

    @property
    def mac_hex(self) -> str:
        """The base MAC as 12 lowercase hex digits, the canonical box id."""
        return self.mac.hex()


@dataclass
class Health:
    link_up: bool
    mouse_attached: bool
    clone_configured: bool
    injection_active: bool
    rate_confident: bool
    lock_on: bool
    catch_on: bool
    kbd_attached: bool
    #: The rewrite-rule table is non-empty.
    rewrite_on: bool = False
    #: The clone serves a patched descriptor set.
    patch_on: bool = False
    #: The transform table is non-empty.
    transform_on: bool = False
    #: A controller is attached: on a dongle, a controller is connected to it. True beside `mouse_attached` or
    #: `kbd_attached` on a device with both.
    pad_attached: bool = False


@dataclass
class DeviceInfo:
    vid: int
    pid: int
    bcd_device: int
    bcd_usb: int
    has_serial: bool
    has_bos: bool
    kind: DeviceKind
    product: str

    def is_cloned(self) -> bool:
        """Whether a device is cloned, including one with no HID interface (``n_hid`` 0)."""
        return bool(_native.lib.medius_device_info_is_cloned(device_info_to_c(self)))


@dataclass
class MouseCaps:
    n_buttons: int
    has_x: bool
    has_y: bool
    has_wheel: bool
    #: AC Pan (horizontal scroll) present.
    pan: bool
    has_report_id: bool
    n_hid: int


@dataclass
class KbdCaps:
    n_keys: int
    nkro: bool
    has_consumer: bool
    has_system: bool
    has_report_id: bool
    #: `KeyLight` usages the keyboard has, one bit each.
    lights: int = 0

    def has_light(self, light: KeyLight) -> bool:
        return bool(self.lights >> _enum(light, KeyLight, "light") & 1)


@dataclass
class PadCaps:
    """The cloned controller's capabilities. Each mask holds one bit per wire id.

    The fields read the same while a dongle has no controller connected; `Health.pad_attached` says whether
    one is.
    """

    kind: PadKind = PadKind.NONE
    #: `PadButton` ids the controller has.
    buttons: int = 0
    #: `PadAxis` ids the controller has.
    axes: int = 0
    #: `PadMotion` ids the controller has.
    motion: int = 0
    #: `PadTouch` ids the controller has.
    touch: int = 0
    #: `PadOutput` ids the controller has.
    outputs: int = 0

    def has_button(self, button: PadButton) -> bool:
        return bool(self.buttons >> _enum(button, PadButton, "button") & 1)

    def has_axis(self, axis: PadAxis) -> bool:
        return bool(self.axes >> _enum(axis, PadAxis, "axis") & 1)

    def has_motion(self, axis: PadMotion) -> bool:
        return bool(self.motion >> _enum(axis, PadMotion, "axis") & 1)

    def has_touch(self, finger: PadTouch) -> bool:
        return bool(self.touch >> _enum(finger, PadTouch, "finger") & 1)

    def has_output(self, output: Union[PadOutput, PadMotor, PadHaptic, PadLight]) -> bool:
        return bool(self.outputs >> _pad_output(output) & 1)


@dataclass
class Caps:
    mouse: MouseCaps
    keyboard: KbdCaps
    mouse_change_driven: bool
    kbd_change_driven: bool
    pad: PadCaps = field(default_factory=PadCaps)

    def has_mouse(self) -> bool:
        return bool(_native.lib.medius_caps_has_mouse(caps_to_c(self)))

    def has_keyboard(self) -> bool:
        return bool(_native.lib.medius_caps_has_keyboard(caps_to_c(self)))

    def has_pad(self) -> bool:
        """Whether the clone has a controller, on a keyboard that also presents one too."""
        return bool(_native.lib.medius_caps_has_pad(caps_to_c(self)))

    def is_composite(self) -> bool:
        return bool(_native.lib.medius_caps_is_composite(caps_to_c(self)))


@dataclass
class Rate:
    native_period_us: int
    poll_period_us: int
    confident: bool
    change_driven: bool

    def native_hz(self) -> Optional[float]:
        out = ctypes.c_float()
        if _native.lib.medius_rate_native_hz(rate_to_c(self), ctypes.byref(out)):
            return out.value
        return None


@dataclass
class Stats:
    """Box-side delivery and telemetry counters."""

    inject_emits: int
    tx_drops: int
    tx_merges: int
    tx_maxdepth: int
    tx_wedges: int
    wakeups: int
    reset_count: int
    config_count: int
    link_rx_drops: int
    host_rx_drops: int
    relay_drops: int
    #: Times the box released host-set session state. A controller connecting after the box discarded a press,
    #: move or output for want of one counts too. Wraps, so compare for inequality.
    session: int = 0
    #: Restarts of the host chip since the device chip booted.
    host_restarts: int = 0
    #: Audio packets lost from the real device to the PC.
    audio_in_drops: int = 0
    #: Audio packets lost from the PC to the real device.
    audio_out_drops: int = 0


@dataclass
class LockEntry:
    """One weighed direction: what it addresses, which way, and how much is kept.

    `scale` is a percent of the native value: 0 blocks, 100 passes, >100 amplifies, and a negative
    scale reverses what it keeps. A momentary usage carries one bit, so the box stores a block or a
    pass and never reports a value between.

    `direction` is `Direction.BOTH` where the two fixed directions hold one scale and the relative pair
    passes.

    This is the figure the box applies, which can differ from the one sent. In
    `BearingMode.VECTOR` one relative scale (the lower of X's and Y's) governs both axes, and both
    relative entries carry it. Each stick of a controller does the same.
    """

    target: "LockTarget"
    is_blanket: bool
    direction: Direction
    scale: int

    @property
    def is_block(self) -> bool:
        """Whether this entry blocks its direction outright instead of weighing it."""
        return self.scale == 0

    def __post_init__(self) -> None:
        self.target = _as_lock_target(self.target)


@dataclass
class Locks:
    entries: List[LockEntry] = field(default_factory=list)

    def is_locked(self, target: "LockTarget", direction) -> bool:
        """Whether the target is blocked outright on that direction; a direction weighed between
        block and pass is not locked. `Direction.BOTH` asks about the two fixed signs only; ask
        about a relative one by name.
        """
        c = locks_to_c(self)
        return bool(
            _native.lib.medius_locks_is_locked(
                ctypes.byref(c),
                _as_lock_target(target)._c,
                int(_enum(direction, Direction, "direction")),
            )
        )

    def scale_of(self, target: "LockTarget", direction) -> int:
        """The scale on that target and direction, or 100 when nothing covers it."""
        c = locks_to_c(self)
        return int(
            _native.lib.medius_locks_scale_of(
                ctypes.byref(c),
                _as_lock_target(target)._c,
                int(_enum(direction, Direction, "direction")),
            )
        )


@dataclass
class ClockEstimate:
    """Measured offset between the two chips' clocks, from RESP(CATCH)."""

    offset_us: int = 0
    # None when the box has fitted no rate.
    rate_ppb: int | None = 0
    delay_us: int = 0
    # `None` until the box has an estimate, so a missing estimate never reads as a zero offset.
    age_ms: Optional[int] = None

    @property
    def error_bound_us(self) -> int:
        """Half the measured round trip: the bound on how wrong `offset_us` can be."""
        return self.delay_us // 2

    def to_host_domain(self, device_us: int) -> Optional[int]:
        """A device-chip stamp on the host chip's timeline, or `None` without an estimate."""
        if self.age_ms is None:
            return None
        return int(device_us) + self.offset_us


@dataclass
class CatchEntry:
    """One box subscription table row: a live subscription and its drop count."""

    filter: "CatchFilter"
    dropped: int = 0


@dataclass
class CatchState:
    """Decoded RESP(CATCH): the live subscription table, its drop counts, and the inter-chip clock
    estimate. A filter on one usage is in the table as its whole class."""

    table_full: bool = False
    dropped: int = 0
    clock: ClockEstimate = field(default_factory=ClockEstimate)
    entries: List[CatchEntry] = field(default_factory=list)


@dataclass
class ImperfectStatus:
    """Imperfect-clone opt-in and the real device's status against it.

    ``allowed`` is the opt-in: the box may clone a device it can't clone faithfully.
    ``over_capacity`` says the attached device has >6 HID interfaces, or more IN endpoints live at
    once than the box's 4 transmit FIFOs. ``clone_imperfect`` says the live clone is imperfect: an
    opted-in device the box can't clone faithfully, a forced rate, or a served descriptor-patch set.
    It is also set with nothing cloned, if the box refused the attached device because it could only
    clone it imperfectly.
    """

    allowed: bool
    over_capacity: bool
    clone_imperfect: bool


@dataclass
class Setup:
    """A USB setup packet: the eight ``<BBHHH>`` little-endian bytes."""

    request_type: int
    request: int
    value: int
    index: int
    length: int


@dataclass
class TransferOutcome:
    """Outcome of `Device.transfer`: how and where it ended, and the native reply."""

    status: "TransferStatus | int"
    stage: "TransferStage | int"
    data: bytes = b""

    @property
    def is_ok(self) -> bool:
        return self.status == TransferStatus.OK


@dataclass
class RewriteRule:
    """A rewrite rule (§3.14), keyed by ``(rewrite_class, id, direction, match_bytes, mask)``.

    ``match_bytes`` and ``mask`` are one length; the box compares the packet head byte for byte
    under ``mask``. An empty match takes every packet on the address. ``payload`` is the payload for
    actions that carry one; ``offset`` is where a ``PATCH``/``REPLY_PATCH`` writes.
    """

    rewrite_class: RewriteClass
    id: int
    direction: Direction
    action: RewriteAction
    offset: int = 0
    match_bytes: bytes = b""
    mask: bytes = b""
    payload: bytes = b""


@dataclass
class RewriteEntry:
    """One decoded RESP(REWRITE) row (§4.17): a rule's address, action and live counters, without
    its match/mask/payload bytes."""

    rewrite_class: RewriteClass
    id: int
    direction: Direction
    action: RewriteAction
    match_len: int
    offset: int
    payload_len: int
    hits: int


@dataclass
class RewriteTable:
    """Decoded RESP(REWRITE) (§4.17): the rewrite table summary in installation order.

    ``generation`` bumps on a table change. A reset, detach, link loss, re-clone or the opt-in going
    off returns it to 0. The library ignores it: its keepalive re-sends every held rule.
    ``table_full``: the box refused the last new rule or overwrite for lack of room (all 32 entries
    in use, or the 2048-byte payload pool full). The next table change or a clear resets it.
    """

    table_full: bool = False
    generation: int = 0
    entries: List[RewriteEntry] = field(default_factory=list)


@dataclass
class Patch:
    """A descriptor patch (§3.14), keyed by ``(section, cfg, index, offset)``.

    ``bytes`` overwrites the descriptor from ``offset``; empty ``bytes`` removes the patch at that
    key. Setting an existing key overwrites it and moves it to the end of the set; setting the bytes
    it already holds changes nothing. Every section but ``STRING`` keeps the descriptor's byte
    count. ``cfg`` is the configuration index: 0 is the first configuration, not
    ``bConfigurationValue``.
    """

    section: PatchSection
    cfg: int
    index: int
    offset: int
    bytes: bytes = b""


@dataclass
class PatchEntry:
    """One decoded RESP(PATCHES) row (§4.17): a stored patch's key and length, without its bytes."""

    section: PatchSection
    cfg: int
    index: int
    offset: int
    len: int


@dataclass
class PatchSet:
    """Decoded RESP(PATCHES) (§4.17): the stored patch set plus its apply state.

    ``applied``: the clone serves a non-empty patched set, the one it was presented with. A later
    store leaves it alone until the next presentation.

    ``pending``: the stored set differs from the served one in patches, bytes or order (not applied
    yet, changed or emptied since, refused, or held back by the opt-in).

    ``refused``: the stored set failed a check at the last presentation and is unchanged since, so
    the clone serves the descriptors unpatched. The failed check is a clone check, or one of four
    consistency checks the unpatched descriptors pass (a descriptor's length or type fields,
    ``bcdUSB`` >=0x0201 with no BOS, a HID ``wDescriptorLength``, an interrupt-IN
    ``wMaxPacketSize`` smaller than the report).

    ``table_full``: the box refused the last new patch or overwrite for lack of room (16 entries in
    use, or the 1024-byte pool full). The next set change or a clear resets it.
    """

    applied: bool = False
    pending: bool = False
    refused: bool = False
    table_full: bool = False
    entries: List[PatchEntry] = field(default_factory=list)


@dataclass
class Transform:
    """One transform: `op` gives the `source` control to the `dest` control.

    What it does depends on the kind of control at each end. A switch is down or up: a button, key,
    media usage, finger or keyboard light. Motion is a mouse axis. A value is any other
    `LockTargetKind`, by the number given there.

    ======  ============================  ========================  ===================================
    Source  To a switch                   To a value                To motion
    ======  ============================  ========================  ===================================
    Switch  down while the source is      `amount` while down       `amount` counts a second while down
    Value   down while past `level`       source x factor           source x factor, in counts a second
    Motion  one press per `level` counts  counts a second x factor  source x factor
    ======  ============================  ========================  ===================================

    A swap runs both ways. `level` is for the way that ends at a switch, and `amount` for the way that
    ends at a value or motion. Between a value and motion, the way back takes the factor's inverse;
    between two values or two mouse axes, both ways take the factor.

    A trigger effect keeps the game's zones and type at the strength given, or is feedback over the
    whole pull where the game set none. A colour light keeps the game's colour at the brightness given,
    or is white where the game's is black. Nothing sets the audio a haptic plays, so one is
    only the source of a remap or copy.

    `source` and `dest` are a `LockTarget`, or what one names: a control enum's member or a `Usage`.
    Build with `remap`, `copy`, `swap`, or the constructor. To weigh or reverse a control in place, use
    `Device.scale`::

        Transform.copy(PadAxis.RIGHT_TRIGGER, PadMotor.LOW)                 # the trigger drives a motor
        Transform.remap(PadAxis.LEFT_X, PadButton.DPAD_LEFT, level=-16000)  # half left presses the D-pad
        Transform.remap(Key.W, PadAxis.LEFT_Y, amount=-32768)               # W pushes the stick up
        Transform.copy(PadAxis.LEFT_Y, PadAxis.RIGHT_Y, factor=-0.5)        # half as far, reversed
        Transform.swap(PadAxis.RIGHT_X, Axis.X, factor=0.05)                # stick to mouse, and back
    """

    op: TransformOp
    source: "LockTarget"
    dest: "LockTarget"
    #: Level a value is past, or the counts for each press, with a sign: 16000 is 16000 and up, -16000
    #: is -16000 and down. 0 where no way ends at a switch from a number.
    level: int = 0
    #: What a switch gives, or a factor in 65536ths; 0 where every way ends at a switch. `None` is a
    #: factor of 1 where neither end is a switch, and otherwise 0.
    amount: Optional[int] = None

    def __post_init__(self) -> None:
        self.source = _as_lock_target(self.source)
        self.dest = _as_lock_target(self.dest)
        if self.amount is None:
            c = _native.lib.medius_transform_copy(self.source._c, self.dest._c)
            self.amount = int(c.amount)

    @classmethod
    def _build(cls, op, source, dest, level, amount, factor) -> "Transform":
        t = cls(op, source, dest, level, amount)
        if factor is not None:
            if amount is not None:
                raise ValueError("give amount or factor, not both")
            t.amount = int(_native.lib.medius_transform_scaled(transform_to_c(t), factor).amount)
        return t

    @classmethod
    def remap(
        cls,
        source,
        dest,
        level: int = 0,
        amount: Optional[int] = None,
        factor: Optional[float] = None,
    ) -> "Transform":
        """Give the destination the source, which then reads as untouched. `factor` is `amount` for a
        value or motion source as a multiplier: 0.5 halves, -1 reverses."""
        return cls._build(TransformOp.REMAP, source, dest, level, amount, factor)

    @classmethod
    def copy(
        cls,
        source,
        dest,
        level: int = 0,
        amount: Optional[int] = None,
        factor: Optional[float] = None,
    ) -> "Transform":
        """Give the destination the source, which stays; the rest is as `remap`."""
        return cls._build(TransformOp.COPY, source, dest, level, amount, factor)

    @classmethod
    def swap(
        cls,
        a,
        b,
        level: int = 0,
        amount: Optional[int] = None,
        factor: Optional[float] = None,
    ) -> "Transform":
        """Exchange two controls; the rest is as `remap`."""
        return cls._build(TransformOp.SWAP, a, b, level, amount, factor)


@dataclass
class Transforms:
    """Decoded RESP(TRANSFORMS): the transform table as the entries that rebuild it.

    Each reads the native value, and what several give one control adds up, so their order doesn't
    matter. ``table_full``: the box refused an entry because its table was full; removing any entry
    clears it.
    """

    table_full: bool = False
    entries: List[Transform] = field(default_factory=list)


@dataclass(frozen=True)
class Bearing:
    """The configured bearing: what `Direction.WITH` and `Direction.AGAINST` are measured against.

    `window_ms` is how long the last injected delta's direction stays the bearing. `None` = off: the
    relative directions are inert whatever their scale.
    """

    window_ms: Optional[int] = BEARING_WINDOW_DEFAULT_MS
    mode: BearingMode = BearingMode.PER_AXIS

    @property
    def is_live(self) -> bool:
        """Whether the bearing window is on; with it off the relative directions do nothing."""
        return self.window_ms is not None


@dataclass(frozen=True)
class EmitPace:
    """What paces injected motion. Build with `EmitPace.learned/interval/fixed`."""

    mode: EmitMode
    hz: int = 0

    @classmethod
    def learned(cls) -> "EmitPace":
        return cls(EmitMode.LEARNED)

    @classmethod
    def interval(cls) -> "EmitPace":
        return cls(EmitMode.INTERVAL)

    @classmethod
    def fixed(cls, hz: int) -> "EmitPace":
        return cls(EmitMode.FIXED, int(hz))


@dataclass
class EmitPaceStatus:
    """The configured pace, plus the emit-rate ceiling and the poll rate in effect."""

    mode: EmitPace
    resolved_hz: int
    force_hz: Optional[int] = None
    advertised_hz: int = 0
    force_active: bool = False


@dataclass
class Counters:
    frames_tx: int
    frames_rx: int
    crc_drops: int
    reconnects: int
    #: Device-chip restarts the library recovered from by re-sending its held state.
    restarts: int


@dataclass
class PortInfo:
    path: str
    vid: int
    pid: int
    serial: Optional[str] = None


@dataclass
class BoxInfo:
    port: PortInfo
    version: Version
    #: None for a box on another control protocol (`version.proto_ver`); opening it raises
    #: `BadProtoVerError`.
    device: Optional["DeviceInfo"]

    @property
    def id(self) -> str:
        """The canonical, stable box id: the device-chip MAC as hex."""
        return self.version.mac_hex

    @property
    def name(self) -> str:
        """The box's human-readable name, paired with `id`; a synthesised default when unset."""
        return self.version.name

    @property
    def serial(self) -> Optional[str]:
        return self.port.serial


@dataclass
class MotionEvent:
    """A relative-axis catch event: native motion at the merge point."""

    dx: int
    dy: int
    dz: int
    #: AC Pan (horizontal-scroll) delta this report (right positive).
    pan: int = 0


@dataclass
class UsageSnapshot:
    """A held-usage snapshot for one class: every held usage (button, key, media, controller button,
    finger or lit keyboard light) that the stream watches. Any change in the class gives one, so a
    list can repeat.

    `cls` and `direction` come from the frame header, so the empty snapshot (release of the last
    held usage) still carries them.
    """

    usages: List["Usage"] = field(default_factory=list)
    cls: Class = Class.BUTTON
    #: The edge that produced this snapshot, or `Direction.BOTH` for what is held as the stream starts.
    direction: Direction = Direction.BOTH

    def __post_init__(self) -> None:
        self.usages = [_as_usage(u) for u in self.usages]
        # A snapshot carries one class, so its entries are what that class is.
        if self.usages:
            self.cls = Class(self.usages[0].kind)

    def is_held(self, usage: "Usage") -> bool:
        usage = _as_usage(usage)
        return any(u == usage for u in self.usages)


@dataclass(frozen=True)
class Touch:
    """A finger's position across a controller's touchpad."""

    #: 0 at the left edge, 65535 at the right.
    x: int = 0
    #: 0 at the top edge, 65535 at the bottom.
    y: int = 0

    @classmethod
    def at(cls, x: int, y: int) -> "Touch":
        return cls(x, y)


class Rgb(NamedTuple):
    """A light's colour, 0 to 255 each."""

    r: int
    g: int
    b: int


@dataclass
class PadAxisEvent:
    """A controller's sticks and triggers. Carries all six; an axis the controller lacks reads 0."""

    #: Left stick X (right positive).
    left_x: int = 0
    #: Left stick Y (down positive).
    left_y: int = 0
    #: Right stick X (right positive).
    right_x: int = 0
    #: Right stick Y (down positive).
    right_y: int = 0
    #: Left trigger (0 at rest, 65535 fully pulled).
    left_trigger: int = 0
    #: Right trigger (0 at rest, 65535 fully pulled).
    right_trigger: int = 0


@dataclass
class PadMotionEvent:
    """A controller's gyro, in thousandths of a degree a second, and accelerometer, in millionths of
    g. Carries all six; an axis the controller lacks reads 0."""

    gyro_x: int = 0
    gyro_y: int = 0
    gyro_z: int = 0
    accel_x: int = 0
    accel_y: int = 0
    accel_z: int = 0


@dataclass
class PadTouchEvent:
    """A finger on a controller's touchpad. A finger landing or lifting raises a `UsageSnapshot` as
    well."""

    finger: PadTouch
    #: Whether the finger is on the touchpad.
    down: bool
    #: Its position, or its last one once it lifts.
    at: Touch = field(default_factory=Touch)


@dataclass
class PadEffect:
    """A trigger effect the game set. A zone is a tenth of the trigger's travel, 0 to 9 from rest."""

    kind: PadEffectKind
    #: First zone of the effect.
    start: int = 0
    #: Last zone of the effect.
    end: int = 0
    #: 1 to 8, the strongest zone's; 0 when the kind has none.
    strength: int = 0
    #: Vibration frequency in Hz; 0 for any other kind.
    hz: int = 0
    #: The effect as the game wrote it: a mode byte and ten parameters.
    raw: bytes = bytes(_native.MEDIUS_PAD_EFFECT_BYTES)


@dataclass(frozen=True)
class TriggerEffect:
    """A trigger effect to set with `Device.output`. Build with `off`, `feedback`, `weapon` or
    `vibration`; `PadEffect` is one the game set.

    A zone is a tenth of the trigger's travel, 0 to 9 from rest. `strength` is 1 to 8.
    """

    kind: PadEffectKind
    #: First zone of the effect.
    start: int = 0
    #: Last zone of the effect.
    end: int = 0
    strength: int = 0
    #: 1 to 255, for a vibration only.
    hz: int = 0

    @classmethod
    def off(cls) -> "TriggerEffect":
        """No resistance."""
        return cls(PadEffectKind.OFF)

    @classmethod
    def feedback(cls, start: int, end: int, strength: int) -> "TriggerEffect":
        """Resistance from zone `start` to zone `end`."""
        return cls(PadEffectKind.FEEDBACK, start, end, strength)

    @classmethod
    def weapon(cls, start: int, end: int, strength: int) -> "TriggerEffect":
        """Resistance from zone `start` (2 to 7) that gives way at zone `end` (up to 8)."""
        return cls(PadEffectKind.WEAPON, start, end, strength)

    @classmethod
    def vibration(cls, start: int, end: int, strength: int, hz: int) -> "TriggerEffect":
        """Vibration from zone `start` to zone `end`, at `hz`."""
        return cls(PadEffectKind.VIBRATION, start, end, strength, hz)


#: What `Device.output` sets.
OutputTarget = Union[PadMotor, PadTrigger, PadLight, KeyLight]
#: What `Device.output` sets it to.
OutputValue = Union[int, bool, Rgb, Tuple[int, int, int], TriggerEffect]


def _is_output(target) -> bool:
    return isinstance(target, (PadMotor, PadTrigger, PadLight, KeyLight))


def _output_target(target) -> "_native.MediusOutputTarget":
    lib = _native.lib
    if isinstance(target, PadMotor):
        return lib.medius_output_target_pad_motor(target)
    if isinstance(target, PadTrigger):
        return lib.medius_output_target_pad_trigger(target)
    if isinstance(target, PadLight):
        return lib.medius_output_target_pad_light(target)
    if isinstance(target, KeyLight):
        return lib.medius_output_target_key_light(target)
    raise TypeError(
        f"expected a PadMotor, PadTrigger, PadLight or KeyLight, got {type(target).__name__}"
    )


def _output_value(value) -> "_native.MediusOutputValue":
    lib = _native.lib
    if isinstance(value, bool):
        return lib.medius_output_value_on(value)
    if isinstance(value, TriggerEffect):
        return lib.medius_output_value_effect(
            _native.MediusTriggerEffect(
                int(_enum(value.kind, PadEffectKind, "kind")),
                *(_u8(getattr(value, what), what) for what in ("start", "end", "strength", "hz")),
            )
        )
    if isinstance(value, (tuple, list)) and len(value) == 3:
        return lib.medius_output_value_colour(*(_u8(v, "colour") for v in value))
    try:
        level = _i32(value, "value")
    except TypeError:
        raise TypeError(
            f"expected a number, a bool, an Rgb or a TriggerEffect, got {value!r}"
        ) from None
    return lib.medius_output_value_level(level)


@dataclass
class PadOutputEvent:
    """An output as the game set it on a controller, before a lock, a transform or `Device.output` changes
    it."""

    output: PadOutput
    #: A motor's level (0 to 65535), a haptic's loudest sample since the event before (0 to
    #: 32768), the player lights (one bit a light), the mute light (0 off, 1 on, 2 pulsing), or the
    #: guide light's brightness; 0 for any other output.
    level: int = 0
    #: How long a motor's level lasts; `None` until the game changes it, and for any other output.
    duration_ms: Optional[int] = None
    #: The colour of `LIGHT_COLOUR`; `None` for any other output.
    colour: Optional[Rgb] = None
    #: The effect in force on `EFFECT_LEFT` or `EFFECT_RIGHT`; `None` for any other output.
    effect: Optional[PadEffect] = None


@dataclass
class BusEvent:
    """A decoded bus lifecycle event; payload fields are 0 for kinds that carry none."""

    kind: BusEventKind
    configuration: int = 0
    interface: int = 0
    alt: int = 0


@dataclass
class TrafficEvent:
    """One byte-oriented catch event: HID reports, vendor endpoints, control transactions, clone
    emits, bus lifecycle, or a clip's control transfers.

    `bytes` is what the subscription's capture kept; `true_len` is the length before truncation. Set
    both when building one by hand.
    """

    catch_class: CatchClass
    id: int
    direction: Direction
    flags: int = 0
    true_len: int = 0
    bytes: bytes = b""

    def truncated(self) -> bool:
        """Whether the capture cut this packet short."""
        c = traffic_event_to_c(self)
        return bool(_native.lib.medius_traffic_event_truncated(ctypes.byref(c)))

    def setup(self) -> Optional[bytes]:
        """The 8-byte setup packet of a CONTROL or CLIP_TRANSFER event; `None` for another class or a shorter capture."""
        c = traffic_event_to_c(self)
        p = _native.lib.medius_traffic_event_setup(ctypes.byref(c))
        return bytes(p[:8]) if p else None

    def data(self) -> bytes:
        """The data stage of a CONTROL or CLIP_TRANSFER event; the whole packet for any other class."""
        c = traffic_event_to_c(self)
        n = _native.usize()
        p = _native.lib.medius_traffic_event_data(ctypes.byref(c), ctypes.byref(n))
        return bytes(p[: int(n.value)]) if p else b""

    def control_status(self) -> Optional[ControlStatus]:
        """The handshake the game PC received; `None` for any class but CONTROL."""
        c = traffic_event_to_c(self)
        out = _native.u8()
        if _native.lib.medius_traffic_event_control_status(ctypes.byref(c), ctypes.byref(out)):
            return ControlStatus(out.value)
        return None

    def transfer_status(self) -> "Optional[TransferStatus | int]":
        """How the transfer ended; `None` for any class but CLIP_TRANSFER."""
        c = traffic_event_to_c(self)
        out = _native.u8()
        if not _native.lib.medius_traffic_event_transfer_status(ctypes.byref(c), ctypes.byref(out)):
            return None
        try:
            return TransferStatus(out.value)
        except ValueError:
            return int(out.value)

    def bus_event(self) -> Optional[BusEvent]:
        """The lifecycle event; `None` for any class but BUS or an unknown kind."""
        c = traffic_event_to_c(self)
        out = _native.MediusBusEvent()
        if _native.lib.medius_traffic_event_bus_event(ctypes.byref(c), ctypes.byref(out)):
            return BusEvent(BusEventKind(out.kind), out.configuration, out.interface, out.alt)
        return None

    def rule_acted(self) -> bool:
        """Whether a rewrite rule at this event's class changed, dropped, answered or refused the
        packet. Only HID_IN, HID_OUT, the vendor classes, CONTROL and EMIT carry it."""
        c = traffic_event_to_c(self)
        return bool(_native.lib.medius_traffic_event_rule_acted(ctypes.byref(c)))

    def bulk_end_of_transfer(self) -> bool:
        """Whether this VENDOR_BULK event carries end-of-transfer."""
        c = traffic_event_to_c(self)
        return bool(_native.lib.medius_traffic_event_bulk_end_of_transfer(ctypes.byref(c)))

    def zlp(self) -> bool:
        """Whether this event is, or ends with, a zero-length packet."""
        c = traffic_event_to_c(self)
        return bool(_native.lib.medius_traffic_event_zlp(ctypes.byref(c)))


@dataclass
class CatchEvent:
    """One catch-stream event.

    `ts_us` is in the `clock` chip's microseconds. The chips boot independently, so a stamp is
    box-local and unrelated to any clock here. Compare stamps only within one domain; to cross
    domains, apply `CatchState.clock`. Each clock wraps every ~71.6 minutes and restarts at 0 when
    its chip reboots. A value below the previous one is a wrap, reboot or domain change, and the
    delta is meaningless.
    """

    kind: CatchEventKind
    payload: Union[
        MotionEvent,
        UsageSnapshot,
        TrafficEvent,
        PadAxisEvent,
        PadMotionEvent,
        PadTouchEvent,
        PadOutputEvent,
    ]
    ts_us: int = 0
    clock: ClockDomain = ClockDomain.HOST_CHIP

    @property
    def motion(self) -> Optional[MotionEvent]:
        return self.payload if self.kind == CatchEventKind.MOTION else None

    @property
    def usages(self) -> Optional[UsageSnapshot]:
        return self.payload if self.kind == CatchEventKind.USAGES else None

    @property
    def traffic(self) -> Optional[TrafficEvent]:
        return self.payload if self.kind == CatchEventKind.TRAFFIC else None

    @property
    def pad_axes(self) -> Optional[PadAxisEvent]:
        return self.payload if self.kind == CatchEventKind.PAD_AXES else None

    @property
    def pad_motion(self) -> Optional[PadMotionEvent]:
        return self.payload if self.kind == CatchEventKind.PAD_MOTION else None

    @property
    def pad_touch(self) -> Optional[PadTouchEvent]:
        return self.payload if self.kind == CatchEventKind.PAD_TOUCH else None

    @property
    def pad_output(self) -> Optional[PadOutputEvent]:
        return self.payload if self.kind == CatchEventKind.PAD_OUTPUT else None


@dataclass
class LogLine:
    level: LogLevel
    text: str


@dataclass
class RecordedFrame:
    type: int
    seq: int
    payload: bytes


class Usage:
    """A momentary usage (button, key, media, controller button, finger or keyboard light). Build with
    `Usage.button`/`key`/`media`/`pad_button`/`pad_touch`/`key_light`, or from a class and an id with
    `Usage.new`."""

    def __init__(self, c):
        self._c = c

    @classmethod
    def new(cls, kind: Class, id: int) -> "Usage":
        """The usage of a class with this id. In a clip trigger, an id of 0xFFFF is any usage of the
        class."""
        return cls(_native.MediusUsage(int(_enum(kind, Class, "kind")), _u16(id, "id")))

    @staticmethod
    def _id(value, kind, check, what) -> int:
        if _is_other_enum(value, kind):
            raise ValueError(f"{what} must be a {kind.__name__} or an id, got {value!r}")
        return check(value, what)

    @classmethod
    def button(cls, button) -> "Usage":
        # Any 0-based id up to the clone's declared button count addresses a button, so this takes a
        # `Button` or a raw `u8`.
        return cls(_native.lib.medius_usage_button(cls._id(button, Button, _u8, "button")))

    @classmethod
    def key(cls, key) -> "Usage":
        return cls(_native.lib.medius_usage_key(cls._id(key, Key, _u8, "key")))

    @classmethod
    def media(cls, media) -> "Usage":
        return cls(_native.lib.medius_usage_media(cls._id(media, MediaKey, _u16, "media")))

    @classmethod
    def pad_button(cls, button) -> "Usage":
        return cls(_native.lib.medius_usage_pad_button(_enum(button, PadButton, "button")))

    @classmethod
    def pad_touch(cls, finger) -> "Usage":
        """A finger's contact with a controller's touchpad."""
        return cls(_native.lib.medius_usage_pad_touch(_enum(finger, PadTouch, "finger")))

    @classmethod
    def key_light(cls, light) -> "Usage":
        """A keyboard's light, lit or dark."""
        return cls(_native.lib.medius_usage_key_light(_enum(light, KeyLight, "light")))

    @property
    def kind(self) -> Class:
        return Class(self._c.kind)

    @property
    def id(self) -> int:
        """The class-specific id: button id, HID keycode, 16-bit Consumer usage, `PadButton` id,
        `PadTouch` id or `KeyLight` usage."""
        return int(self._c.id)

    def __eq__(self, other) -> bool:
        return (
            isinstance(other, Usage)
            and self._c.kind == other._c.kind
            and self._c.id == other._c.id
        )

    def __hash__(self) -> int:
        return hash((int(self._c.kind), int(self._c.id)))

    def __repr__(self) -> str:
        return f"Usage(kind={self.kind.name}, id={self.id})"


class Motion:
    """What `Device.move_axis` moves: a mouse axis by a delta (`Motion.cursor`, `wheel` and `pan`), or
    a controller's axis or finger to a value that stays until its next move (`Motion.stick`,
    `trigger`, `gyro`, `accel` and `finger`)."""

    def __init__(self, c):
        self._c = c

    def _key(self):
        return tuple(getattr(self._c, name) for name, _ in self._c._fields_)

    def __eq__(self, other) -> bool:
        return isinstance(other, Motion) and self._key() == other._key()

    def __hash__(self) -> int:
        return hash(self._key())

    def __repr__(self) -> str:
        kind, *rest = self._key()
        names = [name for name, _ in self._c._fields_[1:]]
        fields = ", ".join(f"{name}={v}" for name, v in zip(names, rest) if v)
        return f"Motion.{MotionKind(kind).name}({fields})"

    @classmethod
    def cursor(cls, dx, dy) -> "Motion":
        return cls(_native.lib.medius_motion_cursor(_i16(dx, "dx"), _i16(dy, "dy")))

    @classmethod
    def wheel(cls, delta) -> "Motion":
        return cls(_native.lib.medius_motion_wheel(_i16(delta, "delta")))

    @classmethod
    def pan(cls, delta) -> "Motion":
        return cls(_native.lib.medius_motion_pan(_i16(delta, "delta")))

    @classmethod
    def stick(cls, stick: PadStick, x: int, y: int) -> "Motion":
        """Both axes of a stick, as `Device.move_stick` moves them."""
        stick = _enum(stick, PadStick, "stick")
        return cls(_native.lib.medius_motion_stick(stick, _i32(x, "x"), _i32(y, "y")))

    @classmethod
    def trigger(cls, trigger: PadTrigger, value: int) -> "Motion":
        """A trigger's pull, as `Device.move_trigger` moves it."""
        trigger = _enum(trigger, PadTrigger, "trigger")
        return cls(_native.lib.medius_motion_trigger(trigger, _i32(value, "value")))

    @classmethod
    def gyro(cls, x: int, y: int, z: int) -> "Motion":
        """The gyro, as `Device.move_gyro` moves it."""
        return cls(_native.lib.medius_motion_gyro(_i32(x, "x"), _i32(y, "y"), _i32(z, "z")))

    @classmethod
    def accel(cls, x: int, y: int, z: int) -> "Motion":
        """The accelerometer, as `Device.move_accel` moves it."""
        return cls(_native.lib.medius_motion_accel(_i32(x, "x"), _i32(y, "y"), _i32(z, "z")))

    @classmethod
    def finger(cls, finger: PadTouch, x: int, y: int) -> "Motion":
        """An injected finger's position, as `Device.move_finger` moves it."""
        finger = _enum(finger, PadTouch, "finger")
        return cls(_native.lib.medius_motion_finger(finger, *_finger_at(x, y)))


class LockTarget:
    """What a lock weighs, or one end of a transform: a mouse axis (`LockTarget.x/y/wheel/pan`), a
    momentary usage (`LockTarget.usage`), or anything on a controller that has a number
    (`LockTarget.pad_axis/pad_motion/pad_touch_axis/pad_output`). `LockTargetKind` gives each one's
    range."""

    def __init__(self, c):
        self._c = c

    @classmethod
    def x(cls) -> "LockTarget":
        return cls(_native.lib.medius_lock_target_axis(int(LockTargetKind.X)))

    @classmethod
    def y(cls) -> "LockTarget":
        return cls(_native.lib.medius_lock_target_axis(int(LockTargetKind.Y)))

    @classmethod
    def wheel(cls) -> "LockTarget":
        return cls(_native.lib.medius_lock_target_axis(int(LockTargetKind.WHEEL)))

    @classmethod
    def pan(cls) -> "LockTarget":
        return cls(_native.lib.medius_lock_target_axis(int(LockTargetKind.PAN)))

    @classmethod
    def axis(cls, axis) -> "LockTarget":
        """An axis target from an `Axis`; the four axis kinds share its wire values."""
        return cls(_native.lib.medius_lock_target_axis(int(_enum(axis, Axis, "axis"))))

    @classmethod
    def usage(cls, usage: "Usage") -> "LockTarget":
        return cls(_native.lib.medius_lock_target_usage(_as_usage(usage)._c))

    @classmethod
    def button(cls, button) -> "LockTarget":
        return cls.usage(Usage.button(button))

    @classmethod
    def key(cls, key) -> "LockTarget":
        return cls.usage(Usage.key(key))

    @classmethod
    def media(cls, media) -> "LockTarget":
        return cls.usage(Usage.media(media))

    @classmethod
    def pad_button(cls, button) -> "LockTarget":
        return cls.usage(Usage.pad_button(button))

    @classmethod
    def pad_touch(cls, finger) -> "LockTarget":
        return cls.usage(Usage.pad_touch(finger))

    @classmethod
    def key_light(cls, light) -> "LockTarget":
        """A keyboard's light, lit or dark."""
        return cls.usage(Usage.key_light(light))

    @classmethod
    def pad_axis(cls, axis) -> "LockTarget":
        """A controller's stick axis or trigger."""
        return cls(_native.lib.medius_lock_target_pad_axis(_enum(axis, PadAxis, "axis")))

    @classmethod
    def pad_motion(cls, axis) -> "LockTarget":
        """A controller's gyro or accelerometer axis."""
        return cls(_native.lib.medius_lock_target_pad_motion(_enum(axis, PadMotion, "axis")))

    @classmethod
    def pad_touch_axis(cls, axis) -> "LockTarget":
        """One axis of a finger's position."""
        return cls(
            _native.lib.medius_lock_target_pad_touch_axis(_enum(axis, PadTouchAxis, "axis"))
        )

    @classmethod
    def pad_output(cls, output) -> "LockTarget":
        """What the game sends a controller, from a `PadOutput`."""
        output = _pad_output(output)
        if output <= PadOutput.MOTOR_RIGHT_TRIGGER:
            return cls.pad_motor(int(output))
        if output <= PadOutput.HAPTIC_RIGHT:
            return cls.pad_haptic(int(output))
        if output <= PadOutput.EFFECT_RIGHT:
            return cls.pad_effect(output - PadOutput.EFFECT_LEFT)
        return cls.pad_light(int(output))

    @classmethod
    def pad_motor(cls, motor) -> "LockTarget":
        """A controller's motor."""
        return cls(_native.lib.medius_lock_target_pad_motor(_enum(motor, PadMotor, "motor")))

    @classmethod
    def pad_haptic(cls, haptic) -> "LockTarget":
        """A controller's haptic."""
        return cls(_native.lib.medius_lock_target_pad_haptic(_enum(haptic, PadHaptic, "haptic")))

    @classmethod
    def pad_effect(cls, trigger) -> "LockTarget":
        """The effect on a controller's trigger, from a `PadTrigger`."""
        return cls(_native.lib.medius_lock_target_pad_effect(_enum(trigger, PadTrigger, "trigger")))

    @classmethod
    def pad_light(cls, light) -> "LockTarget":
        """A controller's light."""
        return cls(_native.lib.medius_lock_target_pad_light(_enum(light, PadLight, "light")))

    @property
    def kind(self) -> LockTargetKind:
        return LockTargetKind(self._c.kind)

    @property
    def input(self) -> Optional["Usage"]:
        """The usage, when `kind` is `USAGE`; `None` for any other kind."""
        if self._c.kind == int(LockTargetKind.USAGE):
            return Usage(_native.MediusUsage(kind=self._c.usage.kind, id=self._c.usage.id))
        return None

    @property
    def pad(
        self,
    ) -> Optional[
        Union[PadAxis, PadMotion, PadMotor, PadHaptic, PadTouchAxis, PadLight, PadTrigger]
    ]:
        """The controller's control, when `kind` is one of the `PAD_*` kinds, with a `PadTrigger` for an
        effect; `None` for any other kind."""
        control = {
            LockTargetKind.PAD_AXIS: PadAxis,
            LockTargetKind.PAD_MOTION: PadMotion,
            LockTargetKind.PAD_MOTOR: PadMotor,
            LockTargetKind.PAD_HAPTIC: PadHaptic,
            LockTargetKind.PAD_TOUCH_AXIS: PadTouchAxis,
            LockTargetKind.PAD_LIGHT: PadLight,
            LockTargetKind.PAD_EFFECT: PadTrigger,
        }.get(self.kind)
        return control(self._c.id) if control else None

    def _key(self):
        return (self.kind, self.input, self.pad)

    def __eq__(self, other) -> bool:
        return isinstance(other, LockTarget) and self._key() == other._key()

    def __hash__(self) -> int:
        return hash(self._key())

    def __repr__(self) -> str:
        control = self.input or (self.pad.name if self.pad is not None else None)
        return f"LockTarget({self.kind.name}{'' if control is None else f', {control}'})"


class ClipSource:
    """What fires a `ClipTrigger`. `ClipTrigger` also takes the control itself, or a
    `BusEventKind`."""

    def __init__(self, c):
        self._c = c

    @classmethod
    def usage(cls, usage: "Usage") -> "ClipSource":
        """A native button, key, media usage, controller button or finger, or a keyboard's light."""
        return cls(_native.lib.medius_clip_source_usage(_as_usage(usage)._c))

    @classmethod
    def axis(cls, axis: Axis) -> "ClipSource":
        """A mouse axis, by its counts in one native report."""
        return cls(_native.lib.medius_clip_source_axis(_enum(axis, Axis, "axis")))

    @classmethod
    def pad_axis(cls, axis: PadAxis) -> "ClipSource":
        """A stick axis or trigger."""
        return cls(_native.lib.medius_clip_source_pad_axis(_enum(axis, PadAxis, "axis")))

    @classmethod
    def pad_motion(cls, axis: PadMotion) -> "ClipSource":
        """A gyro or accelerometer axis."""
        return cls(_native.lib.medius_clip_source_pad_motion(_enum(axis, PadMotion, "axis")))

    @classmethod
    def pad_touch_axis(cls, axis: PadTouchAxis) -> "ClipSource":
        """One axis of a finger's position."""
        return cls(
            _native.lib.medius_clip_source_pad_touch_axis(_enum(axis, PadTouchAxis, "axis"))
        )

    @classmethod
    def pad_output(cls, output: Union[PadOutput, PadMotor, PadHaptic, PadLight]) -> "ClipSource":
        """What the game sends a controller: a motor's level, a haptic's loudest sample, an effect's
        strength, the brightest of a colour's red, green and blue, the player lights' mask, the mute
        light's mode or the guide light's brightness."""
        return cls(_native.lib.medius_clip_source_pad_output(_pad_output(output)))

    @classmethod
    def bus(cls, kind: BusEventKind) -> "ClipSource":
        """A bus event."""
        return cls(_native.lib.medius_clip_source_bus(_enum(kind, BusEventKind, "kind")))

    @property
    def kind(self) -> ClipSourceKind:
        return ClipSourceKind(self._c.kind)

    @property
    def control(
        self,
    ) -> Union["Usage", Axis, PadAxis, PadMotion, PadTouchAxis, PadOutput, BusEventKind]:
        """The control or bus event, in the type `kind` names."""
        if self.kind == ClipSourceKind.USAGE:
            return _input_copy(self._c.usage)
        control = {
            ClipSourceKind.AXIS: Axis,
            ClipSourceKind.PAD_AXIS: PadAxis,
            ClipSourceKind.PAD_MOTION: PadMotion,
            ClipSourceKind.PAD_TOUCH_AXIS: PadTouchAxis,
            ClipSourceKind.PAD_OUTPUT: PadOutput,
            ClipSourceKind.BUS: BusEventKind,
        }[self.kind]
        return control(self._c.id)

    def _key(self):
        return (self.kind, self.control)

    def __eq__(self, other) -> bool:
        return isinstance(other, ClipSource) and self._key() == other._key()

    def __hash__(self) -> int:
        return hash(self._key())

    def __repr__(self) -> str:
        control = self.control
        return f"ClipSource({control if isinstance(control, Usage) else repr(control)})"


class Capture:
    """How much of each packet to keep."""

    #: Keep the whole packet.
    WHOLE = 0

    @staticmethod
    def first(n: int) -> int:
        """Keep the first `n` bytes; `first(0)` is `WHOLE`."""
        return int(n)


class CatchFilter:
    """One CATCH subscription: what to observe, which direction, and how much of each packet to
    keep.

    `watch` takes a `Usage`, `Button`, `Key`, `MediaKey`, `PadButton`, `PadTouch` or `KeyLight`::

        CatchFilter.watch(Key.A)                      # one key, both edges
        CatchFilter.watch_class(Class.KEY)            # every key and modifier
        CatchFilter.watch_axis(Axis.X)                # one axis
        CatchFilter.all_input()                       # everything the user does

        CatchFilter.watch(PadTouch.FIRST)             # one finger: contact and position
        CatchFilter.watch_pad_axes()                  # sticks and triggers
        CatchFilter.watch_pad_output(PadMotor.LOW)    # what the game sends one motor
        CatchFilter.watch(KeyLight.CAPS_LOCK)         # one of a keyboard's lights

        CatchFilter.traffic_class(TrafficClass.HID_IN)
        CatchFilter.traffic(TrafficClass.VENDOR_BULK, 3).with_capture(16)
        CatchFilter.everything().with_capture(16)

    Each event resolves to its most specific matching entry, which supplies the capture: an exact
    `(class, id)` outranks a class blanket, which outranks `everything()`, and a named direction
    outranks `BOTH`.
    """

    def __init__(self, c):
        self._c = c

    @classmethod
    def watch(cls, usage) -> "CatchFilter":
        """One momentary usage (button, key, media, controller button, finger or keyboard light). A
        finger's events carry its position as well as its contact."""
        return cls(_native.lib.medius_catch_filter_watch(_as_usage(usage)._c))

    @classmethod
    def watch_axis(cls, axis: Axis) -> "CatchFilter":
        """One relative axis."""
        return cls(_native.lib.medius_catch_filter_watch_axis(int(_enum(axis, Axis, "axis"))))

    @classmethod
    def watch_class(cls, input_class: Class) -> "CatchFilter":
        """Every usage in one momentary class."""
        return cls(
            _native.lib.medius_catch_filter_watch_class(
                int(_enum(input_class, Class, "input_class"))
            )
        )

    @classmethod
    def watch_axes(cls) -> "CatchFilter":
        """Every relative axis: X, Y, the wheel and AC Pan."""
        return cls(_native.lib.medius_catch_filter_watch_axes())

    @classmethod
    def watch_pad_axis(cls, axis: PadAxis) -> "CatchFilter":
        """One stick axis or trigger of a controller."""
        return cls(
            _native.lib.medius_catch_filter_watch_pad_axis(int(_enum(axis, PadAxis, "axis")))
        )

    @classmethod
    def watch_pad_axes(cls) -> "CatchFilter":
        """Every stick axis and trigger of a controller."""
        return cls(_native.lib.medius_catch_filter_watch_pad_axes())

    @classmethod
    def watch_pad_motion(cls, axis: PadMotion) -> "CatchFilter":
        """One gyro or accelerometer axis of a controller, on every native report that carries motion."""
        return cls(
            _native.lib.medius_catch_filter_watch_pad_motion(int(_enum(axis, PadMotion, "axis")))
        )

    @classmethod
    def watch_pad_motions(cls) -> "CatchFilter":
        """A controller's whole gyro and accelerometer, on every native report that carries them."""
        return cls(_native.lib.medius_catch_filter_watch_pad_motions())

    @classmethod
    def watch_pad_output(
        cls, output: Union[PadOutput, PadMotor, PadHaptic, PadLight]
    ) -> "CatchFilter":
        """One thing the game sends a controller: a motor, haptic, trigger effect or light."""
        return cls(_native.lib.medius_catch_filter_watch_pad_output(int(_pad_output(output))))

    @classmethod
    def watch_pad_outputs(cls) -> "CatchFilter":
        """Everything the game sends a controller."""
        return cls(_native.lib.medius_catch_filter_watch_pad_outputs())

    @classmethod
    def all_input(cls) -> List["CatchFilter"]:
        """All eight input classes: everything `Device.input_events` can report."""
        buf = (_native.MediusCatchFilter * _native.MEDIUS_ALL_INPUT_FILTERS)()
        _native.lib.medius_catch_filter_all_input(buf, len(buf))
        return [cls(_native.MediusCatchFilter(f.class_, f.id, f.direction, f.capture)) for f in buf]

    @classmethod
    def traffic(cls, traffic_class: TrafficClass, id: int) -> "CatchFilter":
        """One traffic address: an endpoint, an interface, or a control endpoint number."""
        return cls(
            _native.lib.medius_catch_filter_traffic(
                int(_enum(traffic_class, TrafficClass, "traffic_class")), _u16(id, "id")
            )
        )

    @classmethod
    def traffic_class(cls, traffic_class: TrafficClass) -> "CatchFilter":
        """Every id within one traffic class."""
        return cls(
            _native.lib.medius_catch_filter_traffic_class(
                int(_enum(traffic_class, TrafficClass, "traffic_class"))
            )
        )

    @classmethod
    def everything(cls) -> "CatchFilter":
        """Every class, every id, both directions, whole packets, as one table entry.

        Includes `TrafficClass.VENDOR_BULK`, which can saturate the control link by itself; pair it
        with `with_capture` unless tracing bulk in full.
        """
        return cls(_native.lib.medius_catch_filter_everything())

    def with_direction(self, direction: Direction) -> "CatchFilter":
        """A copy restricted to one direction, sign or edge.

        On a stick, trigger, motion axis or output, `POSITIVE` takes each event with the value above 0,
        and the one that takes it back to 0 or below. `NEGATIVE` is the same below 0."""
        return CatchFilter(
            _native.lib.medius_catch_filter_with_direction(
                self._c, int(_enum(direction, Direction, "direction"))
            )
        )

    def with_capture(self, n: int) -> "CatchFilter":
        """A copy keeping only the first `n` bytes of each packet; 0 keeps the whole packet."""
        return CatchFilter(
            _native.lib.medius_catch_filter_with_capture(self._c, _u8(n, "capture"))
        )

    def on_press(self) -> "CatchFilter":
        """A copy restricted to the press edge."""
        return CatchFilter(_native.lib.medius_catch_filter_on_press(self._c))

    def on_release(self) -> "CatchFilter":
        """A copy restricted to the release edge."""
        return CatchFilter(_native.lib.medius_catch_filter_on_release(self._c))

    def inbound(self) -> "CatchFilter":
        """A copy restricted to traffic from the device to the PC."""
        return CatchFilter(_native.lib.medius_catch_filter_inbound(self._c))

    def outbound(self) -> "CatchFilter":
        """A copy restricted to traffic from the PC to the device."""
        return CatchFilter(_native.lib.medius_catch_filter_outbound(self._c))

    def same_address(self, other: "CatchFilter") -> bool:
        """Whether both have one class, id and direction, whatever their captures."""
        return bool(_native.lib.medius_catch_filter_same_address(self._c, other._c))

    @property
    def catch_class(self) -> Optional[CatchClass]:
        """The class observed, or `None` for the every-class wildcard."""
        if self._c.class_ == _native.MEDIUS_CATCH_CLASS_ANY:
            return None
        return CatchClass(self._c.class_)

    @property
    def id(self) -> Optional[int]:
        """The class-specific id, or `None` for the every-id wildcard."""
        if self._c.id == _native.MEDIUS_CATCH_ID_ANY:
            return None
        return int(self._c.id)

    @property
    def direction(self) -> Direction:
        """The edge, sign or flow this covers."""
        return Direction(self._c.direction)

    @property
    def capture(self) -> int:
        """Bytes kept per event; 0 keeps the whole packet."""
        return int(self._c.capture)

    def _key(self):
        return (int(self._c.class_), int(self._c.id), int(self._c.direction), int(self._c.capture))

    def __eq__(self, other) -> bool:
        return isinstance(other, CatchFilter) and self._key() == other._key()

    def __hash__(self) -> int:
        return hash(self._key())

    def __repr__(self) -> str:
        name = "ANY" if self.catch_class is None else self.catch_class.name
        ident = "ANY" if self.id is None else self.id
        return (
            f"CatchFilter(class={name}, id={ident}, "
            f"direction={self.direction.name}, capture={self.capture})"
        )


@dataclass(frozen=True)
class InputEvent:
    """One decoded input event: a press or release edge, a motion report, or a controller's values."""

    kind: InputKind
    #: When the report arrived, or the box sent the starting state, in the `clock` chip's microseconds.
    ts_us: int
    #: `HOST_CHIP`, or `DEVICE_CHIP` for what a starting state yields and the releases on a bus reset or
    #: a configuration switch.
    clock: ClockDomain
    #: The usage this is an edge on; `None` unless `kind` is `PRESS` or `RELEASE`.
    usage: Optional["Usage"] = None
    #: Relative X this report (right positive); 0 unless `kind` is `MOTION`.
    dx: int = 0
    #: Relative Y this report (down positive); 0 unless `kind` is `MOTION`.
    dy: int = 0
    #: Wheel delta this report (up positive); 0 unless `kind` is `MOTION`.
    dz: int = 0
    #: AC Pan (horizontal-scroll) delta this report (right positive); 0 unless `kind` is `MOTION`.
    pan: int = 0
    #: The sticks and triggers, after one of them changed; `None` unless `kind` is `PAD_AXES`.
    pad_axes: Optional[PadAxisEvent] = None
    #: The gyro and accelerometer; `None` unless `kind` is `PAD_MOTION`.
    pad_motion: Optional[PadMotionEvent] = None
    #: A finger's contact or position; `None` unless `kind` is `PAD_TOUCH`.
    pad_touch: Optional[PadTouchEvent] = None

    @property
    def is_press(self) -> bool:
        return self.kind == InputKind.PRESS

    @property
    def is_release(self) -> bool:
        return self.kind == InputKind.RELEASE


@dataclass(frozen=True)
class Stamped:
    """One event placed on the caller's clock by a `Timeline`."""

    #: When the event happened, on the monotonic scale passed as `now_ns`.
    host_ns: int
    #: The event's box stamp, unwrapped past the 32-bit rollover.
    box_us: int
    #: How much later than the measured floor this event arrived. Jitter, not latency.
    excess_ns: int


def input_event_from_c(c) -> InputEvent:
    kind = InputKind(c.kind)
    edge = kind in (InputKind.PRESS, InputKind.RELEASE)
    return InputEvent(
        kind,
        int(c.ts_us),
        ClockDomain(c.clock),
        _input_copy(c.usage) if edge else None,
        int(c.dx),
        int(c.dy),
        int(c.dz),
        int(c.pan),
        pad_axis_event_from_c(c.pad_axes) if kind == InputKind.PAD_AXES else None,
        pad_motion_event_from_c(c.pad_motion) if kind == InputKind.PAD_MOTION else None,
        pad_touch_event_from_c(c.pad_touch) if kind == InputKind.PAD_TOUCH else None,
    )


def _chip_firmware_from_c(c) -> ChipFirmware:
    try:
        state = ImageState(c.state)
    except ValueError:
        state = ImageState.UNKNOWN
    return ChipFirmware(int(c.major), int(c.minor), int(c.patch), int(c.slot), state)


def firmware_info_from_c(c) -> FirmwareInfo:
    return FirmwareInfo(
        _chip_firmware_from_c(c.device),
        _chip_firmware_from_c(c.host) if c.host_present else None,
        int(c.slot_size),
        bool(c.device_staged),
        bool(c.host_staged),
    )


def version_from_c(c) -> Version:
    return Version(
        c.proto_ver, c.fw_major, c.fw_minor, c.fw_patch, bytes(c.mac), _cstr(c.name)
    )


def version_to_c(v) -> "_native.MediusVersion":
    mac = bytes(v.mac).ljust(6, b"\x00")[:6]
    return _native.MediusVersion(
        v.proto_ver,
        v.fw_major,
        v.fw_minor,
        v.fw_patch,
        (_native.u8 * 6)(*mac),
        v.name.encode("utf-8")[: _native.MEDIUS_MAX_NAME - 1],
    )


def health_from_c(c) -> Health:
    return Health(
        bool(c.link_up),
        bool(c.mouse_attached),
        bool(c.clone_configured),
        bool(c.injection_active),
        bool(c.rate_confident),
        bool(c.lock_on),
        bool(c.catch_on),
        bool(c.kbd_attached),
        bool(c.rewrite_on),
        bool(c.patch_on),
        bool(c.transform_on),
        bool(c.pad_attached),
    )


def health_to_c(h) -> "_native.MediusHealth":
    return _native.MediusHealth(
        int(h.link_up),
        int(h.mouse_attached),
        int(h.clone_configured),
        int(h.injection_active),
        int(h.rate_confident),
        int(h.lock_on),
        int(h.catch_on),
        int(h.kbd_attached),
        int(h.rewrite_on),
        int(h.patch_on),
        int(h.transform_on),
        int(h.pad_attached),
    )


def _device_kind(v: int) -> DeviceKind:
    try:
        return DeviceKind(v)
    except ValueError:
        return DeviceKind.UNKNOWN


def device_info_from_c(c) -> DeviceInfo:
    return DeviceInfo(
        c.vid,
        c.pid,
        c.bcd_device,
        c.bcd_usb,
        bool(c.has_serial),
        bool(c.has_bos),
        _device_kind(c.kind),
        _cstr(c.product),
    )


def device_info_to_c(m) -> "_native.MediusDeviceInfo":
    return _native.MediusDeviceInfo(
        m.vid,
        m.pid,
        m.bcd_device,
        m.bcd_usb,
        int(m.has_serial),
        int(m.has_bos),
        int(_enum(m.kind, DeviceKind, "kind")),
        m.product.encode("utf-8")[: _native.MEDIUS_MAX_PRODUCT - 1],
    )


def port_from_c(c) -> PortInfo:
    serial = _cstr(c.serial) if c.has_serial else None
    return PortInfo(_cstr(c.path), c.vid, c.pid, serial)


def box_from_c(c) -> BoxInfo:
    device = device_info_from_c(c.device) if c.has_device else None
    return BoxInfo(port_from_c(c.port), version_from_c(c.version), device)


def mouse_caps_from_c(c) -> MouseCaps:
    return MouseCaps(
        c.n_buttons,
        bool(c.has_x),
        bool(c.has_y),
        bool(c.has_wheel),
        bool(c.pan),
        bool(c.has_report_id),
        c.n_hid,
    )


def mouse_caps_to_c(m) -> "_native.MediusMouseCaps":
    return _native.MediusMouseCaps(
        m.n_buttons,
        int(m.has_x),
        int(m.has_y),
        int(m.has_wheel),
        int(m.pan),
        int(m.has_report_id),
        m.n_hid,
    )


def kbd_caps_from_c(c) -> KbdCaps:
    return KbdCaps(
        c.n_keys,
        bool(c.nkro),
        bool(c.has_consumer),
        bool(c.has_system),
        bool(c.has_report_id),
        c.lights,
    )


def kbd_caps_to_c(k) -> "_native.MediusKbdCaps":
    return _native.MediusKbdCaps(
        k.n_keys,
        int(k.nkro),
        int(k.has_consumer),
        int(k.has_system),
        int(k.has_report_id),
        k.lights,
    )


def pad_caps_from_c(c) -> PadCaps:
    return PadCaps(PadKind(c.kind), c.buttons, c.axes, c.motion, c.touch, c.outputs)


def pad_caps_to_c(p) -> "_native.MediusPadCaps":
    return _native.MediusPadCaps(
        int(_enum(p.kind, PadKind, "kind")), p.buttons, p.axes, p.motion, p.touch, p.outputs
    )


def caps_from_c(c) -> Caps:
    return Caps(
        mouse_caps_from_c(c.mouse),
        kbd_caps_from_c(c.keyboard),
        bool(c.mouse_change_driven),
        bool(c.kbd_change_driven),
        pad_caps_from_c(c.pad),
    )


def caps_to_c(c) -> "_native.MediusCaps":
    return _native.MediusCaps(
        mouse_caps_to_c(c.mouse),
        kbd_caps_to_c(c.keyboard),
        int(c.mouse_change_driven),
        int(c.kbd_change_driven),
        pad_caps_to_c(c.pad),
    )


def rate_from_c(c) -> Rate:
    return Rate(c.native_period_us, c.poll_period_us, bool(c.confident), bool(c.change_driven))


def rate_to_c(r) -> "_native.MediusRate":
    return _native.MediusRate(
        r.native_period_us, r.poll_period_us, int(r.confident), int(r.change_driven)
    )


def stats_from_c(c) -> Stats:
    return Stats(
        c.inject_emits,
        c.tx_drops,
        c.tx_merges,
        c.tx_maxdepth,
        c.tx_wedges,
        c.wakeups,
        c.reset_count,
        c.config_count,
        c.link_rx_drops,
        c.host_rx_drops,
        c.relay_drops,
        c.session,
        c.host_restarts,
        c.audio_in_drops,
        c.audio_out_drops,
    )


def stats_to_c(s) -> "_native.MediusStats":
    return _native.MediusStats(
        s.inject_emits,
        s.tx_drops,
        s.tx_merges,
        s.tx_maxdepth,
        s.tx_wedges,
        s.wakeups,
        s.reset_count,
        s.config_count,
        s.link_rx_drops,
        s.host_rx_drops,
        s.relay_drops,
        s.session,
        s.host_restarts,
        s.audio_in_drops,
        s.audio_out_drops,
    )


def catch_filter_from_c(c) -> CatchFilter:
    # Copy: a filter must outlive the state buffer it was read from.
    return CatchFilter(_native.MediusCatchFilter(c.class_, c.id, c.direction, c.capture))


def clock_estimate_from_c(c) -> ClockEstimate:
    age = None if c.age_ms == _native.MEDIUS_CLOCK_AGE_NONE else int(c.age_ms)
    rate = None if c.rate_ppb == _native.MEDIUS_CLOCK_RATE_NONE else int(c.rate_ppb)
    return ClockEstimate(int(c.offset_us), rate, int(c.delay_us), age)


def clock_estimate_to_c(e) -> "_native.MediusClockEstimate":
    age = _native.MEDIUS_CLOCK_AGE_NONE if e.age_ms is None else int(e.age_ms)
    rate = _native.MEDIUS_CLOCK_RATE_NONE if e.rate_ppb is None else int(e.rate_ppb)
    return _native.MediusClockEstimate(e.offset_us, rate, e.delay_us, age)


def catch_state_from_c(c) -> CatchState:
    n = min(int(c.n), _native.MEDIUS_MAX_CATCH_ENTRIES)
    entries = [
        CatchEntry(catch_filter_from_c(c.entries[i].filter), int(c.entries[i].dropped))
        for i in range(n)
    ]
    return CatchState(bool(c.table_full), int(c.dropped), clock_estimate_from_c(c.clock), entries)


def catch_state_to_c(s) -> "_native.MediusCatchState":
    c = _native.MediusCatchState()
    c.table_full = 1 if s.table_full else 0
    c.dropped = s.dropped
    c.clock = clock_estimate_to_c(s.clock)
    n = min(len(s.entries), _native.MEDIUS_MAX_CATCH_ENTRIES)
    c.n = n
    for i in range(n):
        c.entries[i] = _native.MediusCatchEntry(s.entries[i].filter._c, s.entries[i].dropped)
    return c


def imperfect_from_c(c) -> ImperfectStatus:
    return ImperfectStatus(bool(c.allowed), bool(c.over_capacity), bool(c.clone_imperfect))


def imperfect_to_c(i) -> "_native.MediusImperfectStatus":
    return _native.MediusImperfectStatus(
        int(i.allowed), int(i.over_capacity), int(i.clone_imperfect)
    )


# Advanced control layer (§3.14).
def _fixed_bytes(dst, src: bytes, cap: int, what: str) -> int:
    if len(src) > cap:
        raise ValueError(f"{what} is {len(src)} bytes, over the {cap}-byte ABI limit")
    for i, byte in enumerate(src):
        dst[i] = byte
    return len(src)


# A match or mask crosses with its whole length but only as many bytes as the array holds, so one
# longer than the array comes back as the library's status.
def _match_field(dst, src: bytes, what: str) -> int:
    for i, byte in enumerate(src[: len(dst)]):
        dst[i] = byte
    return _u16(len(src), what)


def setup_to_c(s) -> "_native.MediusSetup":
    return _native.MediusSetup(
        _u8(s.request_type, "request_type"),
        _u8(s.request, "request"),
        _u16(s.value, "value"),
        _u16(s.index, "index"),
        _u16(s.length, "length"),
    )


def transfer_outcome_from_c(c, reply) -> TransferOutcome:
    try:
        status = TransferStatus(c.status)
    except ValueError:
        status = int(c.status)
    try:
        stage = TransferStage(c.stage)
    except ValueError:
        stage = int(c.stage)
    return TransferOutcome(status, stage, bytes(reply[: min(int(c.len), len(reply))]))


def rewrite_rule_to_c(r) -> "_native.MediusRewriteRule":
    c = _native.MediusRewriteRule()
    c.class_ = int(_enum(r.rewrite_class, RewriteClass, "rewrite_class"))
    c.id = _u16(r.id, "id")
    c.direction = int(_enum(r.direction, Direction, "direction"))
    c.action = int(_enum(r.action, RewriteAction, "action"))
    c.offset = _u16(r.offset, "offset")
    c.match_len = _match_field(c.match_bytes, _as_bytes(r.match_bytes, "match_bytes"), "match_bytes")
    c.mask_len = _match_field(c.mask, _as_bytes(r.mask, "mask"), "mask")
    c.payload_len = _fixed_bytes(
        c.payload, _as_bytes(r.payload, "payload"), _native.MEDIUS_MAX_DEV_PAYLOAD, "payload"
    )
    return c


def rewrite_rule_from_c(c) -> RewriteRule:
    ml = min(int(c.match_len), _native.MEDIUS_MAX_REWRITE_MATCH)
    msl = min(int(c.mask_len), _native.MEDIUS_MAX_REWRITE_MATCH)
    pl = min(int(c.payload_len), _native.MEDIUS_MAX_DEV_PAYLOAD)
    return RewriteRule(
        RewriteClass(c.class_),
        int(c.id),
        Direction(c.direction),
        RewriteAction(c.action),
        int(c.offset),
        bytes(c.match_bytes[:ml]),
        bytes(c.mask[:msl]),
        bytes(c.payload[:pl]),
    )


def rewrite_entry_from_c(c) -> RewriteEntry:
    return RewriteEntry(
        RewriteClass(c.class_),
        int(c.id),
        Direction(c.direction),
        RewriteAction(c.action),
        int(c.match_len),
        int(c.offset),
        int(c.payload_len),
        int(c.hits),
    )


def rewrite_table_from_c(c) -> RewriteTable:
    n = min(int(c.n), _native.MEDIUS_MAX_REWRITE_ENTRIES)
    entries = [rewrite_entry_from_c(c.entries[i]) for i in range(n)]
    return RewriteTable(bool(c.table_full), int(c.generation), entries)


def patch_to_c(p) -> "_native.MediusPatch":
    c = _native.MediusPatch()
    c.section = int(_enum(p.section, PatchSection, "section"))
    c.cfg = _u8(p.cfg, "cfg")
    c.index = _u8(p.index, "index")
    c.offset = _u16(p.offset, "offset")
    c.len = _fixed_bytes(c.bytes, _as_bytes(p.bytes, "bytes"), _native.MEDIUS_MAX_DEV_PAYLOAD, "bytes")
    return c


def patch_from_c(c) -> Patch:
    n = min(int(c.len), _native.MEDIUS_MAX_DEV_PAYLOAD)
    return Patch(
        PatchSection(c.section), int(c.cfg), int(c.index), int(c.offset), bytes(c.bytes[:n])
    )


def patch_entry_from_c(c) -> PatchEntry:
    return PatchEntry(
        PatchSection(c.section), int(c.cfg), int(c.index), int(c.offset), int(c.len)
    )


def patch_set_from_c(c) -> PatchSet:
    n = min(int(c.n), _native.MEDIUS_MAX_PATCH_ENTRIES)
    entries = [patch_entry_from_c(c.entries[i]) for i in range(n)]
    return PatchSet(
        bool(c.applied), bool(c.pending), bool(c.refused), bool(c.table_full), entries
    )


def transform_to_c(t) -> "_native.MediusTransform":
    c = _native.MediusTransform()
    c.op = int(_enum(t.op, TransformOp, "op"))
    c.source = _as_lock_target(t.source)._c
    c.dest = _as_lock_target(t.dest)._c
    c.level = _i32(t.level, "level")
    c.amount = _i32(t.amount, "amount")
    return c


def transform_from_c(c) -> Transform:
    return Transform(
        TransformOp(c.op),
        lock_target_from_c(c.source),
        lock_target_from_c(c.dest),
        int(c.level),
        int(c.amount),
    )


def transforms_from_c(c) -> Transforms:
    n = min(int(c.n), _native.MEDIUS_MAX_TRANSFORM_ENTRIES)
    entries = [transform_from_c(c.entries[i]) for i in range(n)]
    return Transforms(bool(c.table_full), entries)


def emit_pace_status_from_c(c) -> EmitPaceStatus:
    mode = EmitMode(c.mode)
    return EmitPaceStatus(
        EmitPace(mode, c.fixed_hz),
        c.resolved_hz,
        c.force_hz or None,
        c.advertised_hz,
        bool(c.force_active),
    )


def render_status_from_c(c) -> RenderStatus:
    return RenderStatus(RenderMode(c.mode), bool(c.full), bool(c.ready))


@dataclass
class RenderStatus:
    """Render mode, whether native motion is rendered, and whether the real device's profile
    is learned."""

    mode: "RenderMode"
    full: bool = False
    ready: bool = False


def spread_status_from_c(c) -> "SpreadStatus":
    return SpreadStatus(c.percent, c.span_us)


@dataclass
class SpreadStatus:
    """Injection spread: percent of the host's command interval, and the span the box releases
    across."""

    percent: int
    span_us: int = 0


@dataclass
class ClipStatus:
    """Box-side clip ring and playback status (the RESP(CLIP) runtime view)."""

    state: ClipState
    free: int
    total: int
    played: int
    ticks: int
    underruns: int
    overruns: int
    seq_gaps: int
    #: Clip transfers the real device completed.
    xfers: int
    #: Clip transfers that ended otherwise: refused, no reply, no room in the box's queue, or
    #: dropped behind one the real device did not reply to.
    xfer_errs: int
    #: Raw reports and transfers discarded with the imperfect-clone opt-in off.
    gated: int
    #: Buttons, keys, media, controller buttons and fingers the clip holds down. The controller
    #: values and outputs it set aren't listed.
    held: List["Usage"] = field(default_factory=list)

    def __post_init__(self) -> None:
        self.held = [_as_usage(u) for u in self.held]

    def is_held(self, usage: "Usage") -> bool:
        usage = _as_usage(usage)
        return any(u == usage for u in self.held)


def clip_status_from_c(c) -> ClipStatus:
    n = min(int(c.held_n), _native.MEDIUS_MAX_USAGES)
    held = [_input_copy(c.held[i]) for i in range(n)]
    return ClipStatus(
        ClipState(c.state),
        c.free,
        c.total,
        c.played,
        c.ticks,
        c.underruns,
        c.overruns,
        c.seq_gaps,
        c.xfers,
        c.xfer_errs,
        c.gated,
        held,
    )


def clip_status_to_c(s) -> "_native.MediusClipStatus":
    c = _native.MediusClipStatus()
    c.state = int(_enum(s.state, ClipState, "state"))
    c.free = s.free
    c.total = s.total
    c.played = s.played
    c.ticks = s.ticks
    c.underruns = s.underruns
    c.overruns = s.overruns
    c.seq_gaps = s.seq_gaps
    c.xfers = s.xfers
    c.xfer_errs = s.xfer_errs
    c.gated = s.gated
    n = min(len(s.held), _native.MEDIUS_MAX_USAGES)
    c.held_n = n
    for i in range(n):
        c.held[i] = _as_usage(s.held[i])._c
    return c


@dataclass
class ClipTrigger:
    """One clip trigger: `on`'s `edge` drives `action`. The box keys triggers by `on`, `edge` and
    `level`'s sign.

    `on` is a `ClipSource`, or what one names: a control enum's member, a `Usage` or a
    `BusEventKind`::

        ClipTrigger(PadAxis.RIGHT_TRIGGER, Edge.PRESS, ClipAction.START, level=30000)
        ClipTrigger(Axis.WHEEL, Edge.PRESS, ClipAction.TOGGLE, level=1, once_per_run=True)
        ClipTrigger(BusEventKind.RESUME, Edge.PRESS, ClipAction.RESTART)
    """

    on: "ClipSource"
    #: A mouse axis or a bus event has one edge: any value names it, and it reads back as `Edge.PRESS`.
    edge: Edge
    action: ClipAction
    #: Hide the control until it's released or comes back from the level. A controller output or a
    #: keyboard's light is hidden from the real device, anything else from the game PC. It does nothing
    #: with `Edge.RELEASE`, and a bus event doesn't take it.
    consume: bool = False
    #: The level a number goes past, with a sign: 16000 is 16000 and up, -16000 is -16000 and down. 0
    #: for a usage or a bus event.
    level: int = 0
    #: Fire on the first of several native reports in a row that reach the level, instead of on each.
    #: For a mouse axis only.
    once_per_run: bool = False

    def __post_init__(self) -> None:
        self.on = _as_clip_source(self.on)


@dataclass
class ClipPacketTrigger:
    """One clip packet trigger, keyed by ``(traffic_class, id, direction, match_bytes, mask)``. A
    traffic packet whose head matches under the mask drives ``action`` on the box's next tick, with
    no host round trip. The other trigger kind is `ClipTrigger`.

    ``traffic_class`` is the surface the packet crosses: any `TrafficClass` but ``BUS`` and
    ``CLIP_TRANSFER``. ``id`` is the interface number for ``HID_IN``, the endpoint number for the
    rest, or `ANY_ID`. ``direction`` is `Direction.BOTH`, or whichever of `Direction.IN` and
    `Direction.OUT` the class carries.

    ``match_bytes`` and ``mask`` are one length, <= `PKT_MATCH_MAX`. A packet matches when
    ``head[i] & mask[i] == match_bytes[i]`` for every match byte; an empty match takes every packet
    on the address. For ``CONTROL`` the head is the 8 setup bytes, then the first 8 bytes of OUT
    data. An ``EMIT`` trigger matches the clip's frames as well as native and injected ones, but not
    the clip's raw reports.

    `ClipHandle.bind_packet` and the box refuse a trigger no packet can match: a match bit outside
    its mask (packet bytes are masked before the compare), or a direction the class never carries.
    ``HID_IN`` and ``EMIT`` flow ``IN``, ``HID_OUT`` flows ``OUT``, the vendor classes and
    ``CONTROL`` carry either, and every class takes ``BOTH``. Match and mask are sent as given.

    The box checks triggers against the packet as it arrived, ahead of the rewrite table and
    independently of it: one packet can fire a trigger and have a `RewriteRule` act on it. Of the
    triggers a packet matches, only the most specific acts: an exact ``id`` over `ANY_ID`, more
    masked bits over fewer, ``IN`` or ``OUT`` over ``BOTH``, then the earlier-bound trigger.

    ``consume`` drops each packet the trigger matches as the top-ranked trigger, ahead of the
    rewrite table. Dropping makes the clone imperfect, so the box holds a consuming trigger only
    under `Device.allow_imperfect_clones`, on any class but ``CONTROL``.

    ``once_per_run`` drives the action on the first of a run of matching packets, so a device
    repeating a held state every poll fires once per hold; the release is a second trigger matching
    the released bytes. A run needs one stream: a class other than ``CONTROL``, a concrete ``id``,
    and ``IN`` or ``OUT``. The first ``selector_len`` match bytes select the stream within that
    address (a report ID); the rest are the condition. So ``selector_len`` is below the match
    length, and the mask past it has >=1 bit set: a condition every packet of the stream meets
    would make a run that never ends.

    ``hits`` counts packets matched as the top-ranked trigger since bind or overwrite (saturating),
    read back by `ClipHandle.query_config`. `ClipHandle.bind_packet` does not send it; a value
    outside 0..65535 is a `ValueError` there as anywhere.
    """

    #: The ``id`` that addresses every interface or endpoint of the class.
    ANY_ID = _native.MEDIUS_CATCH_ID_ANY

    traffic_class: TrafficClass
    id: int
    direction: Direction
    action: ClipAction
    match_bytes: bytes = b""
    mask: bytes = b""
    consume: bool = False
    once_per_run: bool = False
    selector_len: int = 0
    hits: int = 0


@dataclass
class ClipSettings:
    """Clip configuration from RESP(CLIP): autolock, loop/retain, finalized and packet triggers.
    `Device.query_clip_triggers` reads the other trigger kind."""

    autolock: List[Blanket] = field(default_factory=list)
    loop: bool = False
    retain: bool = False
    finalized: bool = False
    ride: bool = False
    #: Packet triggers in box order, each with its ``hits``.
    packet_triggers: List[ClipPacketTrigger] = field(default_factory=list)


def blanket_bits(groups, name) -> int:
    bits = 0
    for b in groups:
        bits |= 1 << _enum(b, Blanket, name)
    return bits


def _clip_packet_key_to_c(t) -> "_native.MediusClipPacketTrigger":
    c = _native.MediusClipPacketTrigger()
    c.class_ = int(_enum(t.traffic_class, TrafficClass, "traffic_class"))
    c.id = _u16(t.id, "id")
    c.direction = int(_enum(t.direction, Direction, "direction"))
    c.match_len = _match_field(c.match_bytes, _as_bytes(t.match_bytes, "match_bytes"), "match_bytes")
    c.mask_len = _match_field(c.mask, _as_bytes(t.mask, "mask"), "mask")
    return c


def clip_packet_trigger_to_c(t, key_only: bool = False) -> "_native.MediusClipPacketTrigger":
    """`t` as its C mirror; with `key_only`, the key `ClipHandle.unbind_packet` reads and zeros."""
    c = _clip_packet_key_to_c(t)
    if key_only:
        return c
    c.action = int(_enum(t.action, ClipAction, "action"))
    c.consume = 1 if t.consume else 0
    c.once_per_run = 1 if t.once_per_run else 0
    c.selector_len = _u8(t.selector_len, "selector_len")
    c.hits = _u16(t.hits, "hits")
    return c


def clip_packet_trigger_from_c(c) -> ClipPacketTrigger:
    ml = min(int(c.match_len), _native.MEDIUS_MAX_PKT_MATCH)
    msl = min(int(c.mask_len), _native.MEDIUS_MAX_PKT_MATCH)
    return ClipPacketTrigger(
        TrafficClass(c.class_),
        int(c.id),
        Direction(c.direction),
        ClipAction(c.action),
        bytes(c.match_bytes[:ml]),
        bytes(c.mask[:msl]),
        bool(c.consume),
        bool(c.once_per_run),
        int(c.selector_len),
        int(c.hits),
    )


def clip_trigger_to_c(t) -> "_native.MediusClipTrigger":
    return _native.MediusClipTrigger(
        _as_clip_source(t.on)._c,
        _i32(t.level, "level"),
        int(_enum(t.edge, Edge, "edge")),
        int(_enum(t.action, ClipAction, "action")),
        1 if t.consume else 0,
        1 if t.once_per_run else 0,
    )


def clip_triggers_from_c(c) -> List[ClipTrigger]:
    return [
        ClipTrigger(
            ClipSource(
                _native.MediusClipSource(
                    t.on.kind, _native.MediusUsage(t.on.usage.kind, t.on.usage.id), t.on.id
                )
            ),
            Edge(t.edge),
            ClipAction(t.action),
            bool(t.consume),
            int(t.level),
            bool(t.once_per_run),
        )
        for t in c.entries[: int(c.n)]
    ]


def clip_triggers_to_c(triggers) -> "_native.MediusClipTriggers":
    c = _native.MediusClipTriggers()
    c.n = min(len(triggers), _native.MEDIUS_CLIP_TRIG_MAX)
    for i, t in enumerate(triggers[: c.n]):
        c.entries[i] = clip_trigger_to_c(t)
    return c


def clip_settings_from_c(c) -> ClipSettings:
    packet_n = min(int(c.packet_n), _native.MEDIUS_CLIP_PKT_TRIG_MAX)
    packet_triggers = [clip_packet_trigger_from_c(c.packet_triggers[i]) for i in range(packet_n)]
    return ClipSettings(
        [b for b in Blanket if c.autolock_bits >> b & 1],
        bool(c.loop_),
        bool(c.retain),
        bool(c.finalized),
        bool(c.ride),
        packet_triggers,
    )


def clip_settings_to_c(s) -> "_native.MediusClipSettings":
    c = _native.MediusClipSettings()
    c.autolock_bits = blanket_bits(s.autolock, "autolock")
    c.loop_ = 1 if s.loop else 0
    c.retain = 1 if s.retain else 0
    c.finalized = 1 if s.finalized else 0
    c.ride = 1 if s.ride else 0
    packet_n = min(len(s.packet_triggers), _native.MEDIUS_CLIP_PKT_TRIG_MAX)
    c.packet_n = packet_n
    for i in range(packet_n):
        c.packet_triggers[i] = clip_packet_trigger_to_c(s.packet_triggers[i])
    return c


def counters_from_c(c) -> Counters:
    return Counters(c.frames_tx, c.frames_rx, c.crc_drops, c.reconnects, c.restarts)


def _input_copy(c) -> Usage:
    return Usage(_native.MediusUsage(kind=c.kind, id=c.id))


def lock_target_from_c(c) -> LockTarget:
    return LockTarget(
        _native.MediusLockTarget(
            kind=c.kind, usage=_native.MediusUsage(kind=c.usage.kind, id=c.usage.id), id=c.id
        )
    )


def bearing_from_c(c) -> Bearing:
    ms = int(c.window_ms)
    return Bearing(ms if ms else None, BearingMode(c.mode))


def lock_entry_from_c(c) -> LockEntry:
    return LockEntry(
        lock_target_from_c(c.target), bool(c.is_blanket), Direction(c.direction), int(c.scale)
    )


def locks_from_c(c) -> Locks:
    n = min(int(c.n), _native.MEDIUS_MAX_LOCKS)
    return Locks([lock_entry_from_c(c.entries[i]) for i in range(n)])


def locks_to_c(locks) -> "_native.MediusLocks":
    c = _native.MediusLocks()
    n = min(len(locks.entries), _native.MEDIUS_MAX_LOCKS)
    c.n = n
    for i in range(n):
        e = locks.entries[i]
        c.entries[i] = _native.MediusLockEntry(
            target=_as_lock_target(e.target)._c,
            is_blanket=bool(e.is_blanket),
            direction=int(_enum(e.direction, Direction, f"entries[{i}].direction")),
            scale=_i16(e.scale, f"entries[{i}].scale"),
        )
    return c


def motion_event_to_c(e) -> "_native.MediusMotionEvent":
    return _native.MediusMotionEvent(e.dx, e.dy, e.dz, e.pan)


def usage_snapshot_to_c(s) -> "_native.MediusUsageEvent":
    c = _native.MediusUsageEvent()
    c.class_ = int(_enum(s.cls, Class, "cls"))
    c.direction = int(_enum(s.direction, Direction, "direction"))
    n = min(len(s.usages), _native.MEDIUS_MAX_USAGES)
    c.n = n
    for idx in range(n):
        c.usages[idx] = s.usages[idx]._c
    return c


def traffic_event_to_c(t) -> "_native.MediusTrafficEvent":
    c = _native.MediusTrafficEvent()
    c.class_ = int(_enum(t.catch_class, CatchClass, "catch_class"))
    c.id = _u16(t.id, "id")
    c.direction = int(_enum(t.direction, Direction, "direction"))
    c.flags = _u8(t.flags, "flags")
    c.true_len = _u16(t.true_len, "true_len")
    raw = _as_bytes(t.bytes, "bytes")[: _native.MEDIUS_MAX_TRAFFIC_BYTES]
    c.len = len(raw)
    for i, b in enumerate(raw):
        c.bytes[i] = b
    return c


def traffic_event_from_c(c) -> TrafficEvent:
    n = min(int(c.len), _native.MEDIUS_MAX_TRAFFIC_BYTES)
    return TrafficEvent(
        CatchClass(c.class_),
        int(c.id),
        Direction(c.direction),
        int(c.flags),
        int(c.true_len),
        bytes(c.bytes[:n]),
    )


def pad_axis_event_from_c(c) -> PadAxisEvent:
    return PadAxisEvent(
        c.left_x, c.left_y, c.right_x, c.right_y, c.left_trigger, c.right_trigger
    )


def pad_axis_event_to_c(e) -> "_native.MediusPadAxisEvent":
    return _native.MediusPadAxisEvent(
        _i16(e.left_x, "left_x"),
        _i16(e.left_y, "left_y"),
        _i16(e.right_x, "right_x"),
        _i16(e.right_y, "right_y"),
        _u16(e.left_trigger, "left_trigger"),
        _u16(e.right_trigger, "right_trigger"),
    )


def pad_motion_event_from_c(c) -> PadMotionEvent:
    return PadMotionEvent(c.gyro_x, c.gyro_y, c.gyro_z, c.accel_x, c.accel_y, c.accel_z)


def pad_motion_event_to_c(e) -> "_native.MediusPadMotionEvent":
    return _native.MediusPadMotionEvent(
        _i32(e.gyro_x, "gyro_x"),
        _i32(e.gyro_y, "gyro_y"),
        _i32(e.gyro_z, "gyro_z"),
        _i32(e.accel_x, "accel_x"),
        _i32(e.accel_y, "accel_y"),
        _i32(e.accel_z, "accel_z"),
    )


def pad_touch_event_from_c(c) -> PadTouchEvent:
    return PadTouchEvent(PadTouch(c.finger), bool(c.down), Touch(c.x, c.y))


def pad_touch_event_to_c(e) -> "_native.MediusPadTouchEvent":
    return _native.MediusPadTouchEvent(
        int(_enum(e.finger, PadTouch, "finger")),
        int(bool(e.down)),
        _u16(e.at.x, "x"),
        _u16(e.at.y, "y"),
    )


def pad_output_event_from_c(c) -> PadOutputEvent:
    output = PadOutput(c.output)
    e = PadOutputEvent(output, c.level)
    if output <= PadOutput.MOTOR_RIGHT_TRIGGER:
        held = c.duration_ms == _native.MEDIUS_PAD_DURATION_NONE
        e.duration_ms = None if held else c.duration_ms
    elif output == PadOutput.LIGHT_COLOUR:
        e.colour = Rgb(c.r, c.g, c.b)
    elif output in (PadOutput.EFFECT_LEFT, PadOutput.EFFECT_RIGHT):
        x = c.effect
        e.effect = PadEffect(PadEffectKind(x.kind), x.start, x.end, x.strength, x.hz, bytes(x.raw))
    return e


def pad_output_event_to_c(e) -> "_native.MediusPadOutputEvent":
    c = _native.MediusPadOutputEvent()
    c.output = int(_pad_output(e.output))
    c.level = _u16(e.level, "level")
    if e.duration_ms is None:
        c.duration_ms = _native.MEDIUS_PAD_DURATION_NONE
    else:
        c.duration_ms = _u16(e.duration_ms, "duration_ms")
    if e.colour is not None:
        c.r, c.g, c.b = (_u8(v, "colour") for v in e.colour)
    if e.effect is not None:
        x = e.effect
        c.effect.kind = int(_enum(x.kind, PadEffectKind, "kind"))
        c.effect.start = _u8(x.start, "start")
        c.effect.end = _u8(x.end, "end")
        c.effect.strength = _u8(x.strength, "strength")
        c.effect.hz = _u8(x.hz, "hz")
        _fixed_bytes(
            c.effect.raw, _as_bytes(x.raw, "raw"), _native.MEDIUS_PAD_EFFECT_BYTES, "raw"
        )
    return c


def decode_catch_event(c) -> CatchEvent:
    kind = CatchEventKind(c.kind)
    clock = ClockDomain(c.clock)
    if kind == CatchEventKind.MOTION:
        m = c.data.motion
        return CatchEvent(kind, MotionEvent(m.dx, m.dy, m.dz, m.pan), c.ts_us, clock)
    if kind == CatchEventKind.TRAFFIC:
        return CatchEvent(kind, traffic_event_from_c(c.data.traffic), c.ts_us, clock)
    if kind == CatchEventKind.PAD_AXES:
        return CatchEvent(kind, pad_axis_event_from_c(c.data.pad_axes), c.ts_us, clock)
    if kind == CatchEventKind.PAD_MOTION:
        return CatchEvent(kind, pad_motion_event_from_c(c.data.pad_motion), c.ts_us, clock)
    if kind == CatchEventKind.PAD_TOUCH:
        return CatchEvent(kind, pad_touch_event_from_c(c.data.pad_touch), c.ts_us, clock)
    if kind == CatchEventKind.PAD_OUTPUT:
        return CatchEvent(kind, pad_output_event_from_c(c.data.pad_output), c.ts_us, clock)
    u = c.data.usages
    n = min(int(u.n), _native.MEDIUS_MAX_USAGES)
    usages = [_input_copy(u.usages[i]) for i in range(n)]
    snap = UsageSnapshot(usages, Class(u.class_), Direction(u.direction))
    return CatchEvent(kind, snap, c.ts_us, clock)


def decode_log_line(c) -> LogLine:
    return LogLine(LogLevel(c.level), _cstr(c.text))
