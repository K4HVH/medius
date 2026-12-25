"""The Device wrapper: commands, queries, and stream factories."""

from __future__ import annotations

import ctypes
from typing import List, Optional, Sequence, Union

from . import _native
from ._enums import (Action, BearingMode, Blanket, EmitMode, RenderMode, LedMode, LedTarget,
                     Direction, MoveTiming, PadStick, PadTouch, PadTrigger, PendingMotion,
                     RebootTarget, Status, UpdateTarget)
from ._errors import MediusError, check
from ._handle import Handle
from ._clip import ClipHandle
from ._streams import EventStream, InputStream, LogStream
from ._types import (
    Bearing,
    FirmwareInfo,
    firmware_info_from_c,
    _as_lock_target,
    _as_usage,
    _bytes_buf,
    _enum,
    _finger_at,
    _i16,
    _i32,
    _is_output,
    _output_target,
    _output_value,
    _u8,
    _u16,
    _u32,
    _window_ms,
    Caps,
    CatchFilter,
    CatchState,
    ClipTrigger,
    Counters,
    EmitPace,
    EmitPaceStatus,
    RenderStatus,
    SpreadStatus,
    Health,
    ImperfectStatus,
    OutputTarget,
    OutputValue,
    Patch,
    PatchSet,
    RewriteRule,
    RewriteTable,
    Setup,
    TransferOutcome,
    Transform,
    Transforms,
    Usage,
    Locks,
    LockTarget,
    DeviceInfo,
    Motion,
    Rate,
    Stats,
    Version,
    bearing_from_c,
    caps_from_c,
    catch_state_from_c,
    clip_triggers_from_c,
    counters_from_c,
    device_info_from_c,
    emit_pace_status_from_c,
    render_status_from_c,
    spread_status_from_c,
    health_from_c,
    imperfect_from_c,
    locks_from_c,
    patch_from_c,
    patch_set_from_c,
    patch_to_c,
    rate_from_c,
    rewrite_rule_from_c,
    rewrite_rule_to_c,
    rewrite_table_from_c,
    setup_to_c,
    stats_from_c,
    transfer_outcome_from_c,
    transform_to_c,
    transforms_from_c,
    version_from_c,
)


def _require_mock():
    if not _native.HAS_MOCK:
        raise RuntimeError(
            "the loaded medius_capi library was built without the mock feature "
            "(rebuild with --features mock)"
        )


class Device(Handle):
    """An open connection to one medius box."""

    _free = "medius_device_free"

    def __init__(self, *args, **kwargs):
        raise TypeError(
            "a Device is not built directly: open a box with Device.open(path), Device.find() or "
            "Device.open_by_id(box_id)"
        )

    @classmethod
    def _adopt(cls, handle) -> "Device":
        device = cls.__new__(cls)
        Handle.__init__(device, handle)
        return device

    @classmethod
    def open(cls, path) -> "Device":
        """Open the box at serial `path` and run the version handshake."""
        out = ctypes.c_void_p()
        check(_native.lib.medius_device_open(path.encode("utf-8"), ctypes.byref(out)))
        return cls._adopt(out.value)

    @classmethod
    def find(cls) -> "Device":
        """Open the first box found by USB id and run the version handshake."""
        out = ctypes.c_void_p()
        check(_native.lib.medius_device_find(ctypes.byref(out)))
        return cls._adopt(out.value)

    @classmethod
    def open_by_id(cls, box_id: str) -> "Device":
        """Open the box whose identity matches `box_id` (device-chip MAC hex or CH343 serial)."""
        out = ctypes.c_void_p()
        check(_native.lib.medius_device_open_by_id(box_id.encode("utf-8"), ctypes.byref(out)))
        return cls._adopt(out.value)

    @classmethod
    def open_for_update(cls, path) -> "Device":
        """Open the box at serial `path` to update it, on any control protocol from 5 on."""
        out = ctypes.c_void_p()
        check(_native.lib.medius_device_open_for_update(path.encode("utf-8"), ctypes.byref(out)))
        return cls._adopt(out.value)

    @property
    def is_update_only(self) -> bool:
        """Whether this device reaches only the update path."""
        return bool(self._call(_native.lib.medius_device_is_update_only))

    @classmethod
    def find_mouse_box(cls) -> "Device":
        """Open the first box whose clone is a mouse."""
        out = ctypes.c_void_p()
        check(_native.lib.medius_device_find_mouse_box(ctypes.byref(out)))
        return cls._adopt(out.value)

    @classmethod
    def find_keyboard_box(cls) -> "Device":
        """Open the first box whose clone is a keyboard."""
        out = ctypes.c_void_p()
        check(_native.lib.medius_device_find_keyboard_box(ctypes.byref(out)))
        return cls._adopt(out.value)

    @classmethod
    def find_pad_box(cls) -> "Device":
        """Open the first box whose clone is a game pad."""
        out = ctypes.c_void_p()
        check(_native.lib.medius_device_find_pad_box(ctypes.byref(out)))
        return cls._adopt(out.value)

    @classmethod
    def open_mock(cls, mock) -> "Device":
        """Build a device over a `MockBox` and run the version handshake."""
        _require_mock()
        out = ctypes.c_void_p()
        check(_native.lib.medius_device_open_mock(mock._handle, ctypes.byref(out)))
        return cls._adopt(out.value)

    @classmethod
    def open_mock_for_update(cls, mock) -> "Device":
        """Build a device over a `MockBox` and run the handshake `open_for_update` runs."""
        _require_mock()
        out = ctypes.c_void_p()
        check(_native.lib.medius_device_open_mock_for_update(mock._handle, ctypes.byref(out)))
        return cls._adopt(out.value)

    @classmethod
    def with_mock(cls, mock) -> "Device":
        """Build a device over a `MockBox` without a handshake."""
        _require_mock()
        out = ctypes.c_void_p()
        check(_native.lib.medius_device_with_mock(mock._handle, ctypes.byref(out)))
        return cls._adopt(out.value)

    def clone(self) -> "Device":
        """Another handle to the same connection; the link is shared."""
        handle = self._call(_native.lib.medius_device_clone)
        if not handle:
            raise MediusError(Status.ERR_UNKNOWN, "device clone failed")
        return Device._adopt(handle)

    def move_rel(self, dx, dy):
        check(self._call(_native.lib.medius_device_move_rel, _i16(dx, "dx"), _i16(dy, "dy")))

    def wheel(self, delta):
        check(self._call(_native.lib.medius_device_wheel, _i16(delta, "delta")))

    def move_rel_now(self, dx, dy):
        """A cursor move that bypasses movement riding, emitted on the next mouse report."""
        check(self._call(_native.lib.medius_device_move_rel_now, _i16(dx, "dx"), _i16(dy, "dy")))

    def wheel_now(self, delta):
        """A wheel move that bypasses movement riding."""
        check(self._call(_native.lib.medius_device_wheel_now, _i16(delta, "delta")))

    def pan(self, delta):
        """An AC Pan (horizontal-scroll) move; full `i16`, no clamp."""
        check(self._call(_native.lib.medius_device_pan, _i16(delta, "delta")))

    def pan_now(self, delta):
        """An AC Pan move that bypasses movement riding."""
        check(self._call(_native.lib.medius_device_pan_now, _i16(delta, "delta")))

    def flush_motion(self):
        """Emit the motion held for a ride now, ignoring the ride window."""
        check(self._call(_native.lib.medius_device_flush_motion))

    def discard_motion(self):
        """Drop the motion held for a ride."""
        check(self._call(_native.lib.medius_device_discard_motion))

    def move_stick(self, stick: PadStick, x: int, y: int):
        """Move both axes of a stick to a value that stays until the next move of it; reverts on
        control-PC silence.

        The value is added to the native one and clamped to the stick's range, -32768 to 32767, with
        right and down positive. 0, 0 hands the stick back. To replace the native value, `lock` the
        axes too. Successive values are reached in a straight line over the learnt command interval;
        see `set_spread`.

        A control the pad lacks is ignored with no reply; `Caps.pad` says what it has. With no pad
        connected (a wireless one that's asleep), the box discards the value, and the library sends it
        again once the pad connects::

            device.move_stick(PadStick.RIGHT, 12000, 0)         # right stick 12000 further right
            device.move_finger(PadTouch.FIRST, 30000, 20000)    # where the finger goes down
            device.press(PadTouch.FIRST)
        """
        stick = int(_enum(stick, PadStick, "stick"))
        x, y = _i32(x, "x"), _i32(y, "y")
        check(self._call(_native.lib.medius_device_move_stick, stick, x, y))

    def move_stick_now(self, stick: PadStick, x: int, y: int):
        """`move_stick`, emitted whole in the next report."""
        stick = int(_enum(stick, PadStick, "stick"))
        x, y = _i32(x, "x"), _i32(y, "y")
        check(self._call(_native.lib.medius_device_move_stick_now, stick, x, y))

    def move_trigger(self, trigger: PadTrigger, value: int):
        """Move a trigger's pull, added to the native one and clamped to 0 to 65535; as
        `move_stick`."""
        trigger = int(_enum(trigger, PadTrigger, "trigger"))
        value = _i32(value, "value")
        check(self._call(_native.lib.medius_device_move_trigger, trigger, value))

    def move_trigger_now(self, trigger: PadTrigger, value: int):
        """`move_trigger`, emitted whole in the next report."""
        trigger = int(_enum(trigger, PadTrigger, "trigger"))
        value = _i32(value, "value")
        check(self._call(_native.lib.medius_device_move_trigger_now, trigger, value))

    def move_gyro(self, x: int, y: int, z: int):
        """Move the gyro, in thousandths of a degree a second added to the native value; as
        `move_stick`."""
        x, y, z = _i32(x, "x"), _i32(y, "y"), _i32(z, "z")
        check(self._call(_native.lib.medius_device_move_gyro, x, y, z))

    def move_gyro_now(self, x: int, y: int, z: int):
        """`move_gyro`, emitted whole in the next report."""
        x, y, z = _i32(x, "x"), _i32(y, "y"), _i32(z, "z")
        check(self._call(_native.lib.medius_device_move_gyro_now, x, y, z))

    def move_accel(self, x: int, y: int, z: int):
        """Move the accelerometer, in millionths of g added to the native value; as `move_stick`."""
        x, y, z = _i32(x, "x"), _i32(y, "y"), _i32(z, "z")
        check(self._call(_native.lib.medius_device_move_accel, x, y, z))

    def move_accel_now(self, x: int, y: int, z: int):
        """`move_accel`, emitted whole in the next report."""
        x, y, z = _i32(x, "x"), _i32(y, "y"), _i32(z, "z")
        check(self._call(_native.lib.medius_device_move_accel_now, x, y, z))

    def move_finger(self, finger: PadTouch, x: int, y: int):
        """Move where the injected finger is once `press` puts it down, 0 to 65535 across the touchpad,
        with right and down positive. It stays until changed; as `move_stick`."""
        finger = int(_enum(finger, PadTouch, "finger"))
        x, y = _finger_at(x, y)
        check(self._call(_native.lib.medius_device_move_finger, finger, x, y))

    def move_finger_now(self, finger: PadTouch, x: int, y: int):
        """`move_finger`, emitted whole in the next report."""
        finger = int(_enum(finger, PadTouch, "finger"))
        x, y = _finger_at(x, y)
        check(self._call(_native.lib.medius_device_move_finger_now, finger, x, y))

    def move_axis(self, motion: Motion, timing: MoveTiming = MoveTiming.RIDE,
                  pending: PendingMotion = PendingMotion.KEEP):
        """Drive any `Motion`, choosing when it's emitted and what happens to motion already held for
        a ride."""
        timing = _enum(timing, MoveTiming, "timing")
        pending = _enum(pending, PendingMotion, "pending")
        check(self._call(_native.lib.medius_device_move_axis, motion._c, int(timing), int(pending)))

    def inject(self, input: Usage, action: Action):
        action = _enum(action, Action, "action")
        check(self._call(_native.lib.medius_device_inject, _as_usage(input)._c, int(action)))

    def press(self, input: Usage):
        """Press a button, key, media usage or pad button, or put a pad finger down where
        `move_finger` has set it. `input` is a `Usage`, `Button`, `Key`, `MediaKey`, `PadButton` or
        `PadTouch`."""
        check(self._call(_native.lib.medius_device_press, _as_usage(input)._c))

    def soft_release(self, target: Union[Usage, OutputTarget]):
        """Clear the injected press or lift the injected finger, leaving a hold on the real device
        intact. On a `PadMotor`, `PadTrigger`, `PadLight` or `KeyLight`, end an `output`: the device is
        back to what the game set."""
        lib = _native.lib
        if _is_output(target):
            check(self._call(lib.medius_device_release_output, _output_target(target)))
        else:
            check(self._call(lib.medius_device_soft_release, _as_usage(target)._c))

    def force_release(self, input: Usage):
        """Force the usage inactive, masking a hold on the real device too."""
        check(self._call(_native.lib.medius_device_force_release, _as_usage(input)._c))

    def output(self, target: OutputTarget, value: OutputValue):
        """`OUTPUT`: set a motor, trigger effect or light, whatever the game or the PC writes to it,
        until `soft_release`; reverts on control-PC silence.

        - `PadMotor`: a level, 0 to 65535.
        - `PadTrigger`: a `TriggerEffect`.
        - `PadLight.COLOUR`: an `Rgb` or an `(r, g, b)` tuple.
        - `PadLight.PLAYER`: a mask, 0 to 255, one bit a light. A pad that lights one at a time shows
          the lowest set.
        - `PadLight.MUTE`: 0 off, 1 on, 2 pulsing.
        - `PadLight.GUIDE`: a brightness, 0 to 255.
        - `KeyLight`: `True` or `False`.

        A value of another kind, or outside its range, raises `InvalidArgError`; a colour or an effect
        field that isn't a byte, `ValueError`. An output the device lacks is ignored with no reply;
        `caps` says what it has::

            device.output(PadMotor.LOW, 30000)
            device.output(PadLight.COLOUR, Rgb(255, 0, 0))
            device.output(PadTrigger.RIGHT, TriggerEffect.weapon(2, 5, 8))
            device.output(KeyLight.CAPS_LOCK, True)
            device.soft_release(PadMotor.LOW)                      # back to what the game set
        """
        target, value = _output_target(target), _output_value(value)
        check(self._call(_native.lib.medius_device_output, target, value))

    def lock(self, target: LockTarget, direction: Direction):
        """Block native input on a target: `scale` at 0."""
        direction = _enum(direction, Direction, "direction")
        check(
            self._call(_native.lib.medius_device_lock, _as_lock_target(target)._c, int(direction))
        )

    def unlock(self, target: LockTarget, direction: Direction):
        """Release a lock: `scale` at 100. `Direction.BOTH` clears the relative pair too."""
        direction = _enum(direction, Direction, "direction")
        check(
            self._call(_native.lib.medius_device_unlock, _as_lock_target(target)._c, int(direction))
        )

    def scale(self, target: LockTarget, direction: Direction, scale: int):
        """Weigh native input on a target and direction. `target` is a `LockTarget`, an `Axis`,
        `PadAxis`, `PadMotion`, `PadMotor` or `PadHaptic`, or anything `press` takes. A light or a
        finger axis raises `InvalidArgError`.

        `scale` is the percent of the native value kept: 0 blocks, 100 passes, and values above
        that amplify, up to 255 (2.55x). `lock` is a scale of 0, and `unlock` a scale of 100.

        A negative scale, down to `LOCK_SCALE_MIN`, weighs the native value and reverses it (-100
        inverts). The delta's sign picks the slot before the weigh, so -100 on
        `Direction.POSITIVE` turns rightward motion leftward and leaves leftward motion alone. A
        negative scale is for mouse axes, stick axes and motion axes: on anything else it raises
        `LockScaleUsageError`. A scale outside the range raises `LockScaleRangeError`.

        A delta takes at most two scales, one for its absolute direction and one for its relative
        direction, and they multiply. A block in either zeroes the product. `Direction.BOTH` writes
        the scale to the two fixed signs and a full pass to the relative pair. Name a relative
        direction to weigh it.

        `Direction.WITH` and `Direction.AGAINST` do nothing until a bearing is live (`set_bearing`).
        A momentary usage, motor or haptic actuator has no bearing, so either raises
        `RelativeDirectionError` on one. A scale below full pass locks a momentary usage, and full
        pass or more unlocks it. A media usage has no edges, so an edge direction on one is sent as
        `Direction.BOTH`, and `query_locks` reports it as `BOTH`.

        On a game pad, the scale weighs a stick's distance from its centre, a trigger's pull, a
        motion axis's value, or what the game sent a motor or haptic actuator, and the bearing is the
        sign of the value a move set. A trigger, motor or haptic actuator has no negative side, so
        `Direction.NEGATIVE` on one raises `LockDirectionError`.
        """
        direction = _enum(direction, Direction, "direction")
        check(
            self._call(
                _native.lib.medius_device_scale,
                _as_lock_target(target)._c,
                int(direction),
                _i16(scale, "scale"),
            )
        )

    def scale_all(self, what: Blanket, direction: Direction, scale: int):
        """Weigh a whole class blanket; see `scale` for what the number means."""
        what = _enum(what, Blanket, "what")
        direction = _enum(direction, Direction, "direction")
        check(
            self._call(
                _native.lib.medius_device_scale_all, int(what), int(direction), _i16(scale, "scale")
            )
        )

    def lock_all(self, what: Blanket, direction: Direction):
        """Block a whole class blanket.

        `Blanket.KEYS` honours the direction: `POSITIVE` blocks press edges only, `NEGATIVE` release
        edges only. On a pad group, the box skips each control that doesn't take the direction or
        scale: `NEGATIVE` on `Blanket.PAD_AXES` locks one side of each stick axis and no trigger.
        """
        what = _enum(what, Blanket, "what")
        direction = _enum(direction, Direction, "direction")
        check(self._call(_native.lib.medius_device_lock_all, int(what), int(direction)))

    def unlock_all(self, what: Blanket, direction: Direction):
        what = _enum(what, Blanket, "what")
        direction = _enum(direction, Direction, "direction")
        check(self._call(_native.lib.medius_device_unlock_all, int(what), int(direction)))

    def led(self, target: LedTarget, mode: LedMode, level):
        target = _enum(target, LedTarget, "target")
        mode = _enum(mode, LedMode, "mode")
        check(
            self._call(
                _native.lib.medius_device_led, int(target), int(mode), _u8(level, "level")
            )
        )

    def reset(self):
        check(self._call(_native.lib.medius_device_reset))

    def factory_reset(self):
        """RESET with the NVS flag: the ``reset`` release, then the box erases its persistent store
        and reboots with defaults and its MAC-derived name. Erases the box name, every option and
        all learned per-device data. The control port stays enumerated during the reboot, so
        queries time out with the link up: poll one until it replies."""
        check(self._call(_native.lib.medius_device_factory_reset))

    def reapply(self):
        check(self._call(_native.lib.medius_device_reapply))

    def reconnect(self):
        """Rescan, reopen this box, and re-apply held state. A release, unlock or removal that failed
        to send is sent first.

        If the box replies on another control protocol, raises `BadProtoVerError` and stays
        disconnected."""
        check(self._call(_native.lib.medius_device_reconnect))

    def reboot(self, target: RebootTarget):
        target = _enum(target, RebootTarget, "target")
        check(self._call(_native.lib.medius_device_reboot, int(target)))

    def allow_imperfect_clones(self, allow: bool):
        """`OPTION(IMPERFECT)`: opt into cloning devices the box cannot clone faithfully, or back to
        faithful-only. If a toggle changes the served patch set, the clone is presented again. That
        releases the session like a device replug: once the new clone is up the library re-sends
        its held state, and `ClipHandle.lost` reports a dropped clip."""
        check(self._call(_native.lib.medius_device_allow_imperfect_clones, bool(allow)))

    def set_movement_riding(self, window_ms: Optional[int]):
        """Set the movement-riding window in ms, or `None` to turn it off."""
        enabled = window_ms is not None
        check(
            self._call(
                _native.lib.medius_device_set_movement_riding, enabled, _window_ms(window_ms)
            )
        )

    def set_emit_pace(self, pace: EmitPace, force_hz: Optional[int] = None):
        """Set injected-motion pacing (`hz` matters only for `EmitPace.fixed`) and the forced poll
        rate (`force_hz`; None = native). The clone advertises the forced rate, and the box polls
        the real device at it."""
        mode = _enum(pace.mode, EmitMode, "mode")
        check(
            self._call(
                _native.lib.medius_device_set_emit_pace,
                int(mode),
                _u16(pace.hz, "hz"),
                _u16(force_hz or 0, "force_hz"),
            )
        )

    def set_name(self, name: str):
        """Set the box's persistent human-readable name; an empty string clears it."""
        check(self._call(_native.lib.medius_device_set_name, name.encode("utf-8")))

    def clear_name(self):
        """Clear the custom name, reverting to the synthesised `Medius-XXXX` default."""
        check(self._call(_native.lib.medius_device_clear_name))

    def set_bearing(self, window_ms: Optional[int], mode: BearingMode):
        """Set what `Direction.WITH` and `Direction.AGAINST` are measured against."""
        mode = _enum(mode, BearingMode, "mode")
        check(
            self._call(
                _native.lib.medius_device_set_bearing, _window_ms(window_ms), int(mode)
            )
        )

    def set_render(self, mode: RenderMode, full: bool):
        """Set the render texture, and whether native motion is rendered instead of relayed."""
        mode = _enum(mode, RenderMode, "mode")
        check(self._call(_native.lib.medius_device_set_render, int(mode), bool(full)))

    def set_spread(self, percent: int):
        """Set the percent of the host's command interval an injected delta is released across. 0
        puts the whole delta on the next emitted report, 100 spreads it across one command interval,
        and >100 overlaps. A command loop at the native report rate keeps each command whole, on one
        report. A pad control moved to a new value gets there in a straight line over the same time.
        Until the box learns the host's command period from MOVE arrivals (`SpreadStatus.span_us`),
        each delta is emitted whole."""
        check(self._call(_native.lib.medius_device_set_spread, _u16(percent, "percent")))

    def set_exact_polling(self, on: bool):
        """Set how the box polls the real device. On (the default), it polls the real device in
        step with the PC's reads. Off, it polls the real device every frame without waiting for the
        PC, on fixed 1 ms frames. Turn it off if clicks arrive late."""
        check(self._call(_native.lib.medius_device_set_exact_polling, bool(on)))

    def query_version(self) -> Version:
        out = _native.MediusVersion()
        check(self._call(_native.lib.medius_device_query_version, ctypes.byref(out)))
        return version_from_c(out)

    def firmware_info(self) -> FirmwareInfo:
        """Both chips' firmware versions and booted app slots."""
        out = _native.MediusFirmwareInfo()
        check(self._call(_native.lib.medius_device_firmware_info, ctypes.byref(out)))
        return firmware_info_from_c(out)

    def wait_firmware_confirmed(self) -> FirmwareInfo:
        """Block until neither chip is on probation (a chip on probation refuses an update)."""
        out = _native.MediusFirmwareInfo()
        check(self._call(_native.lib.medius_device_wait_firmware_confirmed, ctypes.byref(out)))
        return firmware_info_from_c(out)

    def stage_firmware(self, target: UpdateTarget, image: bytes, progress=None) -> None:
        """Write one image into that chip's spare slot; it stays inert until activate_firmware()."""
        if not image:
            raise ValueError("image is empty")
        buf = (ctypes.c_uint8 * len(image)).from_buffer_copy(image)

        def _cb(_user, sent, total):
            if progress is not None:
                progress(int(sent), int(total))

        cb = _native.UPDATE_PROGRESS_CB(_cb)
        check(
            self._call(
                _native.lib.medius_device_stage_firmware, int(target), buf, len(image), cb, None
            )
        )

    def abort_update(self, target: UpdateTarget) -> None:
        """Drop whatever is staged or in flight for one target."""
        check(self._call(_native.lib.medius_device_abort_update, int(target)))

    def activate_firmware(self) -> None:
        """Commit every staged image and reboot into it; the host chip goes first."""
        check(self._call(_native.lib.medius_device_activate_firmware))

    def update_firmware(self, target: UpdateTarget, image: bytes, progress=None) -> None:
        """Stage one image and activate it; a refused activate aborts the staged image."""
        if not image:
            raise ValueError("image is empty")
        buf = (ctypes.c_uint8 * len(image)).from_buffer_copy(image)

        def _cb(_user, sent, total):
            if progress is not None:
                progress(int(sent), int(total))

        cb = _native.UPDATE_PROGRESS_CB(_cb)
        check(
            self._call(
                _native.lib.medius_device_update_firmware, int(target), buf, len(image), cb, None
            )
        )

    def query_health(self) -> Health:
        out = _native.MediusHealth()
        check(self._call(_native.lib.medius_device_query_health, ctypes.byref(out)))
        return health_from_c(out)

    def device_info(self) -> DeviceInfo:
        out = _native.MediusDeviceInfo()
        check(self._call(_native.lib.medius_device_device_info, ctypes.byref(out)))
        return device_info_from_c(out)

    def caps(self) -> Caps:
        out = _native.MediusCaps()
        check(self._call(_native.lib.medius_device_caps, ctypes.byref(out)))
        return caps_from_c(out)

    def query_rate(self) -> Rate:
        out = _native.MediusRate()
        check(self._call(_native.lib.medius_device_query_rate, ctypes.byref(out)))
        return rate_from_c(out)

    def query_stats(self) -> Stats:
        out = _native.MediusStats()
        check(self._call(_native.lib.medius_device_query_stats, ctypes.byref(out)))
        return stats_from_c(out)

    def query_locks(self) -> Locks:
        out = _native.MediusLocks()
        check(self._call(_native.lib.medius_device_query_locks, ctypes.byref(out)))
        return locks_from_c(out)

    def query_clip_triggers(self) -> List[ClipTrigger]:
        """`QUERY(CLIP_TRIGGERS)` (§4.20): the clip triggers the box holds, in the order they were bound,
        each in the shape `ClipHandle.bind` takes. If one number or bus event fires several, the box
        runs them in that order. A trigger on every class at once, which another program bound, is left
        out.
        `ClipHandle.query_config` reads the packet triggers."""
        out = _native.MediusClipTriggers()
        check(self._call(_native.lib.medius_device_query_clip_triggers, ctypes.byref(out)))
        return clip_triggers_from_c(out)

    def query_catch(self) -> CatchState:
        out = _native.MediusCatchState()
        check(self._call(_native.lib.medius_device_query_catch, ctypes.byref(out)))
        return catch_state_from_c(out)

    def query_imperfect(self) -> ImperfectStatus:
        out = _native.MediusImperfectStatus()
        check(self._call(_native.lib.medius_device_query_imperfect, ctypes.byref(out)))
        return imperfect_from_c(out)

    def query_movement_riding(self) -> Optional[int]:
        """The movement-riding window in whole ms, or `None` when off."""
        enabled = _native.c_bool()
        window = _native.u32()
        check(
            self._call(
                _native.lib.medius_device_query_movement_riding, ctypes.byref(enabled), ctypes.byref(window)
            )
        )
        return int(window.value) if enabled.value else None

    def query_emit_pace(self) -> EmitPaceStatus:
        out = _native.MediusEmitPaceStatus()
        check(self._call(_native.lib.medius_device_query_emit_pace, ctypes.byref(out)))
        return emit_pace_status_from_c(out)

    def query_bearing(self) -> Bearing:
        """The configured bearing: its window and how it is read."""
        out = _native.MediusBearing()
        check(self._call(_native.lib.medius_device_query_bearing, ctypes.byref(out)))
        return bearing_from_c(out)

    def query_render(self) -> RenderStatus:
        out = _native.MediusRenderStatus()
        check(self._call(_native.lib.medius_device_query_render, ctypes.byref(out)))
        return render_status_from_c(out)

    def query_spread(self) -> SpreadStatus:
        """Spread percent and release interval."""
        out = _native.MediusSpreadStatus()
        check(self._call(_native.lib.medius_device_query_spread, ctypes.byref(out)))
        return spread_status_from_c(out)

    def query_exact_polling(self) -> bool:
        """Whether the box polls the real device in step with the PC's reads; `False` polls it
        every frame without waiting for the PC."""
        out = _native.c_bool()
        check(self._call(_native.lib.medius_device_query_exact_polling, ctypes.byref(out)))
        return bool(out.value)

    def counters(self) -> Counters:
        out = _native.MediusCountersSnapshot()
        check(self._call(_native.lib.medius_device_counters, ctypes.byref(out)))
        return counters_from_c(out)

    # Advanced control layer (§3.14): raw injection, control transfers, rewrite rules, descriptor
    # patches. Gated on `allow_imperfect_clones`.

    def raw(self, ep: int, direction: Direction, data: bytes) -> None:
        """`RAW` (§3.14): put `data` verbatim on cloned endpoint `ep` in `direction`,
        fire-and-forget.

        `ep` is the bare endpoint number (0-15). `Direction.IN` emits to the game PC;
        `Direction.OUT` relays to the real device. `Direction.BOTH` raises `RawDirectionError`, and
        the bearing-relative pair raises `RelativeDirectionError`. Needs the imperfect-clone
        opt-in: with it off the box drops the frame with no reply, and this still returns.
        `query_imperfect()` reports the state.
        """
        direction = _enum(direction, Direction, "direction")
        buf, n = _bytes_buf(data, "data")
        check(self._call(_native.lib.medius_device_raw, _u8(ep, "ep"), int(direction), buf, n))

    def transfer(
        self, ep: int, setup: Setup, out: bytes = b"", timeout_ms: Optional[int] = None
    ) -> TransferOutcome:
        """`TRANSFER`: run one control transfer against the real device."""
        buf, n = _bytes_buf(out, "out")
        reply = (_native.u8 * _native.MEDIUS_MAX_TRANSFER_REPLY)()
        outcome = _native.MediusTransferOutcome()
        if timeout_ms is None:
            check(
                self._call(
                    _native.lib.medius_device_transfer,
                    _u8(ep, "ep"),
                    setup_to_c(setup),
                    buf,
                    n,
                    reply,
                    len(reply),
                    ctypes.byref(outcome),
                )
            )
        else:
            check(
                self._call(
                    _native.lib.medius_device_transfer_timeout,
                    _u8(ep, "ep"),
                    setup_to_c(setup),
                    buf,
                    n,
                    _u32(timeout_ms, "timeout_ms"),
                    reply,
                    len(reply),
                    ctypes.byref(outcome),
                )
            )
        return transfer_outcome_from_c(outcome, reply)

    def set_rewrite(self, rule: RewriteRule) -> None:
        """`REWRITE` (§3.14): add or overwrite one rewrite rule; needs the opt-in.

        `match_bytes` and `mask` must be one length (`RewriteMaskLengthError`) and <=16 bytes
        (`RewriteMatchTooLongError`). The action must suit the class (`RewriteActionClassError`),
        the direction must not be bearing-relative (`RelativeDirectionError`), and the payload must
        fit the box's head (`RewritePayloadTooLargeError`). `query_rewrite` confirms what the box
        holds.
        """
        c = rewrite_rule_to_c(rule)
        check(self._call(_native.lib.medius_device_set_rewrite, ctypes.byref(c)))

    def remove_rewrite(self, rule: RewriteRule) -> None:
        """`REWRITE` remove (§3.14): drop the rule keyed by `rule`'s
        ``(rewrite_class, id, direction, match_bytes, mask)``, ignoring its action and payload."""
        c = rewrite_rule_to_c(rule)
        check(self._call(_native.lib.medius_device_remove_rewrite, ctypes.byref(c)))

    def clear_rewrite(self) -> None:
        """`REWRITE` clear (§3.14): drop the whole rewrite table. Always clears the held rules."""
        check(self._call(_native.lib.medius_device_clear_rewrite))

    def query_rewrite(self) -> RewriteTable:
        """`QUERY(REWRITE)` (§4.17): the table summary, a row per rule without its bytes."""
        out = _native.MediusRewriteTable()
        check(self._call(_native.lib.medius_device_query_rewrite, ctypes.byref(out)))
        return rewrite_table_from_c(out)

    def query_rewrite_entry(self, index: int) -> RewriteRule:
        """`QUERY(REWRITE_ENTRY, index)` (§4.17): one rule in full, in the shape `set_rewrite` takes."""
        out = _native.MediusRewriteRule()
        check(
            self._call(
                _native.lib.medius_device_query_rewrite_entry, _u8(index, "index"), ctypes.byref(out)
            )
        )
        return rewrite_rule_from_c(out)

    def set_patch(self, patch: Patch) -> None:
        """`PATCH` (§3.14): store one descriptor patch; empty `bytes` removes the patch at its key.
        The box stores a patch with the opt-in on or off. The clone serves it only with the opt-in
        on, from its next presentation: `apply_patch`, the opt-in turning on, or the real device
        attaching."""
        c = patch_to_c(patch)
        check(self._call(_native.lib.medius_device_set_patch, ctypes.byref(c)))

    def apply_patch(self) -> None:
        """`PATCH` APPLY (§3.14): re-present the clone with the stored patch set; needs the opt-in.
        The box re-presents only if the stored set differs from the served one. Applying an emptied
        set serves the descriptors unpatched; an unchanged refused set stays as is. Re-presenting
        releases the session like a device replug: once the new clone is up the library re-sends
        its held state, and `ClipHandle.lost` reports a dropped clip."""
        check(self._call(_native.lib.medius_device_apply_patch))

    def clear_patch(self) -> None:
        """`PATCH` CLEAR (§3.14): erase the real device's stored set (with no device attached, the
        last attached device's). A clone serving patches re-presents unpatched. That releases the
        session as `apply_patch` does, and the library re-sends held state the same way."""
        check(self._call(_native.lib.medius_device_clear_patch))

    def query_patches(self) -> PatchSet:
        """`QUERY(PATCHES)` (§4.17): the stored patch set and its apply state, a row per patch."""
        out = _native.MediusPatchSet()
        check(self._call(_native.lib.medius_device_query_patches, ctypes.byref(out)))
        return patch_set_from_c(out)

    def query_patch_entry(self, index: int) -> Patch:
        """`QUERY(PATCH_ENTRY, index)` (§4.17): one patch in full, in the shape `set_patch` takes."""
        out = _native.MediusPatch()
        check(
            self._call(
                _native.lib.medius_device_query_patch_entry, _u8(index, "index"), ctypes.byref(out)
            )
        )
        return patch_from_c(out)

    def transform(self, transform: Transform) -> None:
        """`TRANSFORM` (§3.15): add or overwrite one transform.

        Gives one control the clone declares to another; `Transform` says what each pair does. To weigh
        or reverse a control in place, use `scale`; it runs first and passes the transform what it kept.
        Every emitted report stays one the real device could produce, so `allow_imperfect_clones` isn't
        needed.

        Keyed by the source, the destination and the level's sign. Every entry reads the native value,
        never another entry's result, and what several give one control adds up.

        A usage no device has raises `InvalidArgError`, and a pair the op doesn't take
        `TransformOpFieldsError`. A pair that needs a `level` or an `amount` and has none raises
        `TransformValueError`. So does a pair given one it doesn't take. An entry beyond the table's
        capacity raises `TransformTableFullError`. `query_transforms` confirms what the box holds, and
        omits an entry naming a control the clone does not declare.
        """
        c = transform_to_c(transform)
        check(self._call(_native.lib.medius_device_transform, ctypes.byref(c)))

    def untransform(self, transform: Transform) -> None:
        """`TRANSFORM` remove (§3.15): drop every transform with this source and destination, whatever
        its op and amount. With a `level` other than 0, drop only the one on that side of 0. A no-op on
        the box if it holds none."""
        c = transform_to_c(transform)
        check(self._call(_native.lib.medius_device_untransform, ctypes.byref(c)))

    def clear_transforms(self) -> None:
        """`TRANSFORM` clear (§3.15): drop the whole transform table."""
        check(self._call(_native.lib.medius_device_clear_transforms))

    def transform_swap(self, a, b) -> None:
        """Exchange two controls of one kind: a `transform` of `Transform.swap`."""
        s = _as_lock_target(a)
        d = _as_lock_target(b)
        check(self._call(_native.lib.medius_device_transform_swap, s._c, d._c))

    def transform_remap(self, source, dest) -> None:
        """Give the destination the source, which then reads as untouched: a `transform` of
        `Transform.remap`. A pair that needs a level or an amount goes through `transform`."""
        s = _as_lock_target(source)
        d = _as_lock_target(dest)
        check(self._call(_native.lib.medius_device_transform_remap, s._c, d._c))

    def transform_copy(self, source, dest) -> None:
        """Give the destination the source, which stays: a `transform` of `Transform.copy`."""
        s = _as_lock_target(source)
        d = _as_lock_target(dest)
        check(self._call(_native.lib.medius_device_transform_copy, s._c, d._c))

    def query_transforms(self) -> Transforms:
        """`QUERY(TRANSFORMS)` (§4.18): the transform table, a row per entry in the shape
        `transform` takes, so a read entry replays as a set."""
        out = _native.MediusTransforms()
        check(self._call(_native.lib.medius_device_query_transforms, ctypes.byref(out)))
        return transforms_from_c(out)

    def clip(self) -> ClipHandle:
        """A handle to this box's buffered-clip playback (§3.11)."""
        out = ctypes.c_void_p()
        check(self._call(_native.lib.medius_device_clip, ctypes.byref(out)))
        return ClipHandle(out.value, self)

    def catch_events(self, filters: Union[CatchFilter, Sequence[CatchFilter]]) -> EventStream:
        """Subscribe to the catch stream for one filter or a sequence.

        Overlapping subscriptions from different callers collapse into the box's one table; each
        consumer still receives only what it asked for.

        A stream starts with the box's state (the starting state): a `UsageSnapshot` for each class it
        watches, its `direction` `Direction.BOTH`, and the current sticks, triggers, fingers and outputs
        it watches. An output the game hasn't set gives nothing. For a class another stream already
        watches, the state is the class's last event, with that event's stamp. The state comes again
        after a reconnect or a session release, because the stream misses what changes during one.
        """
        seq = [filters] if isinstance(filters, CatchFilter) else list(filters)
        arr = (_native.MediusCatchFilter * len(seq))(*[f._c for f in seq])
        out = ctypes.c_void_p()
        check(
            self._call(
                _native.lib.medius_device_catch_events, arr, len(seq), ctypes.byref(out)
            )
        )
        return EventStream(out.value, self)

    def input_events(self, filters: Union[CatchFilter, Sequence[CatchFilter]]) -> InputStream:
        """Subscribe to decoded input: press and release edges, motion, and a game pad's values.

        Every filter must name an input class and cover both edges of a usage or both signs of an
        axis; build them with `CatchFilter.watch*` or `CatchFilter.all_input()`. A traffic class, a
        keyboard's lights, what the game sends a pad, `everything()`, or a filter narrowed to one edge
        or sign is refused.

        What is held when the stream starts gives no press: a receive adds it to `InputStream.held`,
        and its release is an event.
        """
        seq = [filters] if isinstance(filters, CatchFilter) else list(filters)
        arr = (_native.MediusCatchFilter * len(seq))(*[f._c for f in seq])
        out = ctypes.c_void_p()
        check(
            self._call(
                _native.lib.medius_device_input_events, arr, len(seq), ctypes.byref(out)
            )
        )
        return InputStream(out.value, self)

    def logs(self) -> LogStream:
        out = ctypes.c_void_p()
        check(self._call(_native.lib.medius_device_logs, ctypes.byref(out)))
        return LogStream(out.value, self)
