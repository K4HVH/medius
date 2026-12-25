"""Enumerations mirroring the medius_capi wire values."""

from __future__ import annotations

from enum import IntEnum


class ImageState(IntEnum):
    """The bootloader's state for the image a chip is running (§4.16)."""

    NEW = 0
    PENDING_VERIFY = 1
    VALID = 2
    INVALID = 3
    ABORTED = 4
    UNKNOWN = 0xFF


class UpdateTarget(IntEnum):
    """Which chip a firmware update addresses (§3.13)."""

    DEVICE = 0
    HOST = 1


class Status(IntEnum):
    OK = 0
    ERR_IO = 1
    ERR_NOT_FOUND = 2
    ERR_NO_REPLY = 3
    ERR_BAD_PROTO_VER = 4
    ERR_QUERY_TIMEOUT = 5
    ERR_DISCONNECTED = 6
    ERR_FRAME_TOO_LONG = 7
    ERR_UPDATE = 8
    ERR_INVALID_ARG = 9
    ERR_PANIC = 10
    ERR_UNKNOWN = 11
    ERR_CATCH_TABLE_FULL = 12
    ERR_EMPTY_SUBSCRIPTION = 13
    ERR_CAPTURE_NOT_APPLICABLE = 14
    ERR_NOT_AN_INPUT_FILTER = 15
    ERR_WILDCARD_NOT_INPUT = 16
    ERR_HALF_EDGE_INPUT_FILTER = 17
    ERR_RESERVED_ID = 18
    ERR_RELATIVE_DIRECTION = 19
    ERR_LOCK_SCALE_RANGE = 20
    ERR_LOCK_SCALE_USAGE = 21
    ERR_IMPERFECT_REQUIRED = 22
    ERR_REWRITE_MASK_LENGTH = 23
    ERR_REWRITE_ACTION_CLASS = 24
    ERR_REWRITE_PAYLOAD_TOO_LARGE = 25
    ERR_REWRITE_TABLE_FULL = 26
    ERR_TRANSFORM_OP_FIELDS = 27
    ERR_TRANSFORM_TABLE_FULL = 28
    ERR_RAW_DIRECTION = 29
    ERR_CLIP_FRAME_COUNT = 30
    ERR_CLIP_FRAME_TOO_LONG = 31
    ERR_TRANSFER_DATA = 32
    ERR_CLIP_PACKET_TRIGGER = 33
    ERR_REWRITE_MATCH_TOO_LONG = 34
    ERR_REWRITE_POOL_FULL = 35
    ERR_TRANSFER_TIMEOUT_RANGE = 36
    ERR_TRANSFER_REPLY_INCOMPLETE = 37
    ERR_PORT_BUSY = 38
    ERR_TRANSFORM_VALUE = 39
    ERR_CLIP_TRIGGER = 40


class DeviceKind(IntEnum):
    """The cloned device's primary kind, from its descriptors, or from its first use where those
    can't decide between a mouse and a keyboard (UNKNOWN also with nothing cloned). A mouse or
    keyboard that also presents a controller keeps its kind; `Caps.has_pad` finds the controller."""

    UNKNOWN = 0
    KEYBOARD = 1
    MOUSE = 2
    PAD = 3


class Button(IntEnum):
    LEFT = 0
    RIGHT = 1
    MIDDLE = 2
    SIDE1 = 3
    SIDE2 = 4


class PadButton(IntEnum):
    """A controller button.

    `SOUTH` to `MISC6` are the same buttons on every kind of controller the box knows the layout of. `N1`
    to `N32` are the numbered buttons of a generic controller, whose descriptor doesn't say which one is A.
    `PadCaps.has_button` says which the cloned controller has.
    """

    #: A on an Xbox controller, cross on a PlayStation controller.
    SOUTH = 0
    #: B, or circle.
    EAST = 1
    #: X, or square.
    WEST = 2
    #: Y, or triangle.
    NORTH = 3
    #: View, Create, Share or minus.
    BACK = 4
    #: The Xbox, PS or Home button.
    GUIDE = 5
    #: Menu, Options or plus.
    START = 6
    #: Left stick click.
    LEFT_STICK = 7
    #: Right stick click.
    RIGHT_STICK = 8
    LEFT_SHOULDER = 9
    RIGHT_SHOULDER = 10
    DPAD_UP = 11
    DPAD_DOWN = 12
    DPAD_LEFT = 13
    DPAD_RIGHT = 14
    #: Share on an Xbox Series controller, mute on a DualSense, capture on a Switch Pro.
    MISC1 = 15
    RIGHT_PADDLE1 = 16
    LEFT_PADDLE1 = 17
    RIGHT_PADDLE2 = 18
    LEFT_PADDLE2 = 19
    #: Touchpad click.
    TOUCHPAD = 20
    MISC2 = 21
    MISC3 = 22
    MISC4 = 23
    MISC5 = 24
    MISC6 = 25
    #: Button 1 of a generic controller.
    N1 = 32
    N2 = 33
    N3 = 34
    N4 = 35
    N5 = 36
    N6 = 37
    N7 = 38
    N8 = 39
    N9 = 40
    N10 = 41
    N11 = 42
    N12 = 43
    N13 = 44
    N14 = 45
    N15 = 46
    N16 = 47
    N17 = 48
    N18 = 49
    N19 = 50
    N20 = 51
    N21 = 52
    N22 = 53
    N23 = 54
    N24 = 55
    N25 = 56
    N26 = 57
    N27 = 58
    N28 = 59
    N29 = 60
    N30 = 61
    N31 = 62
    #: Button 32 of a generic controller.
    N32 = 63


class PadAxis(IntEnum):
    """A stick axis or trigger of a controller. Full stick is -32768 to 32767; full trigger is 0 to
    65535."""

    #: Left stick X (right positive).
    LEFT_X = 0
    #: Left stick Y (down positive).
    LEFT_Y = 1
    #: Right stick X (right positive).
    RIGHT_X = 2
    #: Right stick Y (down positive).
    RIGHT_Y = 3
    #: Left trigger (0 at rest).
    LEFT_TRIGGER = 4
    #: Right trigger (0 at rest).
    RIGHT_TRIGGER = 5


class PadMotion(IntEnum):
    """A gyro axis, in thousandths of a degree a second, or an accelerometer axis, in millionths of
    g. A controller lying flat reads about 1,000,000 on `ACCEL_Y`."""

    GYRO_X = 0
    GYRO_Y = 1
    GYRO_Z = 2
    ACCEL_X = 3
    ACCEL_Y = 4
    ACCEL_Z = 5


class PadTouch(IntEnum):
    """A finger on a controller's touchpad."""

    #: First finger, or a Steam Controller's left trackpad.
    FIRST = 0
    #: Second finger, or a Steam Controller's right trackpad.
    SECOND = 1


class PadMotor(IntEnum):
    """A motor of a controller. A level is 0 to 65535."""

    #: The heavy motor.
    LOW = 0
    #: The light motor.
    HIGH = 1
    LEFT_TRIGGER = 2
    RIGHT_TRIGGER = 3


class PadHaptic(IntEnum):
    """A haptic of a controller, driven by audio samples."""

    LEFT = 4
    RIGHT = 5


class PadStick(IntEnum):
    """A stick of a controller, both axes."""

    LEFT = 0
    RIGHT = 1


class PadTrigger(IntEnum):
    """A trigger of a controller: its pull in `Device.move_trigger`, the effect on it in
    `Device.output`."""

    LEFT = 0
    RIGHT = 1


class PadTouchAxis(IntEnum):
    """One axis of a finger's position: an offset from the touchpad's centre, -32768 to 32767 (right
    and down positive), and 0 while the finger is up."""

    FIRST_X = 2
    FIRST_Y = 3
    SECOND_X = 4
    SECOND_Y = 5


class PadLight(IntEnum):
    """A light on a controller."""

    COLOUR = 8
    #: The player lights.
    PLAYER = 9
    #: The mute button's light.
    MUTE = 10
    #: The guide button's light.
    GUIDE = 11


class KeyLight(IntEnum):
    """A light on a keyboard, by its HID LED usage. Any other light is its usage number, 6 to 63:
    `KeyLight(6)`."""

    NUM_LOCK = 1
    CAPS_LOCK = 2
    SCROLL_LOCK = 3
    COMPOSE = 4
    KANA = 5

    @classmethod
    def _missing_(cls, value):
        if not isinstance(value, int) or not 0 < value < 64:
            return None
        light = int.__new__(cls, value)
        light._name_ = f"OTHER_{int(value)}"
        light._value_ = int(value)
        return cls._value2member_map_.setdefault(int(value), light)

    # Python 3.11.0 to 3.11.4 pickle a member by name, which an unnamed usage isn't found by.
    def __reduce_ex__(self, protocol):
        return self.__class__, (self._value_,)


class PadOutput(IntEnum):
    """Anything the game sends a controller."""

    #: The heavy motor.
    MOTOR_LOW = 0
    #: The light motor.
    MOTOR_HIGH = 1
    MOTOR_LEFT_TRIGGER = 2
    MOTOR_RIGHT_TRIGGER = 3
    HAPTIC_LEFT = 4
    HAPTIC_RIGHT = 5
    #: The left trigger's effect.
    EFFECT_LEFT = 6
    #: The right trigger's effect.
    EFFECT_RIGHT = 7
    LIGHT_COLOUR = 8
    #: The player lights.
    LIGHT_PLAYER = 9
    #: The mute button's light.
    LIGHT_MUTE = 10
    #: The guide button's light.
    LIGHT_GUIDE = 11


class PadKind(IntEnum):
    """The kind of controller the clone presents."""

    #: No controller.
    NONE = 0
    #: Xbox One, Xbox Series and licensed controllers.
    GIP = 1
    #: Xbox 360, and controllers in that mode.
    XINPUT = 2
    #: DualSense and DualSense Edge.
    DUAL_SENSE = 3
    #: DualShock 4.
    DS4 = 4
    #: Switch Pro Controller.
    SWITCH_PRO = 5
    #: Steam Controller, 2015 and 2026.
    STEAM = 6
    #: A HID joystick or controller, its buttons numbered `PadButton.N1` on. A kind this build doesn't
    #: know reads as this too, so check `PadCaps.has_button` before using numbered buttons.
    GENERIC = 7


class PadEffectKind(IntEnum):
    """The kind of a `PadEffect` or `TriggerEffect`."""

    #: No resistance.
    OFF = 0
    #: Resistance from `start` to `end`.
    FEEDBACK = 1
    #: Resistance from `start` that gives way at `end`.
    WEAPON = 2
    #: Vibration from `start` to `end`, at `hz`.
    VIBRATION = 3
    #: Any other effect the game set; read `PadEffect.raw`. `Device.output` refuses it.
    OTHER = 255


class Action(IntEnum):
    SOFT_RELEASE = 0
    PRESS = 1
    FORCE_RELEASE = 2


class MoveTiming(IntEnum):
    """Whether a move obeys movement riding and spreading or bypasses them."""

    RIDE = 0
    NOW = 1


class PendingMotion(IntEnum):
    """What a move does to the motion already held for a ride. A move that flushes or discards skips
    spreading."""

    KEEP = 0
    FLUSH = 1
    DISCARD = 2


class ClipState(IntEnum):
    """Box-side clip lifecycle state (`ClipStatus.state`)."""

    IDLE = 0
    PLAYING = 1
    PAUSED = 2
    FAULTED = 3


#: Most edges per clip frame.
CLIP_EDGES_MAX = 8
#: Most raw reports per clip frame.
CLIP_RAW_MAX = 8
#: Most controller moves per clip frame.
CLIP_MOVES_MAX = 16
#: Most outputs per clip frame.
CLIP_OUTPUTS_MAX = 16
#: Most bytes a clip frame encodes to: one CLIP_APPEND payload.
CLIP_ENTRY_MAX = 512
#: Most `ClipTrigger`s the box holds.
CLIP_TRIG_MAX = 32
#: Most `ClipPacketTrigger`s the box holds.
CLIP_PKT_TRIG_MAX = 8
#: Match bytes the box holds across all packet triggers.
CLIP_PKT_MATCH_POOL = 112
#: Most match bytes one packet trigger compares.
PKT_MATCH_MAX = 16
#: Most OUT data one `Device.transfer` carries: one frame less its header.
TRANSFER_OUT_MAX = 501


class Edge(IntEnum):
    """Which edge of a `ClipTrigger`'s source fires it."""

    #: Both edges of a usage, a light or a number. A mouse axis and a bus event have one edge.
    BOTH = 0
    #: A usage pressed or a light lit, or a number that goes past its level.
    PRESS = 1
    #: A usage released or a light dark, or a number that comes back.
    RELEASE = 2


class ClipSourceKind(IntEnum):
    """What a `ClipSource` is, and so what its `control` holds."""

    #: A `Usage`.
    USAGE = 0
    #: An `Axis`.
    AXIS = 1
    #: A `PadAxis`.
    PAD_AXIS = 2
    #: A `PadMotion`.
    PAD_MOTION = 3
    #: A `PadTouchAxis`.
    PAD_TOUCH_AXIS = 4
    #: A `PadOutput`.
    PAD_OUTPUT = 5
    #: A `BusEventKind`.
    BUS = 6


class ClipAction(IntEnum):
    """The clip action a `ClipTrigger` or `ClipPacketTrigger` drives."""

    START = 0
    STOP = 1
    PAUSE = 2
    RESUME = 3
    RESTART = 4
    TOGGLE = 5


class RebootTarget(IntEnum):
    DEVICE_DOWNLOAD = 0
    HOST_DOWNLOAD = 1
    DEVICE_RUN = 2
    HOST_RUN = 3


class EmitMode(IntEnum):
    LEARNED = 0
    INTERVAL = 1
    FIXED = 2


class RenderMode(IntEnum):
    """Motion render texture: OFF is the paced fill; the others render the learned native report
    texture and differ only in the path smoother."""

    OFF = 0
    STOCK = 1
    DESPIKED = 2
    UNSMOOTHED = 3


class LedTarget(IntEnum):
    DEVICE = 0
    HOST = 1
    BOTH = 2


class LedMode(IntEnum):
    AUTO = 0
    OFF = 1
    SOLID = 2
    BLINK = 3


class Direction(IntEnum):
    """The direction byte LOCK, CLIP and CATCH all carry.

    Members are named for axes; `PRESS`/`RELEASE` and `IN`/`OUT` alias the same two values for
    momentary usages and traffic. The class picks the reading.

    `WITH` and `AGAINST` name a sign relative to the bearing (the direction the box is injecting):
    their sign follows the injection, not the axis. They weigh nothing until a bearing is live
    (`Device.set_bearing`), and a momentary usage, which has no bearing, doesn't take them. On
    a controller the bearing is the sign of the value a move set.
    """

    BOTH = 0
    POSITIVE = 1
    NEGATIVE = 2
    WITH = 3
    AGAINST = 4

    @property
    def is_relative(self) -> bool:
        """Whether this direction is measured against the bearing rather than a fixed sign."""
        return self in (Direction.WITH, Direction.AGAINST)


#: A momentary usage going down (`Direction.POSITIVE`).
Direction.PRESS = Direction.POSITIVE
#: A momentary usage coming up (`Direction.NEGATIVE`).
Direction.RELEASE = Direction.NEGATIVE
#: Traffic from the device to the PC (`Direction.POSITIVE`).
Direction.IN = Direction.POSITIVE
#: Traffic from the PC to the device (`Direction.NEGATIVE`).
Direction.OUT = Direction.NEGATIVE


class BearingMode(IntEnum):
    """How the box reads whether native motion runs with or against injected motion."""

    #: Each axis compares its sign against its bearing.
    PER_AXIS = 0
    #: Projects the native delta onto the injected XY vector. One relative scale governs both axes:
    #: the lower of X's and Y's, which is also what reads back. Each stick of a controller does the same.
    VECTOR = 1


#: LOCK scale: keep none of the native value.
LOCK_SCALE_BLOCK = 0
#: LOCK scale: keep all of it, the unweighed default.
LOCK_SCALE_PASS = 100
#: LOCK scale ceiling: 2.55x.
LOCK_SCALE_MAX = 255
#: LOCK scale floor. A negative scale reverses what it keeps: -100 inverts, -50 keeps half, reversed.
#: A momentary usage has nothing to reverse, and takes 0 or more.
LOCK_SCALE_MIN = -255
#: Bearing window before any host sets one, in ms.
BEARING_WINDOW_DEFAULT_MS = 20


class Axis(IntEnum):
    """A relative axis; values are the wire axis ids in CATCH and LOCK entries."""

    X = 0
    Y = 1
    WHEEL = 2
    #: AC Pan (horizontal scroll), a full peer of the wheel.
    PAN = 3


class LockTargetKind(IntEnum):
    """What a `LockTarget` addresses, and the number it goes by."""

    #: The X cursor axis, by its counts in one native report, as the three after it are.
    X = 0
    Y = 1
    WHEEL = 2
    PAN = 3
    #: A button, key, media usage, controller button or finger, down or up, or a keyboard's light, lit
    #: or dark.
    USAGE = 4
    #: A stick axis, -32768 to 32767, or a trigger, 0 to 65535.
    PAD_AXIS = 5
    #: A gyro or accelerometer axis.
    PAD_MOTION = 6
    #: A motor's level, 0 to 65535.
    PAD_MOTOR = 7
    #: The loudest audio sample the game sent a haptic, 0 to 32768.
    PAD_HAPTIC = 8
    #: One axis of a finger's position, -32768 to 32767 from the touchpad's centre.
    PAD_TOUCH_AXIS = 9
    #: A controller's light: the colour's brightest part, 0 to 255, the player lights' mask, the mute
    #: light's mode, 0 to 2, or the guide light's brightness, 0 to 255.
    PAD_LIGHT = 10
    #: The strength of a trigger's effect, 0 to 8.
    PAD_EFFECT = 11


class Blanket(IntEnum):
    AIM = 0
    WHEEL = 1
    BUTTONS = 2
    KEYS = 3
    MEDIA = 4
    #: Every controller button.
    PAD_BUTTONS = 5
    #: Every stick axis and trigger.
    PAD_AXES = 6
    #: Every gyro and accelerometer axis.
    PAD_MOTION = 7
    #: Both fingers on a controller's touchpad, with their positions.
    PAD_TOUCH = 8
    #: Every motor, haptic, trigger effect and light on a controller.
    PAD_OUTPUTS = 9
    #: Every light on a keyboard.
    KEY_LIGHTS = 10


class LogLevel(IntEnum):
    ERROR = 0
    WARN = 1
    INFO = 2
    DEBUG = 3
    VERBOSE = 4


class CatchEventKind(IntEnum):
    MOTION = 0
    USAGES = 1
    TRAFFIC = 2
    PAD_AXES = 3
    PAD_MOTION = 4
    PAD_TOUCH = 5
    PAD_OUTPUT = 6


class CatchClass(IntEnum):
    """What a `CatchFilter` addresses. 0-3 are a mouse's and a keyboard's LOCK and INJECT classes;
    4-11 are byte-oriented traffic; 12-16 are a controller's; 17 is a keyboard's lights."""

    BUTTON = 0
    KEY = 1
    MEDIA = 2
    AXIS = 3
    HID_IN = 4
    HID_OUT = 5
    VENDOR_INTERRUPT = 6
    VENDOR_BULK = 7
    CONTROL = 8
    EMIT = 9
    BUS = 10
    CLIP_TRANSFER = 11
    #: Controller button; `id` is a `PadButton`.
    PAD_BUTTON = 12
    #: Controller stick axis or trigger; `id` is a `PadAxis`. An event carries all six.
    PAD_AXIS = 13
    #: Controller gyro or accelerometer axis; `id` is a `PadMotion`. An event carries all six, on
    #: every native report with motion.
    PAD_MOTION = 14
    #: Finger on a controller's touchpad, its contact and its position; `id` is a `PadTouch`.
    PAD_TOUCH = 15
    #: Anything the game sends the controller; `id` is a `PadOutput`.
    PAD_OUTPUT = 16
    #: A keyboard's light, where held means lit; `id` is a `KeyLight`.
    KEY_LIGHT = 17

    def is_input(self) -> bool:
        """A parsed-input class: it arrives decoded with no packet, so capture does not apply."""
        return self <= CatchClass.AXIS or CatchClass.PAD_BUTTON <= self <= CatchClass.PAD_TOUCH

    def is_traffic(self) -> bool:
        """One of the eight byte-oriented traffic classes."""
        return CatchClass.HID_IN <= self <= CatchClass.CLIP_TRANSFER


class TrafficClass(IntEnum):
    """The byte-oriented part of the catch address space, for the `traffic` constructors."""

    HID_IN = 4
    HID_OUT = 5
    VENDOR_INTERRUPT = 6
    VENDOR_BULK = 7
    CONTROL = 8
    EMIT = 9
    BUS = 10
    CLIP_TRANSFER = 11


class InputKind(IntEnum):
    """Which arm of an `InputEvent` is populated."""

    PRESS = 0
    RELEASE = 1
    MOTION = 2
    PAD_AXES = 3
    PAD_MOTION = 4
    PAD_TOUCH = 5


class ClockDomain(IntEnum):
    """Which chip's clock stamped an event. The chips boot independently: never subtract across
    domains."""

    #: The device-facing chip: every report the real device sent.
    HOST_CHIP = 0
    #: The PC-facing chip: everything the PC produced, everything the clone emitted, and a starting
    #: state the box sends.
    DEVICE_CHIP = 1


class ControlStatus(IntEnum):
    """The handshake the game PC received for a control transaction."""

    OK = 0
    #: The real device STALLed, or a `RewriteAction.STALL` rule refused the request.
    STALLED = 1
    #: NAKed until the PC gave up.
    NAKED = 2
    #: A handshake value this build does not know; `TrafficEvent.flags` bits 0-1 hold it.
    OTHER = 3


class RewriteClass(IntEnum):
    """A traffic class a rewrite rule addresses (§3.14).

    The write-direction CATCH classes the box rewrites. `ANY` is the wire wildcard:
    `PASS`/`PATCH`/`REPLACE` only, applied at every surface a packet crosses, so a native report can
    hit it at `HID_IN` and again at `EMIT`.
    """

    HID_IN = 4
    HID_OUT = 5
    VENDOR_INTERRUPT = 6
    VENDOR_BULK = 7
    CONTROL = 8
    EMIT = 9
    ANY = 0xFF


class RewriteAction(IntEnum):
    """What the top-ranked matching rewrite rule does to the packet (§3.14).

    A report class may `PASS`, `DROP`, `PATCH` or `REPLACE`. The control class adds `ANSWER`, `STALL`,
    `NAK` and the two reply rewrites, which the box refuses on any other class. On `CONTROL`, `PATCH`
    and `REPLACE` act on an OUT request's data stage only.
    """

    PASS = 0
    DROP = 1
    PATCH = 2
    REPLACE = 3
    ANSWER = 4
    STALL = 5
    NAK = 6
    REPLY_PATCH = 7
    REPLY_REPLACE = 8


class PatchSection(IntEnum):
    """Which descriptor a patch overwrites (§3.14)."""

    DEVICE = 0
    CONFIG = 1
    REPORT = 2
    STRING = 3
    BOS = 4


class TransferStatus(IntEnum):
    """How a control transfer ended; an unnamed wire byte is kept as its integer value."""

    #: Completed.
    OK = 0x00
    #: The game PC held the pipe until the timeout, or took it from the transfer in `stage`.
    BUSY = 0xF9
    #: The game PC has suspended the clone, and with it the real device: nothing was sent.
    SUSPENDED = 0xFA
    #: Native packets were corrupt or overran the buffer, or the host chip had no free channel.
    ERROR = 0xFB
    #: Never sent: the opt-in is off, `ep` is undeclared, or the box had no room for it.
    REFUSED = 0xFC
    #: The real device STALLed, in `stage`.
    STALL = 0xFD
    #: No answer: the real device NAKed until the timeout, or the host chip's reply was lost.
    NO_ANSWER = 0xFE
    #: No device attached.
    NO_DEVICE = 0xFF

    @property
    def is_ok(self) -> bool:
        return self == TransferStatus.OK


class TransferStage(IntEnum):
    """Where a control transfer ended; an unnamed wire byte is kept as its integer value."""

    SETUP = 0
    DATA = 1
    #: The status stage, where a completed transfer ends.
    STATUS = 2


class TransformOp(IntEnum):
    """What a `Transform` does with its two controls."""

    #: The destination gets the source, and the source reads as untouched.
    REMAP = 0
    #: Two controls exchanged: two remaps, one each way.
    SWAP = 1
    #: The destination gets the source, and the source stays.
    COPY = 2


class BusEventKind(IntEnum):
    """What a `CatchClass.BUS` event describes, and a bus event a `ClipTrigger` fires on."""

    RESET = 0
    SUSPEND = 1
    RESUME = 2
    CONFIGURED = 3
    DECONFIGURED = 4
    SET_INTERFACE = 5
    DEVICE_ATTACHED = 6
    DEVICE_DETACHED = 7
    CLONE_UP = 8
    CLONE_DOWN = 9


class MotionKind(IntEnum):
    CURSOR = 0
    WHEEL = 1
    #: AC Pan (horizontal scroll).
    PAN = 2
    STICK = 3
    TRIGGER = 4
    GYRO = 5
    ACCEL = 6
    FINGER = 7


class Class(IntEnum):
    BUTTON = 0
    KEY = 1
    MEDIA = 2
    PAD_BUTTON = 12
    PAD_TOUCH = 15
    #: A keyboard's lights, where held means lit. For catch, transforms and clip triggers.
    KEY_LIGHT = 17


class FrameType(IntEnum):
    MOVE = 1
    INJECT = 3
    RESET = 4
    QUERY = 5
    RESP = 6
    REBOOT_DL = 7
    LOG = 8
    LED = 9
    LOCK = 10
    CATCH = 11
    MOTION_EVENT = 12
    USAGE_EVENT = 15
    TRAFFIC_EVENT = 22
    OPTION = 17
    CLIP_APPEND = 18
    CLIP_CTRL = 19
    CLIP_SET = 20
    CLIP_TRIGGER = 21
    UPDATE = 23
    UPDATE_RESP = 24
    RAW = 25
    TRANSFER = 26
    TRANSFER_RESP = 27
    REWRITE = 28
    PATCH = 29
    TRANSFORM = 30
    OUTPUT = 31
    PAD_EVENT = 32


class Key(IntEnum):
    A = 4
    B = 5
    C = 6
    D = 7
    E = 8
    F = 9
    G = 10
    H = 11
    I = 12
    J = 13
    K = 14
    L = 15
    M = 16
    N = 17
    O = 18
    P = 19
    Q = 20
    R = 21
    S = 22
    T = 23
    U = 24
    V = 25
    W = 26
    X = 27
    Y = 28
    Z = 29
    N1 = 30
    N2 = 31
    N3 = 32
    N4 = 33
    N5 = 34
    N6 = 35
    N7 = 36
    N8 = 37
    N9 = 38
    N0 = 39
    ENTER = 40
    ESCAPE = 41
    BACKSPACE = 42
    TAB = 43
    SPACE = 44
    CAPS_LOCK = 57
    F1 = 58
    F2 = 59
    F3 = 60
    F4 = 61
    F5 = 62
    F6 = 63
    F7 = 64
    F8 = 65
    F9 = 66
    F10 = 67
    F11 = 68
    F12 = 69
    INSERT = 73
    HOME = 74
    PAGE_UP = 75
    DELETE = 76
    END = 77
    PAGE_DOWN = 78
    RIGHT = 79
    LEFT = 80
    DOWN = 81
    UP = 82
    LEFT_CTRL = 224
    LEFT_SHIFT = 225
    LEFT_ALT = 226
    LEFT_GUI = 227
    RIGHT_CTRL = 228
    RIGHT_SHIFT = 229
    RIGHT_ALT = 230
    RIGHT_GUI = 231


class MediaKey(IntEnum):
    PLAY = 176
    PAUSE = 177
    NEXT_TRACK = 181
    PREV_TRACK = 182
    STOP = 183
    PLAY_PAUSE = 205
    MUTE = 226
    VOLUME_UP = 233
    VOLUME_DOWN = 234
