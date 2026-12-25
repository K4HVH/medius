"""Buffered clip playback: the clip-entry builder and clip handle (§3.11)."""

from __future__ import annotations

import ctypes
from typing import Iterable, Optional, Sequence, Tuple, Union

from . import _native
from ._enums import Action, Blanket, Direction, Edge, MotionKind, PadStick, PadTouch, PadTrigger
from ._errors import check
from ._handle import Handle
from ._types import (
    ClipPacketTrigger,
    ClipSettings,
    ClipSource,
    ClipStatus,
    ClipTrigger,
    Motion,
    OutputTarget,
    OutputValue,
    Setup,
    Usage,
    _as_clip_source,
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
    clip_packet_trigger_to_c,
    clip_settings_from_c,
    clip_status_from_c,
    clip_trigger_to_c,
    setup_to_c,
)


def _frame_move(frame, motion: Motion, what: str):
    if not isinstance(motion, Motion):
        raise TypeError(f"{what} must be a Motion, got {type(motion).__name__}")
    lib, m = _native.lib, motion._c
    kind = MotionKind(m.kind)
    if kind == MotionKind.STICK:
        check(lib.medius_clip_frame_move_stick(frame, m.id, m.x, m.y))
    elif kind == MotionKind.TRIGGER:
        check(lib.medius_clip_frame_move_trigger(frame, m.id, m.x))
    elif kind == MotionKind.GYRO:
        check(lib.medius_clip_frame_move_gyro(frame, m.x, m.y, m.z))
    elif kind == MotionKind.ACCEL:
        check(lib.medius_clip_frame_move_accel(frame, m.x, m.y, m.z))
    elif kind == MotionKind.FINGER:
        check(lib.medius_clip_frame_move_finger(frame, m.id, m.x, m.y))
    else:
        raise ValueError(f"{what} is a mouse motion; give it as dx, dy, wheel or pan")


class ClipBuilder(Handle):
    """Builds a buffered-clip entry stream; pass it to `ClipHandle.append`, then `clear()` to reuse it."""

    _free = "medius_clip_builder_free"
    _exclusive = True

    def __init__(self):
        super().__init__(_native.lib.medius_clip_builder_new())
        if not self._handle:
            raise MemoryError("clip builder allocation failed")

    def clear(self) -> "ClipBuilder":
        """Clear the stream to reuse the builder after an append."""
        check(self._call(_native.lib.medius_clip_builder_clear))
        return self

    def byte_len(self) -> int:
        """Ring bytes the entries take, to check against `ClipStatus.free` before an append."""
        return int(self._call(_native.lib.medius_clip_builder_byte_len))

    def gap(self, frames: int) -> "ClipBuilder":
        """Emit nothing for `frames` native frames (0 is a no-op)."""
        check(self._call(_native.lib.medius_clip_builder_gap, _u16(frames, "frames")))
        return self

    def move(self, dx: int, dy: int) -> "ClipBuilder":
        """A cursor-motion frame."""
        check(self._call(_native.lib.medius_clip_builder_move, _i16(dx, "dx"), _i16(dy, "dy")))
        return self

    def wheel(self, dz: int) -> "ClipBuilder":
        """A wheel frame."""
        check(self._call(_native.lib.medius_clip_builder_wheel, _i16(dz, "dz")))
        return self

    def pan(self, dpan: int) -> "ClipBuilder":
        """A pan (horizontal scroll) frame."""
        check(self._call(_native.lib.medius_clip_builder_pan, _i16(dpan, "dpan")))
        return self

    def press(self, usage: Usage) -> "ClipBuilder":
        """A frame pressing a usage, as `Device.press` does."""
        check(self._call(_native.lib.medius_clip_builder_press, _as_usage(usage)._c))
        return self

    def release(self, target: Union[Usage, OutputTarget]) -> "ClipBuilder":
        """A frame soft-releasing a usage (a hold on the real device stays), or giving an output back
        to the game, as `Device.soft_release` does."""
        lib = _native.lib
        if _is_output(target):
            check(self._call(lib.medius_clip_builder_release_output, _output_target(target)))
        else:
            check(self._call(lib.medius_clip_builder_release, _as_usage(target)._c))
        return self

    def force_release(self, usage: Usage) -> "ClipBuilder":
        """A frame force-releasing a usage, masking a hold on the real device too."""
        check(self._call(_native.lib.medius_clip_builder_force_release, _as_usage(usage)._c))
        return self

    def edge(self, usage: Usage, action: Action = Action.PRESS) -> "ClipBuilder":
        """A one-edge frame for any usage with an explicit `Action`."""
        action = _enum(action, Action, "action")
        check(self._call(_native.lib.medius_clip_builder_edge, _as_usage(usage)._c, int(action)))
        return self

    def move_stick(self, stick: PadStick, x: int, y: int) -> "ClipBuilder":
        """A frame moving a stick, as `Device.move_stick_now` does. When the clip ends or stops, each
        control it moved goes back to what the `Device.move_*` calls last set."""
        stick = int(_enum(stick, PadStick, "stick"))
        x, y = _i32(x, "x"), _i32(y, "y")
        check(self._call(_native.lib.medius_clip_builder_move_stick, stick, x, y))
        return self

    def move_trigger(self, trigger: PadTrigger, value: int) -> "ClipBuilder":
        """A frame moving a trigger, as `Device.move_trigger_now` does; see `move_stick`."""
        trigger = int(_enum(trigger, PadTrigger, "trigger"))
        value = _i32(value, "value")
        check(self._call(_native.lib.medius_clip_builder_move_trigger, trigger, value))
        return self

    def move_gyro(self, x: int, y: int, z: int) -> "ClipBuilder":
        """A frame moving the gyro, as `Device.move_gyro_now` does; see `move_stick`."""
        x, y, z = _i32(x, "x"), _i32(y, "y"), _i32(z, "z")
        check(self._call(_native.lib.medius_clip_builder_move_gyro, x, y, z))
        return self

    def move_accel(self, x: int, y: int, z: int) -> "ClipBuilder":
        """A frame moving the accelerometer, as `Device.move_accel_now` does; see `move_stick`."""
        x, y, z = _i32(x, "x"), _i32(y, "y"), _i32(z, "z")
        check(self._call(_native.lib.medius_clip_builder_move_accel, x, y, z))
        return self

    def move_finger(self, finger: PadTouch, x: int, y: int) -> "ClipBuilder":
        """A frame moving an injected finger, as `Device.move_finger_now` does; see `move_stick`."""
        finger = int(_enum(finger, PadTouch, "finger"))
        x, y = _finger_at(x, y)
        check(self._call(_native.lib.medius_clip_builder_move_finger, finger, x, y))
        return self

    def output(self, target: OutputTarget, value: OutputValue) -> "ClipBuilder":
        """A frame setting an output, as `Device.output` does. When the clip ends or stops, the output
        goes back to what `Device.output` last set, or to the game's value. `ClipHandle.append` checks
        that the target takes the value."""
        target, value = _output_target(target), _output_value(value)
        check(self._call(_native.lib.medius_clip_builder_output, target, value))
        return self

    def raw(self, ep: int, direction: Direction, data: bytes) -> "ClipBuilder":
        """A frame carrying one raw report, as `Device.raw` sends one."""
        direction = _enum(direction, Direction, "direction")
        buf, n = _bytes_buf(data, "data")
        check(self._call(_native.lib.medius_clip_builder_raw, _u8(ep, "ep"), int(direction), buf, n))
        return self

    def transfer(self, ep: int, setup: Setup, out: bytes = b"") -> "ClipBuilder":
        """A frame carrying one control transfer, as `Device.transfer` runs one, with a 4 s timeout."""
        buf, n = _bytes_buf(out, "out")
        check(
            self._call(_native.lib.medius_clip_builder_transfer, _u8(ep, "ep"), setup_to_c(setup), buf, n)
        )
        return self

    def frame(
        self,
        dx: int = 0,
        dy: int = 0,
        wheel: int = 0,
        pan: int = 0,
        edges: Iterable[Tuple[Usage, Action]] = (),
        raw: Iterable[Tuple[int, Direction, bytes]] = (),
        transfers: Iterable[Union[Tuple[int, Setup], Tuple[int, Setup, bytes]]] = (),
        moves: Iterable[Motion] = (),
        outputs: Iterable[Tuple[OutputTarget, Optional[OutputValue]]] = (),
    ) -> "ClipBuilder":
        """A general content frame, everything in it emitted on the same frame: motion, wheel and pan
        deltas, `(Usage, Action)` edges, `(ep, direction, bytes)` raw reports, `(ep, setup)` or
        `(ep, setup, out_bytes)` transfers, pad `moves` (`Motion.stick` and the rest, see
        `move_stick`) and `(target, value)` outputs (see `output`), whose value `None` gives the output
        back to the game."""
        lib = _native.lib
        frame = lib.medius_clip_frame_new()
        if not frame:
            raise MemoryError("clip frame allocation failed")
        try:
            check(lib.medius_clip_frame_move(frame, _i16(dx, "dx"), _i16(dy, "dy")))
            check(lib.medius_clip_frame_wheel(frame, _i16(wheel, "wheel")))
            check(lib.medius_clip_frame_pan(frame, _i16(pan, "pan")))
            for i, (usage, action) in enumerate(edges or ()):
                action = _enum(action, Action, f"edges[{i}].action")
                check(lib.medius_clip_frame_edge(frame, _as_usage(usage)._c, int(action)))
            for i, (ep, direction, data) in enumerate(raw or ()):
                direction = _enum(direction, Direction, f"raw[{i}].direction")
                buf, n = _bytes_buf(data, f"raw[{i}].bytes")
                ep = _u8(ep, f"raw[{i}].ep")
                check(lib.medius_clip_frame_raw(frame, ep, int(direction), buf, n))
            for i, item in enumerate(transfers or ()):
                if not isinstance(item, (tuple, list)) or len(item) not in (2, 3):
                    raise ValueError(
                        f"transfers[{i}] must be (ep, setup) or (ep, setup, out_bytes), got {item!r}"
                    )
                ep, setup = item[0], item[1]
                out = item[2] if len(item) == 3 else b""
                buf, n = _bytes_buf(out, f"transfers[{i}].out")
                ep = _u8(ep, f"transfers[{i}].ep")
                check(lib.medius_clip_frame_transfer(frame, ep, setup_to_c(setup), buf, n))
            for i, motion in enumerate(moves or ()):
                _frame_move(frame, motion, f"moves[{i}]")
            for target, value in outputs or ():
                target = _output_target(target)
                if value is None:
                    check(lib.medius_clip_frame_release_output(frame, target))
                else:
                    check(lib.medius_clip_frame_output(frame, target, _output_value(value)))
            check(self._call(lib.medius_clip_builder_frame, frame))
        finally:
            lib.medius_clip_frame_free(frame)
        return self


class ClipHandle(Handle):
    """A handle to one box's buffered-clip playback, from `Device.clip`; keep one handle per clip
    session.

    A trigger runs a clip verb on the box with no host round trip. There are two kinds. A
    `ClipTrigger` (`bind`) fires on a native control, what the game sends a pad, a keyboard's light or
    a bus event; `Device.query_clip_triggers` reads them back. A `ClipPacketTrigger` (`bind_packet`)
    fires on a packet crossing a traffic surface; `query_config` reads them back. `clear_triggers`
    removes both.
    """

    _free = "medius_clip_free"

    def __init__(self, handle, device=None):
        super().__init__(handle)
        self._device = device  # keep the device alive while the handle is open

    def append(self, builder: ClipBuilder):
        """Append the builder's entries to the ring as whole-entry frames; a refusal sends nothing."""
        check(self._call(lambda c: builder._call(lambda b: _native.lib.medius_clip_append(c, b))))

    def set_autolock(self, scope: Optional[Sequence[Blanket]] = None):
        """Auto-lock these input groups while the clip plays (clip-owned, released on stop). The box reads the scope as playback starts. `Blanket.PAD_MOTORS` raises `AutolockBlanketError`."""
        groups = [int(_enum(b, Blanket, "scope")) for b in (scope or [])]
        arr = (_native.u8 * len(groups))(*groups)
        ptr = ctypes.cast(arr, ctypes.POINTER(_native.u8)) if groups else ctypes.POINTER(_native.u8)()
        check(self._call(_native.lib.medius_clip_set_autolock, ptr, len(groups)))

    def set_loop(self, on: bool):
        """Loop playback at the clip end (retained mode only)."""
        check(self._call(_native.lib.medius_clip_set_loop, 1 if on else 0))

    def set_retain(self, on: bool):
        """Retain the loaded clip so it can rewind and replay (False = streaming, the default). Set before the first append."""
        check(self._call(_native.lib.medius_clip_set_retain, 1 if on else 0))

    def set_ride(self, on: bool):
        """Make clip motion ride native reports; with False (the default) it is emitted at once.
        While rendering is on with a profile armed, this applies to wheel and pan only."""
        check(self._call(_native.lib.medius_clip_set_ride, 1 if on else 0))

    def bind(self, trigger: ClipTrigger):
        """Add or overwrite a trigger, keyed by its source, edge and level's sign: its action runs on
        the box with no host round trip.

        A trigger the box would refuse raises `ClipTriggerError` before anything is sent, and the
        message says why:

        - a number with no `level`, or a `level` on a usage or bus event;
        - `Edge.BOTH` on anything but a usage;
        - any edge but `Edge.PRESS` on a mouse axis;
        - `consume` on a bus event;
        - `once_per_run` on anything but a mouse axis.

        The box holds up to `CLIP_TRIG_MAX`; `Device.query_clip_triggers` reads them back.
        """
        check(self._call(_native.lib.medius_clip_bind, clip_trigger_to_c(trigger)))

    def unbind(self, on: Union[ClipSource, Usage], edge: Edge, level: int = 0):
        """Remove the trigger on `on`'s `edge`; for a number, on both sides of 0. With a `level`, remove
        only the one on that side of 0. `on` is anything `ClipTrigger` takes."""
        on, edge = _as_clip_source(on)._c, int(_enum(edge, Edge, "edge"))
        if level:
            level = _i32(level, "level")
            check(self._call(_native.lib.medius_clip_unbind_past, on, edge, level))
        else:
            check(self._call(_native.lib.medius_clip_unbind, on, edge))

    def bind_packet(self, trigger: ClipPacketTrigger):
        """Add or overwrite a packet trigger: a matching packet fires its action on the box's next
        tick, with no host round trip. Binding a held key overwrites it.

        A trigger the box would refuse raises `ClipPacketTriggerError` before anything is sent, and
        the message says why:

        - `traffic_class` ``BUS`` or ``CLIP_TRANSFER``;
        - a match longer than `PKT_MATCH_MAX` bytes, or not the length of its mask;
        - a direction the class never carries: ``OUT`` on ``HID_IN`` or ``EMIT``, ``IN`` on
          ``HID_OUT``;
        - a match bit outside its mask, which no packet can equal;
        - ``consume`` on ``CONTROL``;
        - a ``selector_len`` without ``once_per_run``;
        - ``once_per_run`` without one stream (a class other than ``CONTROL``, a concrete ``id``, and
          ``IN`` or ``OUT``), without match bytes past its selector, or with no masked bit in them.

        A bearing-relative direction raises `RelativeDirectionError`.

        Three checks happen only on the box: a consuming trigger needs
        `Device.allow_imperfect_clones`, the set holds at most `CLIP_PKT_TRIG_MAX` triggers, and
        their match bytes share a `CLIP_PKT_MATCH_POOL`-byte pool. A refused bind leaves the set as
        it was: a new key is not held, and a held key keeps its previous trigger, action and flags.
        To confirm a bind, compare what `query_config` reads back with what was bound.
        """
        c = clip_packet_trigger_to_c(trigger)
        check(self._call(_native.lib.medius_clip_bind_packet, ctypes.byref(c)))

    def unbind_packet(self, trigger: ClipPacketTrigger):
        """Remove the packet trigger keyed by `trigger`'s ``(traffic_class, id, direction,
        match_bytes, mask)``, ignoring its other fields. A key the box cannot hold is refused as
        `bind_packet` refuses it: class, lengths, direction, and a match bit outside the mask."""
        c = clip_packet_trigger_to_c(trigger, key_only=True)
        check(self._call(_native.lib.medius_clip_unbind_packet, ctypes.byref(c)))

    def clear_triggers(self):
        """Remove every trigger, of both kinds."""
        check(self._call(_native.lib.medius_clip_clear_triggers))

    def start(self):
        """Rewind and play (resume from a pause)."""
        check(self._call(_native.lib.medius_clip_start))

    def stop(self):
        """Stop, flush a streaming clip (rewind a retained one) and release the clip auto-lock. Each
        control the clip drove goes back to what `Device` last asked for, as it does when a clip
        ends."""
        check(self._call(_native.lib.medius_clip_stop))

    def pause(self):
        """Halt mid-clip, keeping the cursor and held input."""
        check(self._call(_native.lib.medius_clip_pause))

    def resume(self):
        """Continue from the paused cursor."""
        check(self._call(_native.lib.medius_clip_resume))

    def restart(self):
        """Force a rewind and play, even mid-playback."""
        check(self._call(_native.lib.medius_clip_restart))

    def toggle(self):
        """Toggle: play if idle/paused, stop if playing."""
        check(self._call(_native.lib.medius_clip_toggle))

    def clear(self):
        """Discard the loaded clip, free the ring, and clear a fault."""
        check(self._call(_native.lib.medius_clip_clear))

    def finalize(self):
        """Finalize a retained clip: fix its end so it can replay and loop."""
        check(self._call(_native.lib.medius_clip_finalize))

    def lost(self) -> bool:
        """Whether the box dropped the clip appended since the last `clear` (the device chip
        restarted, the box released the session, or a reconnect found the clip gone). Goes true once
        the box can take a reload; the next `append` or `clear` resets it."""
        return bool(self._call(_native.lib.medius_clip_lost))

    def query_status(self) -> ClipStatus:
        """The ring depth, progress, and playback counters; recover a `FAULTED` state with
        `clear`."""
        out = _native.MediusClipStatus()
        check(self._call(_native.lib.medius_clip_query_status, ctypes.byref(out)))
        return clip_status_from_c(out)

    def query_config(self) -> ClipSettings:
        """The clip configuration: autolock, loop, retain, finalized and packet triggers."""
        out = _native.MediusClipSettings()
        check(self._call(_native.lib.medius_clip_query_config, ctypes.byref(out)))
        return clip_settings_from_c(out)
