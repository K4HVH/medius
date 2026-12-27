//! Controllers across the C ABI: each sample message in `tests/vectors/pad_v12.json` sent, read back or
//! caught through C, with the crate's decoder as the reference.

use std::ptr;

use medius::FrameType;
use serde_json::Value;

use super::pass_start;
use crate::*;

fn vectors() -> Vec<Value> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../tests/vectors/pad_v12.json");
    let all: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    all["vectors"].as_array().unwrap().clone()
}

fn payload(v: &Value) -> Vec<u8> {
    let s = v["payload"].as_str().unwrap();
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}

fn int(v: &Value) -> i64 {
    v.as_i64().unwrap_or_else(|| panic!("a number: {v}"))
}

fn byte(v: &Value) -> u8 {
    int(v).try_into().unwrap()
}

// `payload` as the box frames it, with a CRC16-CCITT-FALSE.
fn framed(ty: FrameType, payload: &[u8]) -> Vec<u8> {
    let mut frame = vec![0xA5, ty as u8, 0, payload.len() as u8, 0];
    frame.extend_from_slice(payload);
    let crc = frame[1..].iter().fold(0xFFFF_u16, |crc, b| {
        (0..8).fold(crc ^ (u16::from(*b) << 8), |c, _| {
            (c << 1) ^ if c & 0x8000 != 0 { 0x1021 } else { 0 }
        })
    });
    frame.extend_from_slice(&crc.to_le_bytes());
    frame
}

fn mock_device(mock: *mut MediusMockBox) -> *mut MediusDevice {
    let mut dev: *mut MediusDevice = ptr::null_mut();
    assert_eq!(
        unsafe { medius_device_with_mock(mock, &mut dev) },
        MediusStatus::Ok
    );
    dev
}

fn usage(v: &Value) -> MediusUsage {
    MediusUsage {
        kind: byte(&v["class"]),
        id: int(&v["id"]) as u16,
    }
}

fn output_target(v: &Value) -> MediusOutputTarget {
    let id = byte(&v["id"]);
    match (int(&v["class"]), id) {
        (16, 0..=3) => medius_output_target_pad_motor(id),
        (16, 6..=7) => medius_output_target_pad_trigger(id - 6),
        (16, _) => medius_output_target_pad_light(id),
        (17, _) => medius_output_target_key_light(id),
        (c, _) => panic!("class {c}"),
    }
}

fn output_value(v: &Value) -> MediusOutputValue {
    let n = |k: &str| byte(&v[k]);
    if let Some(level) = v.get("level") {
        return medius_output_value_level(int(level) as i32);
    }
    if let Some(on) = v.get("on") {
        return medius_output_value_on(int(on) != 0);
    }
    if v.get("r").is_some() {
        return medius_output_value_colour(n("r"), n("g"), n("b"));
    }
    let (start, end, strength) = (n("start"), n("end"), n("strength"));
    medius_output_value_effect(match n("type") {
        0 => medius_trigger_effect_off(),
        1 => medius_trigger_effect_feedback(start, end, strength),
        2 => medius_trigger_effect_weapon(start, end, strength),
        3 => medius_trigger_effect_vibration(start, end, strength, n("hz")),
        t => panic!("effect {t}"),
    })
}

unsafe fn send_move(dev: *mut MediusDevice, f: &Value) -> MediusStatus {
    let v: Vec<i32> = f["values"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| int(v) as i32)
        .collect();
    let motion = byte(&f["motion"]);
    unsafe {
        match (motion, f["flags"] == 1) {
            (3 | 4, false) => medius_device_move_stick(dev, motion - 3, v[0], v[1]),
            (3 | 4, true) => medius_device_move_stick_now(dev, motion - 3, v[0], v[1]),
            (5 | 6, false) => medius_device_move_trigger(dev, motion - 5, v[0]),
            (5 | 6, true) => medius_device_move_trigger_now(dev, motion - 5, v[0]),
            (7, false) => medius_device_move_gyro(dev, v[0], v[1], v[2]),
            (7, true) => medius_device_move_gyro_now(dev, v[0], v[1], v[2]),
            (8, false) => medius_device_move_accel(dev, v[0], v[1], v[2]),
            (8, true) => medius_device_move_accel_now(dev, v[0], v[1], v[2]),
            (_, false) => medius_device_move_finger(dev, motion - 9, v[0] as u16, v[1] as u16),
            (_, true) => medius_device_move_finger_now(dev, motion - 9, v[0] as u16, v[1] as u16),
        }
    }
}

fn clip_source(f: &Value) -> MediusClipSource {
    let id = int(&f["id"]) as u8;
    match int(&f["class"]) {
        3 => medius_clip_source_axis(id),
        10 => medius_clip_source_bus(id),
        13 => medius_clip_source_pad_axis(id),
        14 => medius_clip_source_pad_motion(id),
        15 if id >= 2 => medius_clip_source_pad_touch_axis(id),
        16 => medius_clip_source_pad_output(id),
        _ => medius_clip_source_usage(usage(f)),
    }
}

fn lock_target(class: &Value, id: &Value) -> MediusLockTarget {
    let id = byte(id);
    match int(class) {
        0 => medius_lock_target_usage(medius_usage_button(id)),
        1 => medius_lock_target_usage(medius_usage_key(id)),
        3 => medius_lock_target_axis(id),
        12 => medius_lock_target_usage(medius_usage_pad_button(id)),
        13 => medius_lock_target_pad_axis(id),
        14 => medius_lock_target_pad_motion(id),
        15 if id < 2 => medius_lock_target_usage(medius_usage_pad_touch(id)),
        15 => medius_lock_target_pad_touch_axis(id),
        16 if id < 4 => medius_lock_target_pad_motor(id),
        16 if id < 6 => medius_lock_target_pad_haptic(id),
        16 if id < 8 => medius_lock_target_pad_effect(id - 6),
        16 => medius_lock_target_pad_light(id),
        17 => medius_lock_target_usage(medius_usage_key_light(id)),
        c => panic!("class {c}"),
    }
}

fn catch_filter(f: &Value) -> MediusCatchFilter {
    let filter = match (int(&f["class"]), int(&f["id"]) == 0xFFFF) {
        (13, true) => medius_catch_filter_watch_pad_axes(),
        (13, false) => medius_catch_filter_watch_pad_axis(byte(&f["id"])),
        (14, true) => medius_catch_filter_watch_pad_motions(),
        (14, false) => medius_catch_filter_watch_pad_motion(byte(&f["id"])),
        (16, true) => medius_catch_filter_watch_pad_outputs(),
        (16, false) => medius_catch_filter_watch_pad_output(byte(&f["id"])),
        (_, true) => medius_catch_filter_watch_class(byte(&f["class"])),
        (_, false) => medius_catch_filter_watch(usage(f)),
    };
    medius_catch_filter_with_direction(filter, byte(&f["dir"]))
}

unsafe fn frame_move(frame: *mut MediusClipFrame, m: &Value) -> MediusStatus {
    let v: Vec<i32> = m["values"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| int(v) as i32)
        .collect();
    unsafe {
        match byte(&m["motion"]) {
            k @ 3..=4 => medius_clip_frame_move_stick(frame, k - 3, v[0], v[1]),
            k @ 5..=6 => medius_clip_frame_move_trigger(frame, k - 5, v[0]),
            7 => medius_clip_frame_move_gyro(frame, v[0], v[1], v[2]),
            8 => medius_clip_frame_move_accel(frame, v[0], v[1], v[2]),
            k => medius_clip_frame_move_finger(frame, k - 9, v[0] as u16, v[1] as u16),
        }
    }
}

unsafe fn clip_of(entries: &Value) -> *mut MediusClipBuilder {
    let none = vec![];
    let builder = medius_clip_builder_new();
    for e in entries.as_array().unwrap() {
        if let Some(gap) = e.get("gap") {
            unsafe { medius_clip_builder_gap(builder, int(gap) as u16) };
            continue;
        }
        let n = |k: &str| e.get(k).map_or(0, |v| int(v) as i16);
        let frame = medius_clip_frame_new();
        unsafe {
            medius_clip_frame_move(frame, n("dx"), n("dy"));
            medius_clip_frame_wheel(frame, n("wheel"));
            for g in e.get("edges").and_then(Value::as_array).unwrap_or(&none) {
                let status = medius_clip_frame_edge(frame, usage(g), byte(&g["action"]));
                assert_eq!(status, MediusStatus::Ok);
            }
            for m in e.get("moves").and_then(Value::as_array).unwrap_or(&none) {
                assert_eq!(frame_move(frame, m), MediusStatus::Ok);
            }
            for o in e.get("outputs").and_then(Value::as_array).unwrap_or(&none) {
                let status = if o["action"] == 0 {
                    medius_clip_frame_release_output(frame, output_target(o))
                } else {
                    medius_clip_frame_output(frame, output_target(o), output_value(o))
                };
                assert_eq!(status, MediusStatus::Ok);
            }
            medius_clip_builder_frame(builder, frame);
            medius_clip_frame_free(frame);
        }
    }
    builder
}

unsafe fn send(dev: *mut MediusDevice, clip: *mut MediusClip, op: u8, f: &Value) -> MediusStatus {
    unsafe {
        match op {
            0x03 => medius_device_inject(dev, usage(f), byte(&f["action"])),
            0x01 => send_move(dev, f),
            0x1F if f["action"] == 0 => medius_device_release_output(dev, output_target(f)),
            0x1F => medius_device_output(dev, output_target(f), output_value(f)),
            0x0A => {
                let (dir, scale) = (byte(&f["direction"]), int(&f["scale"]) as i16);
                if f["id"] == 0xFFFF {
                    let blanket = byte(&f["class"]) - 12 + MediusBlanket::PadButtons as u8;
                    medius_device_scale_all(dev, blanket, dir, scale)
                } else {
                    medius_device_scale(dev, lock_target(&f["class"], &f["id"]), dir, scale)
                }
            }
            0x0B => {
                let mut stream: *mut MediusEventStream = ptr::null_mut();
                let status = medius_device_catch_events(dev, &catch_filter(f), 1, &mut stream);
                medius_event_stream_free(stream);
                status
            }
            0x1E => {
                let t = MediusTransform {
                    op: byte(&f["op"]),
                    source: lock_target(&f["sclass"], &f["sid"]),
                    dest: lock_target(&f["dclass"], &f["did"]),
                    level: int(&f["level"]) as i32,
                    amount: int(&f["amount"]) as i32,
                };
                if f["state"] == 0 {
                    medius_device_untransform(dev, &t)
                } else {
                    medius_device_transform(dev, &t)
                }
            }
            0x12 => {
                let builder = clip_of(&f["entries"]);
                let status = medius_clip_append(clip, builder);
                medius_clip_builder_free(builder);
                status
            }
            0x14 => medius_clip_set_autolock(clip, int(&f["value"]) as u16),
            0x15 => {
                let (flags, edge) = (byte(&f["flags"]), byte(&f["edge"]));
                let (on, level) = (clip_source(f), int(&f["level"]) as i32);
                match (flags & 1, level) {
                    (0, 0) => medius_clip_unbind(clip, on, edge),
                    (0, _) => medius_clip_unbind_past(clip, on, edge, level),
                    _ => medius_clip_bind(
                        clip,
                        MediusClipTrigger {
                            on,
                            level,
                            edge,
                            action: byte(&f["action"]),
                            consume: flags >> 1 & 1,
                            once_per_run: flags >> 2 & 1,
                        },
                    ),
                }
            }
            other => panic!("opcode {other:#x}"),
        }
    }
}

#[test]
fn every_command_sample_is_what_the_c_abi_sends() {
    let mut seen = 0;
    for v in vectors() {
        if v["direction"] != "pc_to_box" {
            continue;
        }
        seen += 1;
        let (name, op) = (&v["name"], byte(&v["opcode"]));
        let mock = medius_mock_new();
        let dev = mock_device(mock);
        let mut clip: *mut MediusClip = ptr::null_mut();
        assert_eq!(
            unsafe { medius_device_clip(dev, &mut clip) },
            MediusStatus::Ok
        );
        assert_eq!(
            unsafe { send(dev, clip, op, &v["fields"]) },
            MediusStatus::Ok,
            "{name}"
        );
        let frames = unsafe { &(*mock).inner }.recorded_frames();
        let mut sent = frames.into_iter().filter(|f| f.ty as u8 == op);
        // Freeing a stream sends its CATCH again with the state byte clear.
        let frame = if v["fields"]["state"] == 0 {
            sent.next_back()
        } else {
            sent.next()
        };
        let mut want = payload(&v);
        if op == FrameType::Catch as u8 && medius::Class::from_u8(want[0]).is_some() {
            want[1..4].copy_from_slice(&[0xFF, 0xFF, 0]); // a usage's class goes on whole
        }
        assert_eq!(frame.unwrap().payload, want, "{name}");
        unsafe {
            medius_clip_free(clip);
            medius_device_free(dev);
            medius_mock_free(mock);
        }
    }
    assert_eq!(seen, 130);
}

#[test]
fn every_event_sample_crosses_field_for_field() {
    let mut seen = 0;
    for v in vectors() {
        if byte(&v["opcode"]) != FrameType::PadEvent as u8 {
            continue;
        }
        seen += 1;
        let (name, f, d) = (&v["name"], &v["fields"], &v["fields"]["data"]);
        let mock = medius_mock_new();
        let dev = mock_device(mock);
        let mut stream: *mut MediusEventStream = ptr::null_mut();
        let every = medius_catch_filter_everything();
        assert_eq!(
            unsafe { medius_device_catch_events(dev, &every, 1, &mut stream) },
            MediusStatus::Ok
        );
        unsafe { pass_start(dev, stream) };
        let sample = framed(FrameType::PadEvent, &payload(&v));
        unsafe { medius_mock_push_raw(mock, sample.as_ptr(), sample.len()) };
        let mut ev: MediusCatchEvent = unsafe { std::mem::zeroed() };
        assert_eq!(
            unsafe { medius_event_stream_recv(stream, &mut ev) },
            MediusStatus::Ok
        );
        assert_eq!(i64::from(ev.ts_us), int(&f["ts_us"]), "{name}");
        assert_eq!(ev.clock as u8, byte(&f["clk"]), "{name}");
        let n = |k: &str| d.get(k).map_or(0, int);
        let ts = ev.ts_us;
        unsafe {
            match ev.kind {
                MediusCatchEventKind::PadAxes => {
                    let p = ev.data.pad_axes;
                    let sticks = [p.left_x, p.left_y, p.right_x, p.right_y].map(i64::from);
                    assert_eq!(sticks, ["lx", "ly", "rx", "ry"].map(n), "{name}");
                    let triggers = [p.left_trigger, p.right_trigger].map(i64::from);
                    assert_eq!(triggers, ["lt", "rt"].map(n), "{name}");
                    medius_mock_push_pad_axes(mock, 1, ts, p);
                }
                MediusCatchEventKind::PadMotion => {
                    let p = ev.data.pad_motion;
                    let gyro = [p.gyro_x, p.gyro_y, p.gyro_z].map(i64::from);
                    assert_eq!(gyro, ["gyro_x", "gyro_y", "gyro_z"].map(n), "{name}");
                    let accel = [p.accel_x, p.accel_y, p.accel_z].map(i64::from);
                    assert_eq!(accel, ["accel_x", "accel_y", "accel_z"].map(n), "{name}");
                    medius_mock_push_pad_motion(mock, 1, ts, p);
                }
                MediusCatchEventKind::PadTouch => {
                    let p = ev.data.pad_touch;
                    assert_eq!(i64::from(p.finger), int(&f["id"]), "{name}");
                    assert_eq!(i64::from(p.down), n("down"), "{name}");
                    assert_eq!([p.x, p.y].map(i64::from), ["x", "y"].map(n), "{name}");
                    medius_mock_push_pad_touch(mock, 1, ts, p);
                }
                MediusCatchEventKind::PadOutput => {
                    let p = ev.data.pad_output;
                    assert_eq!(i64::from(p.output), int(&f["id"]), "{name}");
                    let level = n("level") + n("peak") + n("mask");
                    assert_eq!(i64::from(p.level), level, "{name}");
                    assert_eq!(i64::from(p.duration_ms), n("ms"), "{name}");
                    let rgb = [p.r, p.g, p.b].map(i64::from);
                    assert_eq!(rgb, ["r", "g", "b"].map(n), "{name}");
                    let e = p.effect;
                    let effect = [e.kind, e.start, e.end, e.strength, e.hz].map(i64::from);
                    let want = ["type", "start", "end", "strength", "hz"].map(n);
                    assert_eq!(effect, want, "{name}");
                    let raw = e.raw.map(|b| format!("{b:02x}")).concat();
                    let want = d
                        .get("effect")
                        .map_or("00".repeat(11), |v| v.as_str().unwrap().to_owned());
                    assert_eq!(raw, want, "{name}");
                    let mute = MediusPadOutputEvent {
                        output: MediusPadOutput::LightMute as u8,
                        level: 256,
                        ..p
                    };
                    medius_mock_push_pad_output(mock, 1, ts, mute);
                    medius_mock_push_pad_output(mock, 1, ts, p);
                }
                other => panic!("{name}: {other:?}"),
            }
            // The mock's push is the inverse: the same event comes back.
            let mut again: MediusCatchEvent = std::mem::zeroed();
            assert_eq!(
                medius_event_stream_recv(stream, &mut again),
                MediusStatus::Ok,
                "{name}"
            );
            assert_eq!(
                (again.kind, again.ts_us, again.clock),
                (ev.kind, ev.ts_us, ev.clock),
                "{name}"
            );
            match ev.kind {
                MediusCatchEventKind::PadAxes => {
                    assert_eq!(again.data.pad_axes, ev.data.pad_axes, "{name}")
                }
                MediusCatchEventKind::PadMotion => {
                    assert_eq!(again.data.pad_motion, ev.data.pad_motion, "{name}")
                }
                MediusCatchEventKind::PadTouch => {
                    assert_eq!(again.data.pad_touch, ev.data.pad_touch, "{name}")
                }
                _ => assert_eq!(again.data.pad_output, ev.data.pad_output, "{name}"),
            }
            medius_event_stream_free(stream);
            medius_device_free(dev);
            medius_mock_free(mock);
        }
    }
    assert_eq!(seen, 21);
}

#[test]
fn an_input_stream_carries_each_pad_kind() {
    let mock = medius_mock_new();
    let dev = mock_device(mock);
    let mut filters = [medius_catch_filter_everything(); MEDIUS_ALL_INPUT_FILTERS];
    let mut stream: *mut MediusInputStream = ptr::null_mut();
    let mut ev: MediusInputEvent = unsafe { std::mem::zeroed() };
    let axes = MediusPadAxisEvent {
        left_x: -1,
        left_y: 2,
        right_x: -3,
        right_y: 4,
        left_trigger: 5,
        right_trigger: 65535,
    };
    let motion = MediusPadMotionEvent {
        gyro_x: 1,
        gyro_y: -2,
        gyro_z: 3,
        accel_x: -4,
        accel_y: 1_000_000,
        accel_z: 6,
    };
    let touch = MediusPadTouchEvent {
        finger: MediusPadTouch::Second as u8,
        down: 1,
        x: 7,
        y: 8,
    };
    unsafe {
        medius_catch_filter_all_input(filters.as_mut_ptr(), filters.len());
        assert_eq!(
            medius_device_input_events(dev, filters.as_ptr(), filters.len(), &mut stream),
            MediusStatus::Ok
        );
        medius_mock_push_pad_axes(mock, 0, 1, axes);
        medius_mock_push_pad_motion(mock, 1, 2, motion);
        medius_mock_push_pad_touch(mock, 2, 3, touch);

        assert_eq!(medius_input_stream_recv(stream, &mut ev), MediusStatus::Ok);
        assert_eq!((ev.kind, ev.pad_axes), (MediusInputKind::PadAxes, axes));
        assert_eq!(medius_input_stream_recv(stream, &mut ev), MediusStatus::Ok);
        assert_eq!(
            (ev.kind, ev.pad_motion),
            (MediusInputKind::PadMotion, motion)
        );
        assert_eq!(ev.pad_axes, std::mem::zeroed());
        assert_eq!(medius_input_stream_recv(stream, &mut ev), MediusStatus::Ok);
        assert_eq!((ev.kind, ev.pad_touch), (MediusInputKind::PadTouch, touch));

        medius_input_stream_free(stream);
        medius_device_free(dev);
        medius_mock_free(mock);
    }
}

#[test]
fn pad_replies_cross_the_boundary() {
    let caps = MediusPadCaps {
        kind: MediusPadKind::SwitchPro as u8,
        buttons: 0x0123_4567_89AB_CDEF,
        axes: 0x2F,
        motion: 0x3E,
        touch: 2,
        outputs: 0x0ABC,
    };
    let mock = medius_mock_new();
    let dev = mock_device(mock);
    let mut out: MediusCaps = unsafe { std::mem::zeroed() };
    let mut stats: MediusStats = unsafe { std::mem::zeroed() };
    let mut info: MediusDeviceInfo = unsafe { std::mem::zeroed() };
    unsafe {
        medius_mock_set_pad_caps(mock, caps);
        assert_eq!(medius_device_caps(dev, &mut out), MediusStatus::Ok);
        assert_eq!(out.pad, caps);
        assert!(medius_caps_has_pad(out));

        // A kind a newer box added still has its masks.
        medius_mock_set_pad_caps(mock, MediusPadCaps { kind: 99, ..caps });
        assert_eq!(medius_device_caps(dev, &mut out), MediusStatus::Ok);
        assert_eq!(out.pad.kind, MediusPadKind::Generic as u8);

        stats.audio_in_drops = 7;
        stats.audio_out_drops = 8;
        medius_mock_set_stats(mock, stats);
        assert_eq!(medius_device_query_stats(dev, &mut stats), MediusStatus::Ok);
        assert_eq!((stats.audio_in_drops, stats.audio_out_drops), (7, 8));

        info.kind = MediusDeviceKind::Pad as u8;
        medius_mock_set_device_info(mock, info);
        assert_eq!(medius_device_device_info(dev, &mut info), MediusStatus::Ok);
        assert_eq!(info.kind, MediusDeviceKind::Pad as u8);
        medius_device_free(dev);
        medius_mock_free(mock);
    }
}

#[test]
fn a_pad_lock_reads_back_through_c() {
    let mock = medius_mock_new();
    let dev = mock_device(mock);
    let trigger = medius_lock_target_pad_axis(MediusPadAxis::LeftTrigger as u8);
    let haptic = medius_lock_target_pad_haptic(MediusPadHaptic::Right as u8);
    let effect = medius_lock_target_pad_effect(MediusPadTrigger::Right as u8);
    let guide = medius_lock_target_usage(medius_usage_pad_button(MediusPadButton::Guide as u8));
    let both = MediusDirection::Both as u8;
    let mut locks: MediusLocks = unsafe { std::mem::zeroed() };
    unsafe {
        medius_mock_set_pad_caps(
            mock,
            MediusPadCaps {
                kind: MediusPadKind::DualSense as u8,
                buttons: 0x0010_FFFF,
                axes: 0x3F,
                motion: 0x3F,
                touch: 3,
                outputs: 0x07F3,
            },
        );
        assert_eq!(medius_device_lock(dev, trigger, both), MediusStatus::Ok);
        assert_eq!(
            medius_device_scale(dev, haptic, both, 200),
            MediusStatus::Ok
        );
        assert_eq!(
            medius_device_scale(dev, effect, MediusDirection::Against as u8, -50),
            MediusStatus::Ok
        );
        assert_eq!(medius_device_lock(dev, guide, both), MediusStatus::Ok);
        assert_eq!(medius_device_query_locks(dev, &mut locks), MediusStatus::Ok);
        let rows: Vec<_> = locks.entries[..usize::from(locks.n)]
            .iter()
            .map(|e| (e.target, e.direction, e.scale))
            .collect();
        assert_eq!(
            rows,
            [
                (trigger, 0, 0),
                (haptic, 0, 200),
                (effect, 4, -50),
                (guide, 0, 0),
            ]
        );
        assert!(medius_locks_is_locked(&locks, trigger, both));
        assert_eq!(medius_locks_scale_of(&locks, haptic, both), 200);
        let other = medius_lock_target_pad_axis(MediusPadAxis::RightTrigger as u8);
        assert!(!medius_locks_is_locked(&locks, other, both));
        medius_device_free(dev);
        medius_mock_free(mock);
    }
}

#[test]
fn each_pad_refusal_has_its_own_status_and_sends_nothing() {
    let mock = medius_mock_new();
    let dev = mock_device(mock);
    let mut clip: *mut MediusClip = ptr::null_mut();
    let builder = medius_clip_builder_new();
    let frame = medius_clip_frame_new();
    unsafe { medius_device_clip(dev, &mut clip) };
    let stick = medius_motion_stick(2, 1, 1);
    let wide = MediusMotion {
        x: 65536,
        ..medius_motion_finger(0, 0, 0)
    };
    let motor = medius_output_target_pad_motor(MediusPadMotor::Low as u8);
    let bad_motor = medius_output_target_pad_motor(4);
    let bad_kind = MediusOutputTarget { kind: 4, id: 0 };
    let light = medius_usage_key_light(MediusKeyLight::CapsLock as u8);
    let level = medius_output_value_level(1);
    let bad_value = MediusOutputValue { kind: 4, ..level };
    let other = MediusTriggerEffect {
        kind: MediusPadEffectKind::Other as u8,
        ..medius_trigger_effect_weapon(2, 5, 8)
    };
    let effect = medius_output_target_pad_trigger(MediusPadTrigger::Left as u8);
    let trigger = medius_lock_target_pad_axis(MediusPadAxis::LeftTrigger as u8);
    let south = medius_lock_target_usage(medius_usage_pad_button(MediusPadButton::South as u8));
    let unlevelled = MediusClipTrigger {
        on: medius_clip_source_pad_axis(MediusPadAxis::LeftX as u8),
        level: 0,
        edge: MediusEdge::Press as u8,
        action: MediusClipAction::Start as u8,
        consume: 0,
        once_per_run: 0,
    };
    let both = MediusDirection::Both as u8;
    let invalid = MediusStatus::ErrInvalidArg;
    assert_eq!(MediusStatus::ErrTransformValue as i32, 39);
    assert_eq!(MediusStatus::ErrClipTrigger as i32, 40);
    unsafe {
        for (what, status, want) in [
            (
                "move stick id",
                medius_device_move_stick(dev, 2, 1, 1),
                invalid,
            ),
            (
                "move trigger id",
                medius_device_move_trigger(dev, 2, 1),
                invalid,
            ),
            (
                "move finger id",
                medius_device_move_finger(dev, 2, 1, 1),
                invalid,
            ),
            (
                "move null",
                medius_device_move_stick(ptr::null_mut(), 0, 1, 1),
                invalid,
            ),
            (
                "motion stick id",
                medius_device_move_axis(dev, stick, 0, 0),
                invalid,
            ),
            (
                "motion finger past the touchpad",
                medius_device_move_axis(dev, wide, 0, 0),
                invalid,
            ),
            (
                "output id",
                medius_device_output(dev, bad_motor, level),
                invalid,
            ),
            (
                "output kind",
                medius_device_output(dev, bad_kind, level),
                invalid,
            ),
            (
                "output value kind",
                medius_device_output(dev, motor, bad_value),
                invalid,
            ),
            (
                "output of another kind",
                medius_device_output(dev, motor, medius_output_value_on(true)),
                invalid,
            ),
            (
                "output of an effect to set",
                medius_device_output(dev, effect, medius_output_value_effect(other)),
                invalid,
            ),
            (
                "output key light 0",
                medius_device_output(
                    dev,
                    medius_output_target_key_light(0),
                    medius_output_value_on(true),
                ),
                invalid,
            ),
            (
                "output null",
                medius_device_output(ptr::null_mut(), motor, level),
                invalid,
            ),
            (
                "release output id",
                medius_device_release_output(dev, bad_motor),
                invalid,
            ),
            ("press a light", medius_device_press(dev, light), invalid),
            (
                "release a light as a usage",
                medius_device_soft_release(dev, light),
                invalid,
            ),
            (
                "clip frame move id",
                medius_clip_frame_move_stick(frame, 2, 1, 1),
                invalid,
            ),
            (
                "clip frame move null",
                medius_clip_frame_move_stick(ptr::null_mut(), 0, 1, 1),
                invalid,
            ),
            (
                "clip frame output id",
                medius_clip_frame_output(frame, bad_motor, level),
                invalid,
            ),
            (
                "clip builder move id",
                medius_clip_builder_move_finger(builder, 2, 1, 1),
                invalid,
            ),
            (
                "clip builder output null",
                medius_clip_builder_output(ptr::null_mut(), motor, level),
                invalid,
            ),
            (
                "transform to a haptic",
                medius_device_transform_copy(dev, trigger, medius_lock_target_pad_haptic(4)),
                MediusStatus::ErrTransformOpFields,
            ),
            (
                "transform with no level",
                medius_device_transform_remap(dev, trigger, south),
                MediusStatus::ErrTransformValue,
            ),
            (
                "clip trigger with no level",
                medius_clip_bind(clip, unlevelled),
                MediusStatus::ErrClipTrigger,
            ),
            (
                "press id",
                medius_device_press(dev, medius_usage_pad_button(26)),
                invalid,
            ),
            (
                "press finger",
                medius_device_press(dev, medius_usage_pad_touch(2)),
                invalid,
            ),
            (
                "lock a kind past the axes",
                medius_device_lock(dev, medius_lock_target_axis(4), both),
                invalid,
            ),
            (
                "lock axis id",
                medius_device_lock(dev, medius_lock_target_pad_axis(6), both),
                invalid,
            ),
            (
                "lock motion id",
                medius_device_lock(dev, medius_lock_target_pad_motion(6), both),
                invalid,
            ),
            (
                "lock motor id",
                medius_device_lock(dev, medius_lock_target_pad_motor(4), both),
                invalid,
            ),
            (
                "lock haptic id",
                medius_device_lock(dev, medius_lock_target_pad_haptic(0), both),
                invalid,
            ),
            (
                "lock effect id",
                medius_device_lock(dev, medius_lock_target_pad_effect(2), both),
                invalid,
            ),
            (
                "lock light id",
                medius_device_lock(dev, medius_lock_target_pad_light(7), both),
                invalid,
            ),
        ] {
            assert_eq!(status, want, "{what}");
        }
        for f in [
            medius_catch_filter_watch_pad_axis(6),
            medius_catch_filter_watch_pad_motion(6),
            medius_catch_filter_watch_pad_output(12),
        ] {
            let mut stream: *mut MediusEventStream = ptr::null_mut();
            assert_eq!(medius_device_catch_events(dev, &f, 1, &mut stream), invalid);
        }
        assert_eq!(medius_mock_recorded(mock), 0);
        medius_clip_frame_free(frame);
        medius_clip_builder_free(builder);
        medius_clip_free(clip);
        medius_device_free(dev);
        medius_mock_free(mock);
    }
}

#[test]
fn each_builder_call_makes_a_frame_with_that_alone() {
    let mock = medius_mock_new();
    let dev = mock_device(mock);
    let mut clip: *mut MediusClip = ptr::null_mut();
    let b = medius_clip_builder_new();
    let motor = medius_output_target_pad_motor(MediusPadMotor::High as u8);
    let guide = medius_output_target_pad_light(MediusPadLight::Guide as u8);
    unsafe {
        assert_eq!(medius_device_clip(dev, &mut clip), MediusStatus::Ok);
        for status in [
            medius_clip_builder_move_stick(b, MediusPadStick::Right as u8, 1, -1),
            medius_clip_builder_move_trigger(b, MediusPadTrigger::Left as u8, 2),
            medius_clip_builder_move_gyro(b, 1, 2, 3),
            medius_clip_builder_move_accel(b, 4, 5, 6),
            medius_clip_builder_move_finger(b, MediusPadTouch::Second as u8, 7, 8),
            medius_clip_builder_output(b, guide, medius_output_value_level(9)),
            medius_clip_builder_release_output(b, motor),
            medius_clip_append(clip, b),
        ] {
            assert_eq!(status, MediusStatus::Ok);
        }
        let frames = (*mock).inner.recorded_frames();
        let mut sent = frames.iter().filter(|f| f.ty == FrameType::ClipAppend);
        // Each entry: flags 0x40 (moves) or 0x80 (outputs), a count and the item.
        let want: &[&[u8]] = &[
            &[0x40, 1, 4, 1, 0, 0, 0, 0xFF, 0xFF, 0xFF, 0xFF],
            &[0x40, 1, 5, 2, 0, 0, 0],
            &[0x40, 1, 7, 1, 0, 0, 0, 2, 0, 0, 0, 3, 0, 0, 0],
            &[0x40, 1, 8, 4, 0, 0, 0, 5, 0, 0, 0, 6, 0, 0, 0],
            &[0x40, 1, 10, 7, 0, 8, 0],
            &[0x80, 1, 16, 11, 0, 1, 9],
            &[0x80, 1, 16, 1, 0, 0],
        ];
        assert_eq!(sent.next().unwrap().payload, want.concat());
        medius_clip_builder_free(b);
        medius_clip_free(clip);
        medius_device_free(dev);
        medius_mock_free(mock);
    }
}

#[test]
fn a_transform_helper_sets_the_pair_s_default_and_reads_back_whole() {
    let stick = medius_lock_target_pad_axis(MediusPadAxis::LeftX as u8);
    let trigger = medius_lock_target_pad_axis(MediusPadAxis::LeftTrigger as u8);
    let dpad = medius_lock_target_usage(medius_usage_pad_button(MediusPadButton::DpadLeft as u8));
    let key = medius_lock_target_usage(medius_usage_key(MEDIUS_KEY_W));
    let mouse = medius_lock_target_axis(MediusLockTargetKind::X as u8);
    let transform = |op: MediusTransformOp, source, dest, level, amount| MediusTransform {
        op: op as u8,
        source,
        dest,
        level,
        amount,
    };
    use MediusTransformOp::{Copy, Remap, Swap};
    let cases = [
        (
            medius_transform_remap(mouse, stick),
            transform(Remap, mouse, stick, 0, 65536),
        ),
        (
            medius_transform_past(medius_transform_copy(stick, dpad), -16000),
            transform(Copy, stick, dpad, -16000, 0),
        ),
        (
            medius_transform_amount(medius_transform_remap(key, stick), -32768),
            transform(Remap, key, stick, 0, -32768),
        ),
        (
            medius_transform_scaled(medius_transform_copy(stick, mouse), -0.5),
            transform(Copy, stick, mouse, 0, -32768),
        ),
        (
            medius_transform_swap(dpad, key),
            transform(Swap, dpad, key, 0, 0),
        ),
        (
            medius_transform_scaled(medius_transform_swap(trigger, mouse), 0.05),
            transform(Swap, trigger, mouse, 0, 3277),
        ),
        (
            medius_transform_amount(
                medius_transform_past(medius_transform_swap(trigger, key), 16000),
                7,
            ),
            transform(Swap, trigger, key, 16000, 7),
        ),
    ];
    let mock = medius_mock_new();
    let dev = mock_device(mock);
    let mut out: MediusTransforms = unsafe { std::mem::zeroed() };
    let mut caps: MediusCaps = unsafe { std::mem::zeroed() };
    unsafe {
        assert_eq!(medius_device_caps(dev, &mut caps), MediusStatus::Ok);
        caps.keyboard.n_keys = 255;
        caps.pad = MediusPadCaps {
            kind: MediusPadKind::DualSense as u8,
            buttons: 0x0010_FFFF,
            axes: 0x3F,
            motion: 0x3F,
            touch: 3,
            outputs: 0x07F3,
        };
        medius_mock_set_caps(mock, caps);
        for (built, want) in cases {
            assert_eq!(built, want);
            assert_eq!(medius_device_transform(dev, &built), MediusStatus::Ok);
        }
        assert_eq!(
            medius_device_query_transforms(dev, &mut out),
            MediusStatus::Ok
        );
        assert_eq!(
            out.entries[..usize::from(out.n)],
            cases.map(|(_, want)| want)
        );
        medius_device_free(dev);
        medius_mock_free(mock);
    }
}

// The C constants are literals, so nothing else holds them to the crate's ids.
#[test]
fn every_pad_constant_is_the_crate_s_id() {
    macro_rules! same {
        ($c:ident, $r:ident: $($v:ident)+) => {
            let pairs = [$(($c::$v as u16, medius::$r::$v.as_u16()),)+];
            assert!(pairs.iter().all(|(c, r)| c == r), "{}: {pairs:?}", stringify!($c));
            assert_eq!(pairs.len(), medius::$r::ALL.len(), "{}", stringify!($c));
        };
    }
    same!(MediusPadButton, PadButton:
        South East West North Back Guide Start LeftStick RightStick LeftShoulder RightShoulder
        DpadUp DpadDown DpadLeft DpadRight Misc1 RightPaddle1 LeftPaddle1 RightPaddle2 LeftPaddle2
        Touchpad Misc2 Misc3 Misc4 Misc5 Misc6
        N1 N2 N3 N4 N5 N6 N7 N8 N9 N10 N11 N12 N13 N14 N15 N16
        N17 N18 N19 N20 N21 N22 N23 N24 N25 N26 N27 N28 N29 N30 N31 N32);
    same!(MediusPadAxis, PadAxis: LeftX LeftY RightX RightY LeftTrigger RightTrigger);
    same!(MediusPadMotion, PadMotion: GyroX GyroY GyroZ AccelX AccelY AccelZ);
    same!(MediusPadTouch, PadTouch: First Second);
    same!(MediusPadMotor, PadMotor: Low High LeftTrigger RightTrigger);
    same!(MediusPadHaptic, PadHaptic: Left Right);
    same!(MediusPadTouchAxis, PadTouchAxis: FirstX FirstY SecondX SecondY);
    same!(MediusPadLight, PadLight: Colour Player Mute Guide);
    same!(MediusPadOutput, PadOutput:
        MotorLow MotorHigh MotorLeftTrigger MotorRightTrigger HapticLeft HapticRight
        EffectLeft EffectRight LightColour LightPlayer LightMute LightGuide);
    let lights = [
        (MediusKeyLight::NumLock, medius::KeyLight::NumLock),
        (MediusKeyLight::CapsLock, medius::KeyLight::CapsLock),
        (MediusKeyLight::ScrollLock, medius::KeyLight::ScrollLock),
        (MediusKeyLight::Compose, medius::KeyLight::Compose),
        (MediusKeyLight::Kana, medius::KeyLight::Kana),
    ];
    assert!(
        lights.iter().all(|(c, r)| *c as u16 == r.as_u16()),
        "{lights:?}"
    );
    let kinds = [
        (MediusPadKind::None as u8, medius::PadKind::None),
        (MediusPadKind::Gip as u8, medius::PadKind::Gip),
        (MediusPadKind::Xinput as u8, medius::PadKind::XInput),
        (MediusPadKind::DualSense as u8, medius::PadKind::DualSense),
        (MediusPadKind::Ds4 as u8, medius::PadKind::Ds4),
        (MediusPadKind::SwitchPro as u8, medius::PadKind::SwitchPro),
        (MediusPadKind::Steam as u8, medius::PadKind::Steam),
        (MediusPadKind::Generic as u8, medius::PadKind::Generic),
    ];
    assert!(kinds.iter().all(|(c, r)| *c == r.as_u8()), "{kinds:?}");
}
