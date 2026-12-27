"""Controllers through the Python bindings: every sample message in `tests/vectors/pad_v12.json` sent or
caught through Python, and the names, limits and refusals the bindings add."""

import json
import pathlib
import re
import struct

import pytest

from medius import (
    CLIP_MOVES_MAX,
    CLIP_OUTPUTS_MAX,
    CLIP_TRIG_MAX,
    Action,
    Axis,
    Blanket,
    BusEventKind,
    Button,
    CatchClass,
    CatchFilter,
    Class,
    ClipAction,
    ClipBuilder,
    ClipFrameCountError,
    ClipSettings,
    ClipState,
    ClipStatus,
    ClipSource,
    ClipSourceKind,
    ClipTrigger,
    ClipTriggerError,
    ClockDomain,
    Device,
    DeviceInfo,
    DeviceKind,
    Direction,
    Edge,
    FrameType,
    Health,
    InputKind,
    InvalidArgError,
    KbdCaps,
    Key,
    KeyLight,
    LockEntry,
    LockScaleUsageError,
    LockTarget,
    LockTargetKind,
    MockBox,
    Motion,
    MotionKind,
    MouseCaps,
    MoveTiming,
    NotAnInputFilterError,
    PadAxis,
    PadAxisEvent,
    PadButton,
    PadCaps,
    PadEffect,
    PadEffectKind,
    PadHaptic,
    PadKind,
    PadLight,
    PadMotion,
    PadMotionEvent,
    PadMotor,
    PadOutput,
    PadOutputEvent,
    PadStick,
    PadTouch,
    PadTouchAxis,
    PadTouchEvent,
    PadTrigger,
    RelativeDirectionError,
    Rgb,
    Stats,
    Touch,
    TrafficClass,
    Transform,
    TransformOp,
    TransformOpFieldsError,
    TransformValueError,
    TriggerEffect,
    Usage,
    UsageSnapshot,
    _native,
)
from medius._types import clip_trigger_to_c, transform_to_c

_ROOT = pathlib.Path(__file__).resolve().parents[3]
VECTORS = json.loads((_ROOT / "tests" / "vectors" / "pad_v12.json").read_text())["vectors"]
COMMANDS = [v for v in VECTORS if v["direction"] == "pc_to_box"]
EVENTS = [v for v in VECTORS if v["opcode"] == FrameType.PAD_EVENT]
CONTROLS = {
    0: Button,
    1: Key,
    3: Axis,
    12: PadButton,
    13: PadAxis,
    14: PadMotion,
    15: lambda i: PadTouch(i) if i < 2 else PadTouchAxis(i),
    16: PadOutput,
    17: KeyLight,
}
PAD_CAPS = PadCaps(PadKind.DUAL_SENSE, (1 << 64) - 1, 0x3F, 0x3F, 3, 0xFFF)


def by_name(v):
    return v["name"]


def control(f, cls="class", id="id"):
    return CONTROLS[f[cls]](f[id])


def frames(mock, ty):
    recorded = [mock.recorded_frame(i) for i in range(mock.recorded())]
    return [f.payload for f in recorded if f.type == ty]


def framed(ty, payload):
    """`payload` as the box frames it, with a CRC16-CCITT-FALSE."""
    body = bytes([ty, 0, len(payload), 0]) + payload
    crc = 0xFFFF
    for b in body:
        crc ^= b << 8
        for _ in range(8):
            crc = (crc << 1 ^ (0x1021 if crc & 0x8000 else 0)) & 0xFFFF
    return b"\xa5" + body + crc.to_bytes(2, "little")


def catch_filter(f):
    if f["class"] == 13 and f["id"] == 0xFFFF:
        got = CatchFilter.watch_pad_axes()
    elif f["class"] == 13:
        got = CatchFilter.watch_pad_axis(PadAxis(f["id"]))
    elif f["class"] == 14:
        every = f["id"] == 0xFFFF
        got = CatchFilter.watch_pad_motions() if every else CatchFilter.watch_pad_motion(f["id"])
    elif f["class"] == 16:
        every = f["id"] == 0xFFFF
        got = CatchFilter.watch_pad_outputs() if every else CatchFilter.watch_pad_output(f["id"])
    elif f["id"] == 0xFFFF:
        got = CatchFilter.watch_class(Class(f["class"]))
    else:
        got = CatchFilter.watch(control(f))
    return got.with_direction(Direction(f["dir"]))


def motion(m):
    n, v = m["motion"], m["values"]
    if n < 5:
        return Motion.stick(PadStick(n - 3), *v)
    if n < 7:
        return Motion.trigger(PadTrigger(n - 5), *v)
    if n < 9:
        return (Motion.gyro, Motion.accel)[n - 7](*v)
    return Motion.finger(PadTouch(n - 9), *v)


def output(o):
    """The target and value of an OUTPUT, whose value is `None` for a release."""
    if o["class"] == 17:
        target, value = KeyLight(o["id"]), bool(o.get("on"))
    elif o["id"] in (6, 7):
        shape = (o.get(k) for k in ("start", "end", "strength", "hz"))
        target = PadTrigger(o["id"] - 6)
        value = TriggerEffect(PadEffectKind(o.get("type", 0)), *shape)
    else:
        target = PadMotor(o["id"]) if o["id"] < 4 else PadLight(o["id"])
        value = Rgb(o["r"], o["g"], o["b"]) if "r" in o else o.get("level")
    return target, value if o["action"] else None


def clip_of(entries):
    b = ClipBuilder()
    for e in entries:
        if "gap" in e:
            b.gap(e["gap"])
            continue
        b.frame(
            e.get("dx", 0),
            e.get("dy", 0),
            e.get("wheel", 0),
            edges=[(control(g), Action(g["action"])) for g in e.get("edges", [])],
            moves=[motion(m) for m in e.get("moves", [])],
            outputs=[output(o) for o in e.get("outputs", [])],
        )
    return b


def clip_source(f):
    if f["class"] == 10:
        return BusEventKind(f["id"])
    if f["class"] == 16:
        return PadOutput(f["id"])
    if f["id"] == 0xFFFF:
        return Usage.new(Class(f["class"]), 0xFFFF)
    return control(f)


def send(d, op, f):
    if op == FrameType.MOVE:
        now = f["flags"] == 1
        calls = {
            3: lambda *v: (d.move_stick_now if now else d.move_stick)(PadStick.LEFT, *v),
            4: lambda *v: (d.move_stick_now if now else d.move_stick)(PadStick.RIGHT, *v),
            5: lambda *v: (d.move_trigger_now if now else d.move_trigger)(PadTrigger.LEFT, *v),
            6: lambda *v: (d.move_trigger_now if now else d.move_trigger)(PadTrigger.RIGHT, *v),
            7: d.move_gyro_now if now else d.move_gyro,
            8: d.move_accel_now if now else d.move_accel,
            9: lambda *v: (d.move_finger_now if now else d.move_finger)(PadTouch.FIRST, *v),
            10: lambda *v: (d.move_finger_now if now else d.move_finger)(PadTouch.SECOND, *v),
        }
        calls[f["motion"]](*f["values"])
        d.move_axis(motion(f), MoveTiming.NOW if now else MoveTiming.RIDE)
    elif op == FrameType.INJECT:
        d.inject(control(f), Action(f["action"]))
    elif op == FrameType.OUTPUT:
        target, value = output(f)
        d.soft_release(target) if value is None else d.output(target, value)
    elif op == FrameType.LOCK:
        direction = Direction(f["direction"])
        if f["id"] == 0xFFFF:
            d.scale_all(Blanket(f["class"] - 12 + Blanket.PAD_BUTTONS), direction, f["scale"])
        else:
            d.scale(control(f), direction, f["scale"])
    elif op == FrameType.CATCH:
        d.catch_events(catch_filter(f)).close()
    elif op == FrameType.TRANSFORM:
        ends = control(f, "sclass", "sid"), control(f, "dclass", "did")
        t = Transform(TransformOp(f["op"]), *ends, f["level"], f["amount"])
        (d.transform if f["state"] else d.untransform)(t)
    elif op == FrameType.CLIP_APPEND:
        d.clip().append(clip_of(f["entries"]))
    elif op == FrameType.CLIP_SET:
        d.clip().set_autolock([b for b in Blanket if f["value"] >> b & 1])
    elif op == FrameType.CLIP_TRIGGER:
        on, edge, flags = clip_source(f), Edge(f["edge"]), f["flags"]
        if flags & 1:
            marks = bool(flags & 2), f["level"], bool(flags & 4)
            d.clip().bind(ClipTrigger(on, edge, ClipAction(f["action"]), *marks))
        else:
            d.clip().unbind(on, edge, f["level"])
    else:
        raise AssertionError(op)


def test_the_samples_are_all_here():
    assert (len(COMMANDS), len(EVENTS)) == (130, 21)


@pytest.mark.parametrize("v", COMMANDS, ids=by_name)
def test_a_command_sample_is_what_python_sends(v):
    with MockBox() as mock, Device.with_mock(mock) as d:
        send(d, v["opcode"], v["fields"])
        sent = frames(mock, v["opcode"])
    # Closing a stream sends its CATCH again with the state byte clear.
    ending = v["fields"].get("state") == 0
    want = bytearray.fromhex(v["payload"])
    if v["opcode"] == FrameType.CATCH and want[0] in list(Class):
        want[1:4] = b"\xff\xff\x00"  # a usage's class goes on whole
    assert sent[-1 if ending else 0] == want
    if v["opcode"] == FrameType.MOVE:
        assert sent[1:] == sent[:1], "`move_axis` sends what the named move does"


@pytest.mark.parametrize("stick", PadStick)
def test_each_now_move_differs_from_the_plain_one_in_its_flag(stick):
    trigger, finger = PadTrigger(stick), PadTouch(stick)
    with MockBox() as mock, Device.with_mock(mock) as d:
        d.move_stick_now(stick, 1, 2)
        d.move_trigger_now(trigger, 3)
        d.move_gyro_now(4, 5, 6)
        d.move_accel_now(7, 8, 9)
        d.move_finger_now(finger, 10, 11)
        d.move_stick(stick, 1, 2)
        d.move_trigger(trigger, 3)
        d.move_gyro(4, 5, 6)
        d.move_accel(7, 8, 9)
        d.move_finger(finger, 10, 11)
        sent = frames(mock, FrameType.MOVE)
    assert [p[0] for p in sent[:5]] == [3 + stick, 5 + stick, 7, 8, 9 + stick]
    assert [p[-1] for p in sent] == [1] * 5 + [0] * 5
    assert [p[:-1] for p in sent[:5]] == [p[:-1] for p in sent[5:]]


def test_each_clip_builder_verb_makes_the_frame_its_fields_do():
    def build(f):
        with ClipBuilder() as b:
            f(b)
            with MockBox() as mock, Device.with_mock(mock) as d:
                d.clip().append(b)
                return frames(mock, FrameType.CLIP_APPEND)

    effect = TriggerEffect.vibration(1, 2, 3, 40)
    for verb, fields in [
        (lambda b: b.move_stick(PadStick.RIGHT, 1, -2), dict(moves=[Motion.stick(1, 1, -2)])),
        (lambda b: b.move_trigger(PadTrigger.RIGHT, 9), dict(moves=[Motion.trigger(1, 9)])),
        (lambda b: b.move_gyro(1, 2, -3), dict(moves=[Motion.gyro(1, 2, -3)])),
        (lambda b: b.move_accel(1, 2, -3), dict(moves=[Motion.accel(1, 2, -3)])),
        (lambda b: b.move_finger(PadTouch.SECOND, 5, 6), dict(moves=[Motion.finger(1, 5, 6)])),
        (lambda b: b.output(PadTrigger.LEFT, effect), dict(outputs=[(PadTrigger.LEFT, effect)])),
        (lambda b: b.output(PadLight.COLOUR, (1, 2, 3)), dict(outputs=[(PadLight.COLOUR, Rgb(1, 2, 3))])),
        (lambda b: b.release(KeyLight.KANA), dict(outputs=[(KeyLight.KANA, None)])),
    ]:
        assert build(verb) == build(lambda b: b.frame(**fields)) != []


@pytest.mark.parametrize("v", EVENTS, ids=by_name)
def test_an_event_sample_reaches_python_field_for_field(v):
    f, data = v["fields"], v["fields"]["data"]
    with MockBox() as mock, Device.with_mock(mock) as d:
        with d.catch_events(CatchFilter.everything()) as s:
            d.query_stats()  # replied to after the starting states
            while s.try_recv() is not None:
                pass
            mock.push_raw(framed(FrameType.PAD_EVENT, bytes.fromhex(v["payload"])))
            ev = s.recv_timeout(2000)
            assert (ev.ts_us, ev.clock) == (f["ts_us"], ClockDomain(f["clk"]))
            if f["class"] == CatchClass.PAD_AXIS:
                got = ev.pad_axes
                want = PadAxisEvent(*(data[k] for k in ("lx", "ly", "rx", "ry", "lt", "rt")))
                push = mock.push_pad_axes
            elif f["class"] == CatchClass.PAD_MOTION:
                got = ev.pad_motion
                axes = ("gyro_x", "gyro_y", "gyro_z", "accel_x", "accel_y", "accel_z")
                want = PadMotionEvent(*(data[k] for k in axes))
                push = mock.push_pad_motion
            elif f["class"] == CatchClass.PAD_TOUCH:
                got = ev.pad_touch
                want = PadTouchEvent(
                    PadTouch(f["id"]), bool(data["down"]), Touch(data["x"], data["y"])
                )
                push = mock.push_pad_touch
            else:
                got = ev.pad_output
                want = PadOutputEvent(PadOutput(f["id"]))
                want.level = data.get("level", 0) + data.get("peak", 0) + data.get("mask", 0)
                if data.get("ms", 0xFFFF) != 0xFFFF:
                    want.duration_ms = data["ms"]
                if "r" in data:
                    want.colour = Rgb(data["r"], data["g"], data["b"])
                if "effect" in data:
                    shape = (data[k] for k in ("start", "end", "strength", "hz"))
                    raw = bytes.fromhex(data["effect"])
                    want.effect = PadEffect(PadEffectKind(data["type"]), *shape, raw)
                push = mock.push_pad_output
            assert got == want
            payloads = (ev.pad_axes, ev.pad_motion, ev.pad_touch, ev.pad_output)
            assert sum(p is not None for p in payloads) == 1
            # The mock's push is the inverse.
            push(1, ev.ts_us, got)
            assert s.recv_timeout(2000) == ev


def test_every_pad_name_and_limit_is_the_header_s():
    header = (_ROOT / "medius-capi" / "include" / "medius.h").read_text()
    for prefix, kind in {
        "PAD_BUTTON": PadButton,
        "PAD_AXIS": PadAxis,
        "PAD_MOTION": PadMotion,
        "PAD_TOUCH": PadTouch,
        "PAD_MOTOR": PadMotor,
        "PAD_HAPTIC": PadHaptic,
        "PAD_OUTPUT": PadOutput,
        "PAD_STICK": PadStick,
        "PAD_TRIGGER": PadTrigger,
        "PAD_TOUCH_AXIS": PadTouchAxis,
        "PAD_LIGHT": PadLight,
        "KEY_LIGHT": KeyLight,
        "CLIP_SOURCE_KIND": ClipSourceKind,
        "PAD_KIND": PadKind,
        "PAD_EFFECT_KIND": PadEffectKind,
        "LOCK_TARGET_KIND": LockTargetKind,
        "BLANKET": Blanket,
        "BUS_EVENT_KIND": BusEventKind,
        "CLASS": Class,
        "CLIP_ACTION": ClipAction,
        "EDGE": Edge,
        "MOTION_KIND": MotionKind,
        "TRANSFORM_OP": TransformOp,
    }.items():
        named = rf"^    MEDIUS_{prefix}_(?!AXIS_)(\w+) = (\d+),$"  # PAD_TOUCH_AXIS isn't PAD_TOUCH's.
        declared = dict(re.findall(named, header, re.M))
        assert {k: int(n) for k, n in declared.items()} == {m.name: m.value for m in kind}, prefix
    defines = dict(re.findall(r"^#define (MEDIUS_\w+) (\d+)$", header, re.M))
    assert int(defines["MEDIUS_CLIP_MOVES_MAX"]) == CLIP_MOVES_MAX
    assert int(defines["MEDIUS_CLIP_OUTPUTS_MAX"]) == CLIP_OUTPUTS_MAX
    assert int(defines["MEDIUS_CLIP_TRIG_MAX"]) == CLIP_TRIG_MAX
    for name in ("ALL_INPUT_FILTERS", "PAD_EFFECT_BYTES", "PAD_DURATION_NONE"):
        assert int(defines[f"MEDIUS_{name}"]) == getattr(_native, f"MEDIUS_{name}"), name


def test_pad_queries_roundtrip():
    pad = PadCaps(PadKind.DUAL_SENSE, 1 << PadButton.N32 | 1, 0x3F, 0x3E, 2, 1 << 5)
    with MockBox() as mock, Device.with_mock(mock) as d:
        assert not d.caps().has_pad()
        mock.set_pad_caps(pad)
        caps = d.caps()
        assert caps.pad == pad and caps.has_pad()
        assert caps.pad.has_button(PadButton.N32) and not caps.pad.has_button(PadButton.EAST)
        assert caps.pad.has_axis(PadAxis.RIGHT_TRIGGER)
        assert caps.pad.has_motion(PadMotion.GYRO_Y) and not caps.pad.has_motion(PadMotion.GYRO_X)
        assert caps.pad.has_touch(PadTouch.SECOND) and not caps.pad.has_touch(PadTouch.FIRST)
        assert caps.pad.has_output(PadHaptic.RIGHT) and not caps.pad.has_output(PadLight.COLOUR)

        health = Health(*[False] * 11, pad_attached=True)
        mock.set_health(health)
        assert d.query_health() == health
        stats = Stats(*[0] * 13, audio_in_drops=7, audio_out_drops=8)
        mock.set_stats(stats)
        assert d.query_stats() == stats
        mock.set_device_info(DeviceInfo(1, 2, 3, 4, False, False, DeviceKind.PAD, ""))
        assert d.device_info().kind == DeviceKind.PAD


def test_a_pad_lock_reads_back_as_the_control_it_names():
    with MockBox() as mock, Device.with_mock(mock) as d:
        mock.set_pad_caps(PadCaps(PadKind.DUAL_SENSE, 0x10FFFF, 0x3F, 0x3F, 3, 0x7F3))
        d.scale(PadAxis.RIGHT_X, Direction.AGAINST, 40)
        d.scale(PadTouchAxis.SECOND_Y, Direction.POSITIVE, -100)
        d.lock(PadMotor.HIGH, Direction.BOTH)
        d.scale(PadHaptic.LEFT, Direction.BOTH, 200)
        d.scale(LockTarget.pad_effect(PadTrigger.RIGHT), Direction.WITH, 50)
        d.lock(PadLight.COLOUR, Direction.NEGATIVE)
        d.lock(PadButton.GUIDE, Direction.PRESS)
        locks = d.query_locks()
        assert [(e.target.pad, e.target.input, e.direction, e.scale) for e in locks.entries] == [
            (PadAxis.RIGHT_X, None, Direction.AGAINST, 40),
            (PadTouchAxis.SECOND_Y, None, Direction.POSITIVE, -100),
            (PadMotor.HIGH, None, Direction.BOTH, 0),
            (PadHaptic.LEFT, None, Direction.BOTH, 200),
            (PadTrigger.RIGHT, None, Direction.WITH, 50),
            (PadLight.COLOUR, None, Direction.NEGATIVE, 0),
            (None, Usage.pad_button(PadButton.GUIDE), Direction.PRESS, 0),
        ]
        assert [repr(e.target) for e in locks.entries[3:]] == [
            "LockTarget(PAD_HAPTIC, LEFT)",
            "LockTarget(PAD_EFFECT, RIGHT)",
            "LockTarget(PAD_LIGHT, COLOUR)",
            "LockTarget(USAGE, Usage(kind=PAD_BUTTON, id=5))",
        ]
        assert locks.entries[0].target == LockTarget.pad_axis(PadAxis.RIGHT_X) != LockTarget.x()
        assert locks.is_locked(PadMotor.HIGH, Direction.BOTH)
        assert locks.scale_of(LockTarget.pad_haptic(PadHaptic.LEFT), Direction.BOTH) == 200


def test_every_control_enum_works_where_a_usage_or_lock_target_does():
    with MockBox() as mock, Device.with_mock(mock) as d:
        d.press(Button.RIGHT)
        d.soft_release(PadTouch.SECOND)
        d.soft_release(PadLight.GUIDE)
        d.lock(Axis.WHEEL, Direction.BOTH)
        d.lock(Button.LEFT, Direction.BOTH)
        d.transform_swap(PadAxis.LEFT_TRIGGER, PadAxis.RIGHT_TRIGGER)
        d.transform_copy(KeyLight.CAPS_LOCK, PadButton.SOUTH)
        d.transform_copy(PadOutput.HAPTIC_RIGHT, PadOutput.EFFECT_LEFT)
        assert frames(mock, FrameType.INJECT) == [bytes([0, 1, 0, 1]), bytes([15, 1, 0, 0])]
        assert [p[:3] for p in frames(mock, FrameType.LOCK)] == [bytes([3, 2, 0]), bytes([0, 0, 0])]
        assert frames(mock, FrameType.TRANSFORM) == [
            bytes([1, 13, 4, 0, 13, 5, 0, 1]),
            bytes([2, 17, 2, 0, 12, 0, 0, 1]),
            bytes([2, 16, 5, 0, 16, 6, 0, 1]),
        ]
        assert frames(mock, FrameType.OUTPUT) == [bytes([16, 11, 0, 0])]


def test_a_keyboard_light_is_a_held_usage():
    caps = Usage.key_light(KeyLight.CAPS_LOCK)
    with MockBox() as mock, Device.with_mock(mock) as d:
        with d.catch_events(CatchFilter.watch(KeyLight.CAPS_LOCK)) as s:
            lit = UsageSnapshot([caps], Class.KEY_LIGHT, Direction.BOTH)
            mock.push_usages(0, 10, lit)
            ev = s.recv_timeout(2000)
            assert ev.usages == lit and ev.usages.is_held(caps)
        with pytest.raises(NotAnInputFilterError):
            d.input_events(CatchFilter.watch(KeyLight.CAPS_LOCK))


def test_what_is_held_as_a_stream_starts_gives_no_press():
    south, east = Usage.pad_button(PadButton.SOUTH), Usage.pad_button(PadButton.EAST)
    with MockBox() as mock, Device.with_mock(mock) as d:
        with d.input_events(CatchFilter.all_input()) as s:
            mock.push_usages(0, 10, UsageSnapshot([south], Class.PAD_BUTTON, Direction.BOTH))
            mock.push_usages(1, 20, UsageSnapshot([south, east], Class.PAD_BUTTON, Direction.PRESS))
            mock.push_usages(2, 30, UsageSnapshot([east], Class.PAD_BUTTON, Direction.RELEASE))
            got = [s.recv_timeout(2000) for _ in range(2)]
            assert s.held(Class.PAD_BUTTON) == [east]
    assert [(e.kind, e.usage) for e in got] == [
        (InputKind.PRESS, east),
        (InputKind.RELEASE, south),
    ]


def test_input_events_decode_a_pad():
    south, first = Usage.pad_button(PadButton.SOUTH), Usage.pad_touch(PadTouch.FIRST)
    axes = PadAxisEvent(right_x=-5, left_trigger=65535)
    motion = PadMotionEvent(accel_y=1_000_000)
    touch = PadTouchEvent(PadTouch.FIRST, True, Touch(1, 2))
    with MockBox() as mock, Device.with_mock(mock) as d:
        with d.input_events(CatchFilter.all_input()) as s:
            mock.push_usages(0, 10, UsageSnapshot([PadButton.SOUTH], direction=Direction.PRESS))
            mock.push_usages(1, 20, UsageSnapshot([PadTouch.FIRST], direction=Direction.PRESS))
            mock.push_pad_touch(2, 20, touch)
            mock.push_pad_axes(3, 30, axes)
            mock.push_pad_motion(4, 40, motion)
            got = [s.recv_timeout(2000) for _ in range(5)]
            assert s.held(Class.PAD_BUTTON) == [south] and s.held(Class.PAD_TOUCH) == [first]
    assert [(e.kind, e.usage) for e in got[:2]] == [(InputKind.PRESS, south), (InputKind.PRESS, first)]
    assert [(e.kind, e.usage, e.pad_touch, e.pad_axes, e.pad_motion) for e in got[2:]] == [
        (InputKind.PAD_TOUCH, None, touch, None, None),
        (InputKind.PAD_AXES, None, None, axes, None),
        (InputKind.PAD_MOTION, None, None, None, motion),
    ]


def test_a_clip_auto_locks_every_group():
    with MockBox() as mock, Device.with_mock(mock) as d:
        for groups in ([Blanket.PAD_TOUCH], [Blanket.PAD_MOTION, Blanket.KEY_LIGHTS], list(Blanket)):
            mock.set_clip_settings(ClipSettings(autolock=groups))
            assert d.clip().query_config().autolock == groups


def bind(d, on, edge, **fields):
    d.clip().bind(ClipTrigger(on, edge, ClipAction.START, **fields))


@pytest.mark.parametrize(
    "error, call",
    [
        (InvalidArgError, lambda d: d.output(PadMotor.LOW, 65536)),
        (InvalidArgError, lambda d: d.output(PadMotor.LOW, True)),
        (InvalidArgError, lambda d: d.output(PadLight.COLOUR, 0xFF0000)),
        (InvalidArgError, lambda d: d.output(PadLight.MUTE, 3)),
        (InvalidArgError, lambda d: d.output(KeyLight.KANA, 1)),
        (InvalidArgError, lambda d: d.output(PadTrigger.LEFT, TriggerEffect.weapon(1, 5, 8))),
        (InvalidArgError, lambda d: d.output(PadTrigger.LEFT, TriggerEffect(PadEffectKind.OTHER))),
        (InvalidArgError, lambda d: d.press(KeyLight.KANA)),
        (RelativeDirectionError, lambda d: d.lock(KeyLight.KANA, Direction.WITH)),
        (LockScaleUsageError, lambda d: d.scale(PadButton.SOUTH, Direction.BOTH, -1)),
        (TransformOpFieldsError, lambda d: d.transform_copy(PadAxis.LEFT_TRIGGER, PadHaptic.LEFT)),
        (TransformOpFieldsError, lambda d: d.transform_swap(PadHaptic.LEFT, PadMotor.LOW)),
        (TransformValueError, lambda d: d.transform_remap(PadAxis.LEFT_X, PadButton.SOUTH)),
        (TransformValueError, lambda d: d.transform_remap(Key.W, PadAxis.LEFT_Y)),
        (TransformValueError, lambda d: d.transform(Transform.copy(Key.W, Key.A, amount=1))),
        (ClipTriggerError, lambda d: bind(d, PadAxis.LEFT_X, Edge.PRESS)),
        (ClipTriggerError, lambda d: bind(d, PadButton.SOUTH, Edge.PRESS, level=1)),
        (ClipTriggerError, lambda d: bind(d, BusEventKind.RESUME, Edge.PRESS, consume=True)),
        (ClipTriggerError, lambda d: bind(d, PadAxis.LEFT_X, Edge.PRESS, level=1, once_per_run=True)),
        (TypeError, lambda d: d.output(PadButton.SOUTH, 1)),
        (TypeError, lambda d: d.output(PadHaptic.LEFT, 1)),
        (TypeError, lambda d: d.output(PadMotor.LOW, None)),
        (ValueError, lambda d: d.output(PadLight.COLOUR, (256, 0, 0))),
        (TypeError, lambda d: d.press(PadAxis.LEFT_X)),
        (TypeError, lambda d: d.press(0)),
        (TypeError, lambda d: d.lock(PadTrigger.LEFT, Direction.BOTH)),
        (ValueError, lambda d: d.move_gyro(1 << 31, 0, 0)),
        (ValueError, lambda d: d.move_finger(PadTouch.FIRST, 65536, 0)),
        (ValueError, lambda d: d.move_stick(PadTouch.FIRST, 0, 0)),
        (ValueError, lambda d: Transform.copy(PadAxis.LEFT_X, PadAxis.LEFT_Y, amount=1, factor=1)),
        (ValueError, lambda d: d.press(Usage.pad_button(26))),
    ],
)
def test_a_pad_refusal_has_its_own_exception_and_sends_nothing(error, call):
    with MockBox() as mock, Device.with_mock(mock) as d:
        with pytest.raises(error):
            call(d)
        assert mock.recorded() == 0


def test_a_clip_frame_takes_as_many_moves_and_outputs_as_the_limits_say():
    stick, motor = Motion.stick(PadStick.LEFT, 1, 0), (PadMotor.LOW, 1)
    with MockBox() as mock, Device.with_mock(mock) as d:
        for past in (
            dict(moves=[stick] * (CLIP_MOVES_MAX + 1)),
            dict(outputs=[motor] * (CLIP_OUTPUTS_MAX + 1)),
        ):
            with ClipBuilder() as b, pytest.raises(ClipFrameCountError):
                d.clip().append(b.frame(**past))
        # A mouse motion has fields of its own in a frame, and a refused one leaves no frame behind.
        with ClipBuilder() as b:
            with pytest.raises(ValueError):
                b.frame(moves=[Motion.cursor(1, 1)])
            d.clip().append(b)
        assert mock.recorded() == 0
        with ClipBuilder() as b:
            d.clip().append(b.frame(moves=[stick] * CLIP_MOVES_MAX, outputs=[motor] * CLIP_OUTPUTS_MAX))
        (sent,) = frames(mock, FrameType.CLIP_APPEND)
    assert sent == bytes([0xC0, 16]) + bytes([3, 1, *[0] * 7]) * 16 + bytes([16]) + bytes([16, 0, 0, 1, 1, 0]) * 16


def test_a_control_of_another_enum_is_refused():
    # `PadAxis.RIGHT_X` and `Axis.WHEEL` are both 2.
    for call in (
        lambda: CatchFilter.watch_axis(PadAxis.RIGHT_X),
        lambda: CatchFilter.watch_pad_axis(Axis.X),
        lambda: LockTarget.pad_axis(PadMotion.GYRO_X),
        lambda: PadCaps(axes=1).has_axis(PadMotion.GYRO_X),
        lambda: PadCaps(outputs=1).has_output(PadAxis.LEFT_X),
        lambda: ClipSource.axis(PadAxis.RIGHT_X),
        lambda: ClipSource.pad_output(PadAxis.LEFT_X),
        lambda: Usage.button(PadButton.EAST),
        lambda: Usage.key(Button.LEFT),
        lambda: Motion.stick(PadTrigger.LEFT, 1, 1),
        # The action and the edge the other way round.
        lambda: clip_trigger_to_c(ClipTrigger(PadButton.SOUTH, ClipAction.STOP, Edge.RELEASE)),
        lambda: transform_to_c(Transform(Edge.PRESS, PadAxis.LEFT_X, PadAxis.LEFT_Y)),
        lambda: KeyLight(0),
        lambda: KeyLight(64),
    ):
        with pytest.raises(ValueError):
            call()
    # The class enums share one numbering.
    assert CatchFilter.traffic(CatchClass.EMIT, 1) == CatchFilter.traffic(TrafficClass.EMIT, 1)


def test_a_controller_call_converts_a_number_as_move_rel_does():
    with MockBox() as mock, Device.with_mock(mock) as d:
        d.move_rel(12000.9, -1.9)
        d.move_stick(PadStick.RIGHT, 12000.9, -1.9)
        d.move_trigger_now(PadTrigger.LEFT, "7")
        d.move_finger(PadTouch.FIRST, 30000.5, 2.5)
        d.output(PadMotor.LOW, 300.7)
        d.output(PadLight.COLOUR, (0.9, 255.9, 2))
        d.output(PadTrigger.LEFT, TriggerEffect.weapon(2, 5, 7.5))
        d.transform(Transform.copy(PadAxis.LEFT_X, PadAxis.LEFT_Y, amount=70000.5))
        assert [p[1:] for p in frames(mock, FrameType.MOVE)] == [
            struct.pack("<hhB", 12000, -1, 0),
            struct.pack("<iiB", 12000, -1, 0),
            struct.pack("<iB", 7, 1),
            struct.pack("<HHB", 30000, 2, 0),
        ]
        assert [p[4:] for p in frames(mock, FrameType.OUTPUT)] == [
            struct.pack("<H", 300),
            bytes([0, 255, 2]),
            bytes([PadEffectKind.WEAPON, 2, 5, 7, 0]),
        ]
        assert frames(mock, FrameType.TRANSFORM)[0][8:] == struct.pack("<ii", 0, 70000)


def test_transforms_read_back_as_they_were_built():
    built = [
        Transform.copy(PadAxis.RIGHT_TRIGGER, PadMotor.LOW),
        Transform.remap(PadAxis.LEFT_X, PadButton.DPAD_LEFT, level=-16000),
        Transform.remap(Key.W, PadAxis.LEFT_Y, amount=-32768),
        Transform.copy(PadAxis.LEFT_Y, PadAxis.RIGHT_Y, factor=-0.5),
        Transform.swap(PadAxis.LEFT_X, PadAxis.RIGHT_X, factor=2),
        Transform.copy(KeyLight.CAPS_LOCK, PadLight.MUTE, amount=2),
        Transform(TransformOp.REMAP, PadTouchAxis.FIRST_X, Axis.X, amount=32768),
        Transform.remap(Axis.WHEEL, LockTarget.pad_button(PadButton.SOUTH), 1),
        Transform.swap(PadAxis.RIGHT_X, Axis.X, factor=0.05),
        Transform.swap(PadAxis.LEFT_TRIGGER, Button.LEFT, 30000, 65535),
    ]
    assert [(t.level, t.amount) for t in built] == [
        (0, 65536),
        (-16000, 0),
        (0, -32768),
        (0, -32768),
        (0, 131072),
        (0, 2),
        (0, 32768),
        (1, 0),
        (0, 3277),
        (30000, 65535),
    ]
    with MockBox() as mock, Device.with_mock(mock) as d:
        mock.set_pad_caps(PAD_CAPS)
        mock.set_kbd_caps(KbdCaps(255, True, False, False, False, lights=0xFFFF))
        mock.set_mouse_caps(MouseCaps(5, True, True, True, False, False, 1))
        for t in built:
            d.transform(t)
        got = d.query_transforms().entries
        assert got == built
        assert (got[5].source.input, got[5].dest.pad) == (
            Usage.key_light(KeyLight.CAPS_LOCK),
            PadLight.MUTE,
        )
        # A removal with no level takes both sides, and the op and amount don't count.
        d.untransform(Transform.copy(PadAxis.LEFT_X, PadButton.DPAD_LEFT))
        assert d.query_transforms().entries == built[:1] + built[2:]


def test_clip_triggers_read_back_as_they_were_bound():
    built = [
        ClipTrigger(PadButton.SOUTH, Edge.BOTH, ClipAction.START, consume=True),
        ClipTrigger(KeyLight.CAPS_LOCK, Edge.PRESS, ClipAction.STOP),
        ClipTrigger(Axis.WHEEL, Edge.PRESS, ClipAction.TOGGLE, level=-1, once_per_run=True),
        ClipTrigger(PadAxis.LEFT_X, Edge.RELEASE, ClipAction.STOP, True, -16000),
        ClipTrigger(PadMotion.GYRO_Y, Edge.PRESS, ClipAction.PAUSE, level=90000),
        ClipTrigger(PadTouchAxis.SECOND_Y, Edge.PRESS, ClipAction.RESUME, level=20000),
        ClipTrigger(PadMotor.HIGH, Edge.PRESS, ClipAction.RESTART, level=1),
        ClipTrigger(BusEventKind.RESUME, Edge.PRESS, ClipAction.RESTART),
        ClipTrigger(PadAxis.LEFT_X, Edge.RELEASE, ClipAction.STOP, level=16000),
        ClipTrigger(PadAxis.RIGHT_TRIGGER, Edge.BOTH, ClipAction.TOGGLE, level=30000),
    ]
    controls = [
        Usage.pad_button(PadButton.SOUTH),
        Usage.key_light(KeyLight.CAPS_LOCK),
        Axis.WHEEL,
        PadAxis.LEFT_X,
        PadMotion.GYRO_Y,
        PadTouchAxis.SECOND_Y,
        PadOutput.MOTOR_HIGH,
        BusEventKind.RESUME,
        PadAxis.LEFT_X,
        PadAxis.RIGHT_TRIGGER,
    ]
    with MockBox() as mock, Device.with_mock(mock) as d:
        clip = d.clip()
        for t in built:
            clip.bind(t)
        got = d.query_clip_triggers()
        assert got == built
        assert [t.on.control for t in got] == controls
        assert [type(t.on.control) for t in got] == [type(c) for c in controls]
        clip.unbind(PadAxis.LEFT_X, Edge.RELEASE, level=-1)
        assert d.query_clip_triggers() == built[:3] + built[4:]
        clip.bind(built[3])
        clip.unbind(PadAxis.LEFT_X, Edge.RELEASE)
        assert d.query_clip_triggers() == built[:3] + built[4:8] + built[9:]
        # A mouse axis has one edge, whichever is named.
        clip.unbind(Axis.WHEEL, Edge.BOTH)
        assert d.query_clip_triggers() == built[:2] + built[4:8] + built[9:]


def test_a_trigger_and_a_transform_built_from_enums_equal_the_long_form():
    on = ClipTrigger(PadButton.SOUTH, Edge.PRESS, ClipAction.START)
    long = ClipSource.usage(Usage.pad_button(PadButton.SOUTH))
    assert on == ClipTrigger(long, Edge.PRESS, ClipAction.START)
    assert on != ClipTrigger(PadButton.EAST, Edge.PRESS, ClipAction.START)
    assert repr(ClipSource.pad_axis(PadAxis.LEFT_X)) == "ClipSource(<PadAxis.LEFT_X: 0>)"
    swap = Transform(TransformOp.SWAP, PadAxis.LEFT_X, PadAxis.RIGHT_X)
    assert swap == Transform.swap(PadAxis.LEFT_X, LockTarget.pad_axis(PadAxis.RIGHT_X))
    assert swap != Transform.swap(PadAxis.LEFT_X, PadAxis.RIGHT_Y)
    lit = Transform.copy(KeyLight.CAPS_LOCK, PadTouch.SECOND)
    assert lit.source == LockTarget.key_light(KeyLight.CAPS_LOCK)
    assert lit.dest == LockTarget.pad_touch(PadTouch.SECOND)
    lock = LockEntry(PadAxis.LEFT_X, False, Direction.POSITIVE, 0)
    assert lock.target == LockTarget.pad_axis(PadAxis.LEFT_X)
    assert ClipStatus(ClipState.IDLE, *[0] * 10, [PadTouch.FIRST]).is_held(PadTouch.FIRST)
    assert Motion.stick(PadStick.LEFT, 1, 2) == Motion.stick(PadStick.LEFT, 1, 2)
    assert Motion.stick(PadStick.LEFT, 1, 2) != Motion.stick(PadStick.RIGHT, 1, 2)
    assert repr(Motion.stick(PadStick.RIGHT, 1, -2)) == "Motion.STICK(id=1, x=1, y=-2)"
