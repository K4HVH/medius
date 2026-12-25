//! Controllers and outputs: every sample message in `tests/vectors/pad_v12.json` against the encoder or
//! decoder that handles it, and the host-side state behind controller moves, outputs and the controller
//! locks.

use serde_json::Value;

use crate::link::reconcile::DesiredState;
use crate::protocol::{FrameType, Resp, parse_resp};
use crate::types::{
    Blanket, CatchClass, Class, Direction, LockScope, LockTarget, Motion, PadButton, PadMotor,
    PadStick, PadTouch, Usage,
};

fn vectors(list: &str) -> Vec<Value> {
    let all: Value =
        serde_json::from_str(include_str!("../../tests/vectors/pad_v12.json")).unwrap();
    assert_eq!(all["protocol"], crate::PROTO_VER);
    all[list].as_array().unwrap().clone()
}

fn payload(v: &Value) -> Vec<u8> {
    unhex(v["payload"].as_str().unwrap())
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}

fn int(v: &Value) -> i64 {
    v.as_i64().unwrap_or_else(|| panic!("a number: {v}"))
}

fn usage(class: &Value, id: &Value) -> Usage {
    Usage::new(Class::from_u8(int(class) as u8).unwrap(), int(id) as u16)
}

fn lock_target(class: &Value, id: &Value) -> LockTarget {
    LockTarget::from_class_id(int(class) as u8, int(id) as u16).unwrap()
}

fn direction(d: &Value) -> Direction {
    Direction::from_u8(int(d) as u8).unwrap()
}

#[test]
fn every_reply_sample_decodes_to_its_fields() {
    let mut seen = 0;
    for v in vectors("vectors") {
        if v["opcode"] != FrameType::Resp as u8 {
            continue;
        }
        seen += 1;
        let (name, f) = (&v["name"], &v["fields"]);
        let n = |k: &str| int(&f[k]);
        match parse_resp(&payload(&v)).unwrap_or_else(|| panic!("{name}")) {
            Resp::Version(r) => {
                assert_eq!(i64::from(r.proto_ver), n("proto_ver"), "{name}");
                assert_eq!(r.name, f["name"], "{name}");
            }
            Resp::Health(h) => {
                assert_eq!(i64::from(h.to_flags()), n("flags"), "{name}");
                assert!(h.pad_attached, "{name}");
            }
            Resp::DeviceInfo(d) => {
                assert_eq!(d.kind, crate::DeviceKind::Pad, "{name}");
                assert_eq!(d.product, f["product"], "{name}");
            }
            Resp::Caps(c) => {
                let buttons = f["pad_buttons"].as_str().unwrap();
                assert_eq!(i64::from(c.pad.kind.as_u8()), n("pad_kind"), "{name}");
                assert_eq!(format!("{:#018x}", c.pad.buttons), buttons, "{name}");
                assert_eq!(i64::from(c.pad.axes), n("pad_axes"), "{name}");
                assert_eq!(i64::from(c.pad.motion), n("pad_motion"), "{name}");
                assert_eq!(i64::from(c.pad.touch), n("pad_touch"), "{name}");
                assert_eq!(i64::from(c.pad.outputs), n("pad_out"), "{name}");
                assert_eq!(c.has_pad(), n("pad_kind") != 0, "{name}");
                assert_eq!(i64::from(c.mouse.n_buttons), n("n_buttons"), "{name}");
                assert_eq!(i64::from(c.keyboard.n_keys), n("n_keys"), "{name}");
                let lights = f["key_lights"].as_str().unwrap();
                assert_eq!(format!("{:#018x}", c.keyboard.lights), lights, "{name}");
            }
            Resp::Stats(s) => {
                for (got, k) in [
                    (s.inject_emits, "inject_emits"),
                    (s.tx_drops.into(), "tx_drops"),
                    (s.tx_merges.into(), "tx_merges"),
                    (s.tx_maxdepth.into(), "tx_maxdepth"),
                    (s.tx_wedges.into(), "tx_wedges"),
                    (s.wakeups.into(), "wakeups"),
                    (s.reset_count.into(), "reset_count"),
                    (s.config_count.into(), "config_count"),
                    (s.link_rx_drops, "link_rx_drops"),
                    (s.host_rx_drops, "host_rx_drops"),
                    (s.relay_drops, "relay_drops"),
                    (s.session.into(), "session"),
                    (s.host_restarts.into(), "host_restarts"),
                    (s.audio_in_drops, "audio_in_drops"),
                    (s.audio_out_drops, "audio_out_drops"),
                ] {
                    assert_eq!(i64::from(got), n(k), "{name} {k}");
                }
            }
            Resp::Locks(l) => {
                let want = f["entries"].as_array().unwrap();
                assert_eq!(l.entries().len(), want.len(), "{name}");
                for (e, w) in l.entries().iter().zip(want) {
                    let at = LockScope::Target(lock_target(&w["class"], &w["id"]));
                    assert_eq!(e.scope, at, "{name}");
                    assert_eq!(e.direction, direction(&w["direction"]), "{name}");
                    assert_eq!(i64::from(e.scale), int(&w["scale"]), "{name}");
                }
            }
            Resp::Catch(c) => {
                let want = f["entries"].as_array().unwrap();
                assert_eq!(c.entries.len(), want.len(), "{name}");
                for (e, w) in c.entries.iter().zip(want) {
                    let (class, id) = e.filter.wire();
                    assert_eq!(i64::from(class), int(&w["class"]), "{name}");
                    assert_eq!(i64::from(id), int(&w["id"]), "{name}");
                    assert_eq!(i64::from(e.dropped), int(&w["dropped"]), "{name}");
                }
            }
            Resp::Clip(c) => {
                let settings = crate::ClipSettings::from_payload(&payload(&v)).unwrap();
                let held: Vec<Usage> = f["held"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|u| usage(&u["class"], &u["id"]))
                    .collect();
                assert_eq!(c.held, held, "{name}");
                assert_eq!(n("autolock"), 0x1E0, "{name}");
                let pads = [
                    Blanket::PadButtons,
                    Blanket::PadAxes,
                    Blanket::PadMotion,
                    Blanket::PadTouch,
                ];
                assert_eq!(settings.autolock, pads, "{name}");
            }
            Resp::ClipTriggers(t) => {
                let want = f["triggers"].as_array().unwrap();
                assert_eq!(t.len(), want.len(), "{name}");
                for (t, w) in t.iter().zip(want) {
                    let (class, id) = t.on.class_id();
                    assert_eq!(i64::from(class), int(&w["class"]), "{name}");
                    assert_eq!(i64::from(id), int(&w["id"]), "{name}");
                    assert_eq!(i64::from(t.edge.as_u8()), int(&w["edge"]), "{name}");
                    assert_eq!(i64::from(t.action.as_u8()), int(&w["action"]), "{name}");
                    assert_eq!(t.consume, int(&w["flags"]) & 2 != 0, "{name}");
                    assert_eq!(t.once_per_run, int(&w["flags"]) & 4 != 0, "{name}");
                    assert_eq!(i64::from(t.level), int(&w["level"]), "{name}");
                }
            }
            Resp::Transforms(t) => {
                let want = f["entries"].as_array().unwrap();
                assert_eq!(t.entries.len(), want.len(), "{name}");
                for (e, w) in t.entries.iter().zip(want) {
                    assert_eq!(i64::from(e.op.as_u8()), int(&w["op"]), "{name}");
                    assert_eq!(e.source, lock_target(&w["sclass"], &w["sid"]), "{name}");
                    assert_eq!(e.dest, lock_target(&w["dclass"], &w["did"]), "{name}");
                    assert_eq!(i64::from(e.level), int(&w["level"]), "{name}");
                    assert_eq!(i64::from(e.amount), int(&w["amount"]), "{name}");
                }
            }
            other => panic!("{name}: {other:?}"),
        }
    }
    assert_eq!(seen, 19);
}

#[test]
fn every_id_round_trips_and_a_gap_names_nothing() {
    for id in 0..=u16::MAX {
        let named = (0..26).contains(&id) || (32..64).contains(&id);
        assert_eq!(
            PadButton::from_u16(id).map(PadButton::as_u16),
            named.then_some(id)
        );
    }
    assert_eq!(PadButton::from_u16(31), None);
    assert_eq!(PadButton::from_u16(32), Some(PadButton::N1));
    assert_eq!(PadButton::from_u16(63), Some(PadButton::N32));
    assert_eq!(LockTarget::from_class_id(13, 6), None);
    assert_eq!(LockTarget::from_class_id(16, 12), None);
}

#[test]
fn a_pad_output_and_a_key_light_are_neither_input_nor_traffic() {
    for class in 12..=17 {
        let class = CatchClass::from_u8(class).unwrap();
        let output = matches!(class, CatchClass::PadOutput | CatchClass::KeyLight);
        assert!(!class.is_traffic(), "{class:?}");
        assert_eq!(class.is_input(), !output, "{class:?}");
    }
}

fn stick(x: i32, y: i32) -> Vec<u8> {
    let stick = PadStick::Right;
    Motion::Stick { stick, x, y }.fields()
}

#[test]
fn the_newest_move_of_a_control_replays_and_all_zeros_drops_it() {
    let mut d = DesiredState::default();
    let finger = Motion::Finger {
        finger: PadTouch::First,
        x: 0,
        y: 5,
    };
    d.apply_move(stick(100, 7));
    d.apply_move(finger.fields());
    d.apply_move(stick(0, 200));
    assert_eq!(d.held_moves(), [stick(0, 200), finger.fields()]);
    d.apply_move(stick(0, 0));
    assert_eq!(d.held_moves(), [finger.fields()]);
    d.clear();
    assert!(d.is_idle());
}

// A release stands when its frame is never sent, so a reconnect doesn't undo it.
#[test]
fn an_unsent_move_or_output_leaves_the_one_before_it_unless_it_let_go() {
    let mut d = DesiredState::default();
    let motor = (16, 0);
    for (first, then) in [(None, None), (Some(1), Some(1)), (Some(1), None)] {
        let release = first.is_some() && then.is_none();
        d.clear();
        if let Some(v) = first {
            d.apply_move(stick(v, 0));
            d.apply_output(motor, Some(vec![v as u8]));
        }
        let v = if release { 0 } else { 9 };
        let prior = d.apply_move(stick(v, 0));
        d.restore_move(stick(v, 0)[0], prior);
        let prior = d.apply_output(motor, (!release).then(|| vec![9]));
        d.restore_output(motor, prior);
        let held = then.map(|v| (vec![stick(v, 0)], vec![vec![v as u8]]));
        assert_eq!(
            (d.held_moves(), d.held_outputs()),
            held.unwrap_or_default(),
            "{first:?}"
        );
    }
}

#[test]
fn a_pad_axis_keeps_its_scale_and_a_pad_button_its_bit() {
    let mut d = DesiredState::default();
    d.apply_lock((13, 2, 4), 40);
    d.apply_lock((14, 0, 0), -100);
    d.apply_lock((12, 0, 0), 40);
    assert_eq!(
        d.held_locks(),
        [((12, 0, 0), 0), ((13, 2, 4), 40), ((14, 0, 0), -100)]
    );
}

// Ids 0 and 1 of a touchpad are its fingers, down or up; 2 to 5 are their positions.
#[test]
fn a_controller_blanket_holds_every_control_that_takes_it() {
    let held = |class, dir, scale| -> Vec<(u16, u8, i16)> {
        let mut d = DesiredState::default();
        d.apply_lock((class, 0xFFFF, dir), scale);
        let rows = d.held_locks();
        rows.iter().map(|&((_, id, dir), s)| (id, dir, s)).collect()
    };
    let every = |ids: std::ops::Range<u16>, dir, scale| -> Vec<_> {
        ids.map(|i| (i, dir, scale)).collect()
    };
    assert_eq!(held(13, 2, 0), every(0..6, 2, 0));
    assert_eq!(held(16, 4, 40), every(0..12, 4, 40));
    assert_eq!(held(17, 1, 40), every(1..64, 1, 0));
    assert_eq!(held(15, 3, 40), every(2..6, 3, 40));
    assert_eq!(held(15, 0, -100), every(2..6, 0, -100));
    assert_eq!(
        held(15, 0, 50),
        [every(0..2, 0, 0), every(2..6, 0, 50)].concat()
    );

    let mut d = DesiredState::default();
    d.apply_lock((12, 0xFFFF, 0), 0);
    assert_eq!(d.held_locks().len(), PadButton::ALL.len());
    d.apply_lock((12, 0, 0), 100);
    assert_eq!(d.held_locks().len(), PadButton::ALL.len() - 1);
    d.apply_lock((12, 0xFFFF, 0), 100);
    assert!(d.is_idle());
}

#[test]
fn a_move_or_output_never_sent_is_not_held() {
    let dev = crate::Device::from_transport(std::sync::Arc::new(crate::transport::Disconnected));
    assert!(dev.move_stick(PadStick::Right, 1, 1).is_err());
    assert!(dev.output(PadMotor::Low, 1).is_err());
    assert!(dev.link.desired().lock().is_idle());
}

#[test]
fn a_blanket_replaces_nothing_it_skips() {
    let mut d = DesiredState::default();
    d.apply_lock((15, 0, 1), 0);
    d.apply_lock((15, 0xFFFF, 0), -100);
    assert_eq!(d.held_locks()[0], ((15, 0, 1), 0));
}

#[cfg(feature = "mock")]
mod with_mock {
    use std::time::Duration;

    use super::*;
    use crate::protocol::encode;
    use crate::tests::started;
    use crate::{
        Action, Axis, BusEventKind, CLIP_MOVES_MAX, CatchEvent, CatchFilter, ClipAction,
        ClipBuilder, ClipFrame, ClipSource, ClipTrigger, Device, Edge, Error, Input, KbdCaps, Key,
        KeyLight, MockBox, MoveTiming, OutputTarget, OutputValue, PadAxis, PadAxisEvent, PadCaps,
        PadEffectKind, PadKind, PadLight, PadMotion, PadOutput, PadOutputValue, PadTouchAxis,
        PadTrigger, PendingMotion, Rgb, Touch, Transform, TransformOp, TriggerEffect,
    };

    const SOON: Duration = Duration::from_secs(1);

    fn motion(v: &Value) -> Motion {
        let at: Vec<i32> = v["values"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| int(n) as i32)
            .collect();
        let stick = |stick| Motion::Stick {
            stick,
            x: at[0],
            y: at[1],
        };
        let trigger = |trigger| Motion::Trigger {
            trigger,
            value: at[0],
        };
        let finger = |finger| Motion::Finger {
            finger,
            x: at[0] as u16,
            y: at[1] as u16,
        };
        match int(&v["motion"]) {
            3 => stick(PadStick::Left),
            4 => stick(PadStick::Right),
            5 => trigger(PadTrigger::Left),
            6 => trigger(PadTrigger::Right),
            7 => Motion::Gyro {
                x: at[0],
                y: at[1],
                z: at[2],
            },
            8 => Motion::Accel {
                x: at[0],
                y: at[1],
                z: at[2],
            },
            9 => finger(PadTouch::First),
            10 => finger(PadTouch::Second),
            m => panic!("motion {m}"),
        }
    }

    fn output_target(class: &Value, id: &Value) -> OutputTarget {
        let id = int(id) as u16;
        match (int(class), id) {
            (16, 0..=3) => PadMotor::from_u16(id).unwrap().into(),
            (16, 6) => PadTrigger::Left.into(),
            (16, 7) => PadTrigger::Right.into(),
            (16, _) => PadLight::from_u16(id).unwrap().into(),
            _ => KeyLight::from_u16(id).unwrap().into(),
        }
    }

    // `None` for a release.
    fn output_value(v: &Value) -> Option<OutputValue> {
        let n = |k: &str| int(&v[k]) as u8;
        if v["action"] == 0 {
            return None;
        }
        Some(if v.get("type").is_some() {
            let (start, end, strength) = (n("start"), n("end"), n("strength"));
            match n("type") {
                0 => TriggerEffect::off(),
                1 => TriggerEffect::feedback(start, end, strength),
                2 => TriggerEffect::weapon(start, end, strength),
                _ => TriggerEffect::vibration(start, end, strength, n("hz")),
            }
            .into()
        } else if v.get("r").is_some() {
            Rgb(n("r"), n("g"), n("b")).into()
        } else if v.get("on").is_some() {
            (n("on") == 1).into()
        } else {
            (int(&v["level"]) as i32).into()
        })
    }

    fn clip_source(class: &Value, id: &Value) -> ClipSource {
        match (int(class), int(id) as u16) {
            (3, i) => Axis::from_u16(i).unwrap().into(),
            (10, i) => BusEventKind::from_u8(i as u8).unwrap().into(),
            (13, i) => PadAxis::from_u16(i).unwrap().into(),
            (14, i) => PadMotion::from_u16(i).unwrap().into(),
            (15, i @ 2..=5) => PadTouchAxis::from_u16(i).unwrap().into(),
            (16, i) => PadOutput::from_u16(i).unwrap().into(),
            _ => usage(class, id).into(),
        }
    }

    fn pad_blanket(class: &Value) -> Blanket {
        match int(class) {
            12 => Blanket::PadButtons,
            13 => Blanket::PadAxes,
            14 => Blanket::PadMotion,
            15 => Blanket::PadTouch,
            16 => Blanket::PadOutputs,
            17 => Blanket::KeyLights,
            c => panic!("class {c}"),
        }
    }

    fn every_control() -> PadCaps {
        PadCaps {
            kind: PadKind::Steam,
            buttons: 0xFFFF_FFFF_03FF_FFFF,
            axes: 0x3F,
            motion: 0x3F,
            touch: 0x03,
            outputs: 0x0FFF,
        }
    }

    fn open() -> (MockBox, Device) {
        let mock = MockBox::new().with_pad_caps(every_control());
        (mock.clone(), Device::with_mock(mock))
    }

    fn sent(mock: &MockBox, ty: FrameType) -> Vec<Vec<u8>> {
        let frames = mock.recorded_frames();
        frames
            .into_iter()
            .filter(|f| f.ty == ty)
            .map(|f| f.payload)
            .collect()
    }

    fn clip_of(entries: &Value) -> ClipBuilder {
        let mut clip = ClipBuilder::new();
        for e in entries.as_array().unwrap() {
            if let Some(gap) = e.get("gap") {
                clip.gap(int(gap) as u16);
                continue;
            }
            let n = |k: &str| e.get(k).map_or(0, |v| int(v) as i16);
            let mut frame = ClipFrame::new().move_by(n("dx"), n("dy")).wheel(n("wheel"));
            for g in e.get("edges").and_then(Value::as_array).unwrap_or(&vec![]) {
                let action = Action::from_u8(int(&g["action"]) as u8).unwrap();
                frame = frame.edge(usage(&g["class"], &g["id"]), action);
            }
            for m in e.get("moves").and_then(Value::as_array).unwrap_or(&vec![]) {
                frame = match motion(m) {
                    Motion::Stick { stick, x, y } => frame.move_stick(stick, x, y),
                    Motion::Trigger { trigger, value } => frame.move_trigger(trigger, value),
                    Motion::Gyro { x, y, z } => frame.move_gyro(x, y, z),
                    Motion::Finger { finger, x, y } => frame.move_finger(finger, x, y),
                    other => panic!("{other:?}"),
                };
            }
            for o in e
                .get("outputs")
                .and_then(Value::as_array)
                .unwrap_or(&vec![])
            {
                let target = output_target(&o["class"], &o["id"]);
                frame = match output_value(o) {
                    Some(value) => frame.output(target, value),
                    None => frame.release(target),
                };
            }
            clip.frame(frame);
        }
        clip
    }

    fn catch_filter(f: &Value) -> CatchFilter {
        let every = f["id"] == 0xFFFF;
        let filter = match (int(&f["class"]), every) {
            (12, true) => CatchFilter::watch_class(Class::PadButton),
            (17, true) => CatchFilter::watch_class(Class::KeyLight),
            (13, true) => CatchFilter::watch_pad_axes(),
            (13, false) => {
                CatchFilter::watch_pad_axis(PadAxis::from_u16(int(&f["id"]) as u16).unwrap())
            }
            (14, true) => CatchFilter::watch_pad_motions(),
            (14, false) => {
                CatchFilter::watch_pad_motion(PadMotion::from_u16(int(&f["id"]) as u16).unwrap())
            }
            (16, true) => CatchFilter::watch_pad_outputs(),
            (16, false) => {
                CatchFilter::watch_pad_output(PadOutput::from_u16(int(&f["id"]) as u16).unwrap())
            }
            _ => CatchFilter::watch(usage(&f["class"], &f["id"])),
        };
        filter.with_direction(direction(&f["dir"]))
    }

    #[test]
    fn every_command_sample_is_what_the_api_sends() {
        let mut seen = 0;
        for v in vectors("vectors") {
            if v["direction"] != "pc_to_box" {
                continue;
            }
            seen += 1;
            let (name, f) = (&v["name"], &v["fields"]);
            let (mock, dev) = open();
            let ty = FrameType::try_from(int(&v["opcode"]) as u8).unwrap();
            let mut open_stream = None;
            match ty {
                FrameType::Inject => {
                    let action = Action::from_u8(int(&f["action"]) as u8).unwrap();
                    dev.inject(usage(&f["class"], &f["id"]), action).unwrap();
                }
                FrameType::Move => {
                    let timing = MoveTiming::from_flags(int(&f["flags"]) as u8);
                    dev.move_axis(motion(f), timing, PendingMotion::Keep)
                        .unwrap()
                }
                FrameType::Output => {
                    let target = output_target(&f["class"], &f["id"]);
                    match output_value(f) {
                        Some(value) => dev.output(target, value),
                        None => dev.release(target),
                    }
                    .unwrap()
                }
                FrameType::Lock => {
                    let (dir, scale) = (direction(&f["direction"]), int(&f["scale"]) as i16);
                    if f["id"] == 0xFFFF {
                        dev.scale_all(pad_blanket(&f["class"]), dir, scale)
                    } else {
                        dev.scale(lock_target(&f["class"], &f["id"]), dir, scale)
                    }
                    .unwrap()
                }
                FrameType::Catch => {
                    let stream = dev.catch_events([catch_filter(f)]).unwrap();
                    if f["state"] == 0 {
                        mock.clear_recorded();
                    } else {
                        open_stream = Some(stream);
                    }
                }
                FrameType::Transform => {
                    let t = Transform {
                        op: TransformOp::from_u8(int(&f["op"]) as u8).unwrap(),
                        source: lock_target(&f["sclass"], &f["sid"]),
                        dest: lock_target(&f["dclass"], &f["did"]),
                        level: int(&f["level"]) as i32,
                        amount: int(&f["amount"]) as i32,
                    };
                    if f["state"] == 0 {
                        dev.untransform(&t).unwrap();
                    } else {
                        dev.transform(&t).unwrap();
                    }
                }
                FrameType::ClipAppend => dev.clip().append(&clip_of(&f["entries"])).unwrap(),
                FrameType::ClipSet => {
                    let scope: &[Blanket] = match int(&f["value"]) {
                        0x1E0 => &[
                            Blanket::PadButtons,
                            Blanket::PadAxes,
                            Blanket::PadMotion,
                            Blanket::PadTouch,
                        ],
                        0x600 => &[Blanket::PadOutputs, Blanket::KeyLights],
                        0x7FF => Blanket::ALL,
                        other => panic!("{name}: scope {other}"),
                    };
                    dev.clip().set_autolock(scope).unwrap();
                }
                FrameType::ClipTrigger => {
                    let on = clip_source(&f["class"], &f["id"]);
                    let edge = Edge::from_u8(int(&f["edge"]) as u8).unwrap();
                    let level = int(&f["level"]) as i32;
                    if int(&f["flags"]) & 1 == 0 {
                        match level {
                            0 => dev.clip().unbind(on, edge),
                            _ => dev.clip().unbind_past(on, edge, level),
                        }
                        .unwrap();
                    } else {
                        let mut t = ClipTrigger::new(
                            on,
                            edge,
                            ClipAction::from_u8(int(&f["action"]) as u8).unwrap(),
                        );
                        t.level = level;
                        t.consume = int(&f["flags"]) & 2 != 0;
                        t.once_per_run = int(&f["flags"]) & 4 != 0;
                        dev.clip().bind(t).unwrap();
                    }
                }
                other => panic!("{name}: {other:?}"),
            }
            let mut want = payload(&v);
            if ty == FrameType::Catch && Class::from_u8(want[0]).is_some() {
                want[1..4].copy_from_slice(&[0xFF, 0xFF, 0]); // a usage's class goes on whole
            }
            assert_eq!(sent(&mock, ty), [want], "{name}");
            drop(open_stream);
        }
        assert_eq!(seen, 130);
    }

    #[test]
    fn every_event_sample_reaches_a_stream_with_its_fields() {
        let mut seen = 0;
        for v in vectors("vectors") {
            let ty = FrameType::try_from(int(&v["opcode"]) as u8).unwrap();
            if !matches!(ty, FrameType::PadEvent | FrameType::UsageEvent) {
                continue;
            }
            seen += 1;
            let (name, f) = (&v["name"], &v["fields"]);
            let (mock, dev) = open();
            let stream = started(&dev, [CatchFilter::everything()]);
            mock.push_raw(&encode(ty, 0, &payload(&v)).unwrap());
            let ev = stream
                .recv_timeout(SOON)
                .unwrap_or_else(|| panic!("{name}"));
            assert_eq!(i64::from(ev.ts_us()), int(&f["ts_us"]), "{name}");
            let on_device_chip = ev.clock() == crate::ClockDomain::DeviceChip;
            assert_eq!(on_device_chip, int(&f["clk"]) == 1, "{name}");
            let d = |k: &str| int(&f["data"][k]);
            // The mock encodes what was decoded; the sample's bytes must come back.
            let again = MockBox::new();
            let echo = Device::with_mock(again.clone());
            let echoed = started(&echo, [CatchFilter::everything()]);
            match &ev {
                CatchEvent::Usages(u) => {
                    let held = f["held"].as_array().unwrap().iter();
                    let held: Vec<Usage> = held.map(|h| usage(&h["class"], &h["id"])).collect();
                    assert_eq!(u.usages, held, "{name}");
                    assert_eq!(u.direction, direction(&f["dir"]), "{name}");
                    assert_eq!(i64::from(u.class.as_u8()), int(&f["cls"]), "{name}");
                    continue;
                }
                CatchEvent::PadAxes(p) => {
                    let sticks = [p.left_x, p.left_y, p.right_x, p.right_y].map(i64::from);
                    assert_eq!(sticks, ["lx", "ly", "rx", "ry"].map(d), "{name}");
                    let triggers = [p.left_trigger, p.right_trigger].map(i64::from);
                    assert_eq!(triggers, ["lt", "rt"].map(d), "{name}");
                    again.push_pad_axes(0, *p);
                }
                CatchEvent::PadMotion(p) => {
                    let gyro = [p.gyro_x, p.gyro_y, p.gyro_z].map(i64::from);
                    assert_eq!(gyro, ["gyro_x", "gyro_y", "gyro_z"].map(d), "{name}");
                    let accel = [p.accel_x, p.accel_y, p.accel_z].map(i64::from);
                    assert_eq!(accel, ["accel_x", "accel_y", "accel_z"].map(d), "{name}");
                    again.push_pad_motion(0, *p);
                }
                CatchEvent::PadTouch(p) => {
                    assert_eq!(i64::from(p.finger.as_u16()), int(&f["id"]), "{name}");
                    assert_eq!(p.down, d("down") == 1, "{name}");
                    assert_eq!([p.at.x, p.at.y].map(i64::from), ["x", "y"].map(d), "{name}");
                    again.push_pad_touch(0, *p);
                }
                CatchEvent::PadOutput(p) => {
                    assert_eq!(i64::from(p.output().as_u16()), int(&f["id"]), "{name}");
                    match p.value {
                        PadOutputValue::Motor {
                            level, duration, ..
                        } => {
                            assert_eq!(i64::from(level), d("level"), "{name}");
                            let ms = duration.map_or(65535, |t| t.as_millis() as i64);
                            assert_eq!(ms, d("ms"), "{name}");
                        }
                        PadOutputValue::Haptic { peak, .. } => {
                            assert_eq!(i64::from(peak), d("peak"), "{name}")
                        }
                        PadOutputValue::Effect { effect: e, .. } => {
                            assert_eq!(e.kind, PadEffectKind::from_u8(d("type") as u8), "{name}");
                            let zones = [e.start, e.end, e.strength, e.hz].map(i64::from);
                            let want = ["start", "end", "strength", "hz"].map(d);
                            assert_eq!(zones, want, "{name}");
                            let raw = unhex(f["data"]["effect"].as_str().unwrap());
                            assert_eq!(e.raw[..], raw, "{name}");
                        }
                        PadOutputValue::Colour(Rgb(r, g, b)) => {
                            assert_eq!([r, g, b].map(i64::from), ["r", "g", "b"].map(d), "{name}")
                        }
                        PadOutputValue::Player(mask) => {
                            assert_eq!(i64::from(mask), d("mask"), "{name}")
                        }
                        PadOutputValue::Mute(level) | PadOutputValue::Guide(level) => {
                            assert_eq!(i64::from(level), d("level"), "{name}")
                        }
                    }
                    again.push_pad_output(0, *p);
                }
                other => panic!("{name}: {other:?}"),
            }
            assert_eq!(echoed.recv_timeout(SOON).as_ref(), Some(&ev), "{name}");
        }
        assert_eq!(seen, 29);
    }

    #[test]
    fn the_mock_replies_with_the_sample_caps_and_stats() {
        for v in vectors("vectors") {
            if v["opcode"] != FrameType::Resp as u8 {
                continue;
            }
            let p = payload(&v);
            let mock = match parse_resp(&p) {
                Some(Resp::Caps(c)) => MockBox::new().with_caps(c),
                Some(Resp::Stats(s)) => MockBox::new().with_stats(s),
                Some(Resp::Health(h)) => MockBox::new().with_health(h),
                Some(Resp::DeviceInfo(d)) => MockBox::new().with_device_info(d),
                Some(Resp::Locks(l)) => MockBox::new().with_locks(l),
                Some(Resp::ClipTriggers(t)) => MockBox::new().with_clip_triggers(t),
                _ => continue,
            };
            let dev = Device::with_mock(mock.clone());
            dev.link.query(p[0]).unwrap();
            assert_eq!(mock.replied_frames()[0].payload, p, "{}", v["name"]);
        }
    }

    // Each sample the library's types can hold, as the call that would send it.
    fn refused_call(dev: &Device, name: &str, op: i64, p: &[u8]) -> Option<crate::Result<()>> {
        let u16_at = |i: usize| u16::from_le_bytes([p[i], p[i + 1]]);
        let i32_at = |i: usize| {
            p.get(i..i + 4)
                .map_or(0, |b| i32::from_le_bytes(b.try_into().unwrap()))
        };
        Some(match op {
            0x03 => dev.press(Usage::new(Class::from_u8(p[0])?, u16_at(1))),
            0x0A => dev.scale(
                LockTarget::from_class_id(p[0], u16_at(1))?,
                Direction::from_u8(p[3])?,
                i16::from_le_bytes([p[4], p[5]]),
            ),
            0x0B if name == "catch_buttons_with" => {
                let with = CatchFilter::watch(PadButton::South).with_direction(Direction::With);
                dev.catch_events([with]).map(drop)
            }
            0x15 => {
                let (class, id) = (Value::from(p[0]), Value::from(u16_at(1)));
                let mut t = ClipTrigger::new(
                    clip_source(&class, &id),
                    Edge::from_u8(p[3])?,
                    ClipAction::Stop,
                );
                t.level = i32_at(6);
                t.consume = p[5] & 2 != 0;
                t.once_per_run = p[5] & 4 != 0;
                dev.clip().bind(t)
            }
            0x1E => dev.transform(&Transform {
                op: TransformOp::from_u8(p[0])?,
                source: LockTarget::from_class_id(p[1], u16_at(2))?,
                dest: LockTarget::from_class_id(p[4], u16_at(5))?,
                level: i32_at(8),
                amount: i32_at(12),
            }),
            0x1F if p[0] == 17 => dev.output(KeyLight::Other(p[1]), true),
            0x1F if name == "output_mute_3" => dev.output(PadLight::Mute, 3),
            0x1F if name.starts_with("output_") && p.len() == 9 => dev.output(
                PadTrigger::Right,
                TriggerEffect {
                    kind: PadEffectKind::from_u8(p[4]),
                    start: p[5],
                    end: p[6],
                    strength: p[7],
                    hz: p[8],
                },
            ),
            _ => return None,
        })
    }

    #[test]
    fn a_refused_sample_the_api_can_spell_sends_nothing() {
        let mut seen = 0;
        for v in vectors("refused") {
            let (name, p) = (v["name"].as_str().unwrap(), payload(&v));
            let (mock, dev) = open();
            let Some(got) = refused_call(&dev, name, int(&v["opcode"]), &p) else {
                continue;
            };
            seen += 1;
            assert!(got.is_err(), "{name}");
            assert_eq!(mock.recorded(), 0, "{name}");
            assert!(dev.link.desired().lock().is_idle(), "{name}");
        }
        assert_eq!(seen, 37);
    }

    #[test]
    fn an_output_of_another_kind_or_past_its_range_sends_nothing() {
        let (mock, dev) = open();
        let values: [OutputValue; 5] = [
            65536.into(),
            (-1).into(),
            true.into(),
            Rgb(1, 2, 3).into(),
            TriggerEffect::off().into(),
        ];
        let targets: [(OutputTarget, &str, Option<usize>); 7] = [
            (PadMotor::Low.into(), "motor", None),
            (PadTrigger::Left.into(), "trigger", Some(4)),
            (PadLight::Colour.into(), "colour light", Some(3)),
            (PadLight::Player.into(), "player light", None),
            (PadLight::Mute.into(), "mute light", None),
            (PadLight::Guide.into(), "guide light", None),
            (KeyLight::CapsLock.into(), "keyboard light", Some(2)),
        ];
        for (target, name, taken) in targets {
            for (i, value) in values.into_iter().enumerate() {
                if Some(i) == taken {
                    continue;
                }
                assert!(
                    matches!(dev.output(target, value), Err(Error::OutputValue { what, .. }) if what == name),
                    "{target:?} {value:?}"
                );
            }
        }
        assert_eq!(mock.recorded(), 0);
        assert!(dev.link.desired().lock().is_idle());
    }

    #[test]
    fn a_pad_id_no_constant_names_is_refused_before_it_is_sent_or_held() {
        let (mock, dev) = open();
        let clip = dev.clip();
        for (class, id) in [
            (Class::PadButton, 30),
            (Class::PadButton, 0xFFFF),
            (Class::PadTouch, 7),
            (Class::PadTouch, 0xFFFF),
        ] {
            let u = Usage::new(class, id);
            let mut edge = ClipBuilder::new();
            edge.press(u);
            let to_south = Transform::remap(u, PadButton::South);
            let from_south = Transform::remap(PadButton::South, u);
            let mut got = vec![
                ("press", dev.press(u)),
                ("release", dev.release(u)),
                ("force_release", dev.force_release(u)),
                ("lock", dev.lock(u, Direction::Both)),
                ("unlock", dev.unlock(u, Direction::Both)),
                ("clip edge", clip.append(&edge)),
                ("transform source", dev.transform(&to_south)),
                ("transform dest", dev.transform(&from_south)),
                ("untransform", dev.untransform(&from_south)),
                (
                    "catch",
                    dev.catch_events([CatchFilter::watch(u)]).map(|_| ()),
                ),
            ];
            // In a clip trigger, 0xFFFF is any usage of the class.
            if id != 0xFFFF {
                let on = ClipTrigger::new(u, Edge::Press, ClipAction::Stop);
                got.push(("bind", clip.bind(on)));
                got.push(("unbind", clip.unbind(u, Edge::Press)));
            }
            for (what, got) in got {
                assert!(
                    matches!(got, Err(Error::UnknownId { class: c, id: i }) if (c, i) == (class, id)),
                    "{what} {u:?}: {got:?}"
                );
            }
        }
        assert_eq!(mock.recorded(), 0);
        assert!(dev.link.desired().lock().is_idle());
    }

    #[test]
    fn each_refusal_names_its_fault() {
        let (_, dev) = open();
        let light: Usage = KeyLight::CapsLock.into();
        for (target, message) in [
            (
                Usage::from(PadButton::South),
                "With is measured against the bearing, which a controller button lock doesn't have; use \
                 Both, Positive or Negative",
            ),
            (
                light,
                "With is measured against the bearing, which a keyboard light lock doesn't have; use \
                 Both, Positive or Negative",
            ),
        ] {
            let got = dev.lock(target, Direction::With).unwrap_err();
            assert_eq!(got.to_string(), message);
        }
        assert!(matches!(
            dev.scale_all(Blanket::KeyLights, Direction::Both, -1),
            Err(Error::LockScaleUsage { class: 17, .. })
        ));
        for got in [
            dev.press(light),
            dev.release(light),
            dev.force_release(light),
        ] {
            assert!(
                matches!(got, Err(Error::UnsupportedControl { .. })),
                "{got:?}"
            );
        }
        let mut frame = ClipFrame::new();
        for _ in 0..=CLIP_MOVES_MAX {
            frame = frame.move_trigger(PadTrigger::Left, 1);
        }
        let mut clip = ClipBuilder::new();
        clip.frame(frame);
        assert!(matches!(
            dev.clip().append(&clip),
            Err(Error::ClipFrameCount {
                count: 17,
                limit: 16,
                ..
            })
        ));
    }

    #[test]
    fn a_clip_frame_with_moves_and_outputs_encodes_to_its_byte_len() {
        let frame = ClipFrame::new()
            .press(PadButton::South)
            .move_stick(PadStick::Right, 1, 2)
            .move_finger(PadTouch::Second, 1, 2)
            .output(PadTrigger::Right, TriggerEffect::weapon(2, 5, 8))
            .release(PadMotor::Low);
        let len = frame.byte_len();
        let (mock, dev) = open();
        let mut clip = ClipBuilder::new();
        clip.frame(frame);
        dev.clip().append(&clip).unwrap();
        assert_eq!(sent(&mock, FrameType::ClipAppend)[0].len(), len);
    }

    // A finger with no position goes down at the centre, so one at 0, 0 is sent again too.
    #[test]
    fn a_reapply_sends_a_fingers_position_ahead_of_its_press() {
        let (mock, dev) = open();
        dev.move_finger(PadTouch::First, 0, 0).unwrap();
        dev.press(PadTouch::First).unwrap();
        dev.lock(PadAxis::RightX, Direction::Both).unwrap();
        mock.clear_recorded();
        dev.reapply().unwrap();
        let order: Vec<FrameType> = mock.recorded_frames().iter().map(|f| f.ty).collect();
        assert_eq!(order, [FrameType::Move, FrameType::Inject, FrameType::Lock]);
    }

    // A controller's axis keeps the last value it was sent, so a reapply has no ride to wait for.
    #[test]
    fn a_reapply_repeats_each_move_at_once_and_each_output() {
        let (mock, dev) = open();
        dev.move_trigger(PadTrigger::Right, 1).unwrap();
        dev.move_stick(PadStick::Left, 1, 2).unwrap();
        dev.output(PadLight::Mute, 2).unwrap();
        dev.output(KeyLight::CapsLock, false).unwrap();
        mock.clear_recorded();
        dev.reapply().unwrap();
        assert_eq!(
            sent(&mock, FrameType::Move),
            [vec![3, 1, 0, 0, 0, 2, 0, 0, 0, 1], vec![6, 1, 0, 0, 0, 1]]
        );
        assert_eq!(
            sent(&mock, FrameType::Output),
            [vec![16, 10, 0, 1, 2], vec![17, 2, 0, 1, 0]]
        );
    }

    #[test]
    fn a_pad_event_routes_by_what_it_names() {
        let (mock, dev) = open();
        let finger = started(&dev, [CatchFilter::watch(PadTouch::First)]);
        let motor = started(&dev, [CatchFilter::watch_pad_output(PadMotor::Low)]);
        let clock = crate::ClockDomain::HostChip;
        for f in [PadTouch::Second, PadTouch::First] {
            mock.push_pad_touch(
                0,
                crate::PadTouchEvent {
                    ts_us: 2,
                    clock,
                    finger: f,
                    down: true,
                    at: Touch::at(1, 2),
                },
            );
        }
        for value in [
            PadOutputValue::Guide(3),
            PadOutputValue::Motor {
                motor: PadMotor::Low,
                level: 9,
                duration: None,
            },
        ] {
            mock.push_pad_output(
                0,
                crate::PadOutputEvent {
                    ts_us: 3,
                    clock: crate::ClockDomain::DeviceChip,
                    value,
                },
            );
        }
        assert!(matches!(
            finger.recv_timeout(SOON),
            Some(CatchEvent::PadTouch(p)) if p.finger == PadTouch::First
        ));
        assert!(matches!(
            motor.recv_timeout(SOON),
            Some(CatchEvent::PadOutput(p)) if p.output() == PadOutput::MotorLow
        ));
        for stream in [&finger, &motor] {
            assert_eq!(stream.try_recv(), None);
        }
    }

    // An event carries every axis and doesn't say which changed.
    #[test]
    fn a_one_axis_stream_takes_the_first_event_then_each_change_of_its_axis() {
        let (mock, dev) = open();
        // The box starts a stream with where the axes are, and with nothing for motion.
        let one = |f| started(&dev, [f]);
        let right_x = one(CatchFilter::watch_pad_axis(PadAxis::RightX));
        let gyro_z = one(CatchFilter::watch_pad_motion(PadMotion::GyroZ));
        let every_axis = one(CatchFilter::watch_pad_axes());
        let every_motion = one(CatchFilter::watch_pad_motions());
        let push = |ts_us, left_x, right_x| {
            mock.push_pad_axes(
                0,
                PadAxisEvent {
                    ts_us,
                    clock: crate::ClockDomain::HostChip,
                    left_x,
                    left_y: 0,
                    right_x,
                    right_y: 0,
                    left_trigger: 0,
                    right_trigger: ts_us as u16,
                },
            );
            mock.push_pad_motion(
                0,
                crate::PadMotionEvent {
                    ts_us,
                    clock: crate::ClockDomain::HostChip,
                    gyro_x: left_x.into(),
                    gyro_y: 0,
                    gyro_z: right_x.into(),
                    accel_x: 0,
                    accel_y: 0,
                    accel_z: ts_us as i32,
                },
            );
        };
        let times = |s: &crate::EventStream, n: usize| -> Vec<u32> {
            let mut got = Vec::new();
            for _ in 0..n {
                got.push(match s.recv_timeout(SOON) {
                    Some(CatchEvent::PadAxes(p)) => p.ts_us,
                    Some(CatchEvent::PadMotion(p)) => p.ts_us,
                    other => panic!("{other:?} after {got:?}"),
                });
            }
            assert_eq!(s.try_recv(), None, "after {got:?}");
            got
        };
        push(1, 5, 0);
        push(2, 6, 0);
        push(3, 6, 9);
        push(4, 7, 9);
        push(5, 7, 0);
        assert_eq!(times(&every_axis, 5), [1, 2, 3, 4, 5]);
        assert_eq!(times(&every_motion, 5), [1, 2, 3, 4, 5]);
        assert_eq!(times(&right_x, 2), [3, 5]);
        assert_eq!(times(&gyro_z, 3), [1, 3, 5]);
        let late = CatchFilter::watch_pad_axis(PadAxis::RightX);
        let late = dev.catch_events([late]).unwrap();
        push(6, 8, 0);
        push(7, 9, 0);
        assert_eq!(times(&every_axis, 2), [6, 7]);
        // It starts with the values at 5, and the axis stays there.
        assert_eq!(times(&late, 1), [5]);
        assert_eq!(right_x.try_recv(), None);
    }

    #[test]
    fn a_one_sided_stream_starts_with_the_state_of_a_control_at_rest() {
        let (_mock, dev) = open();
        for (filter, d) in [
            (CatchFilter::watch_pad_axes(), Direction::Positive),
            (CatchFilter::watch(PadTouch::First), Direction::PRESS),
        ] {
            let stream = dev.catch_events([filter.with_direction(d)]).unwrap();
            dev.query_stats().unwrap(); // replied to after the states
            let values = stream
                .try_iter()
                .filter(|e| !matches!(e, CatchEvent::Usages(_)))
                .count();
            assert_eq!(values, 1, "{filter:?}");
        }
    }

    // `Positive` takes an event above 0 and the one that leaves, `Negative` the same below 0. A motor gives no
    // starting state until the game sets it, so its first event is one.
    #[test]
    fn a_one_sided_stream_takes_its_side_and_the_event_that_leaves_it() {
        let (mock, dev) = open();
        let side = |f: CatchFilter, d| started(&dev, [f.with_direction(d)]);
        let (up, down) = (Direction::Positive, Direction::Negative);
        let left_x = CatchFilter::watch_pad_axis(PadAxis::LeftX);
        let gyro_x = CatchFilter::watch_pad_motion(PadMotion::GyroX);
        let low = CatchFilter::watch_pad_output(PadOutput::MotorLow);
        let finger = CatchFilter::watch(PadTouch::First);
        let streams = [
            (side(left_x, up), &[1, 2, 5, 6][..]),
            (side(left_x, down), &[2, 3]),
            (side(CatchFilter::watch_pad_axes(), up), &[1, 2, 3, 4, 5, 6]),
            (side(CatchFilter::watch_pad_axes(), down), &[2, 3]),
            (side(gyro_x, up), &[1, 2, 5, 6]),
            (side(gyro_x, down), &[2, 3]),
            (side(CatchFilter::watch_pad_motions(), down), &[2, 3]),
            (side(low, up), &[1, 2, 5, 6]),
            (side(low, down), &[1]),
            (side(CatchFilter::watch_pad_outputs(), up), &[1, 2, 5, 6]),
            (side(finger, up), &[1, 5]),
            (side(finger, down), &[2, 6]),
        ];
        let clock = crate::ClockDomain::HostChip;
        // The right trigger moves at 3 and 4, where the stick isn't above 0.
        for (ts_us, left_x, right_trigger) in [
            (1u32, 7i16, 0u16),
            (2, -4, 0),
            (3, 0, 5),
            (4, 0, 0),
            (5, 3, 0),
            (6, 0, 0),
            (7, 0, 0),
        ] {
            mock.push_pad_axes(
                0,
                PadAxisEvent {
                    ts_us,
                    clock,
                    left_x,
                    left_y: 0,
                    right_x: 0,
                    right_y: 0,
                    left_trigger: 0,
                    right_trigger,
                },
            );
            mock.push_pad_motion(
                0,
                crate::PadMotionEvent {
                    ts_us,
                    clock,
                    gyro_x: left_x.into(),
                    gyro_y: 0,
                    gyro_z: 0,
                    accel_x: 0,
                    accel_y: 0,
                    accel_z: 0,
                },
            );
            mock.push_pad_output(
                0,
                crate::PadOutputEvent {
                    ts_us,
                    clock: crate::ClockDomain::DeviceChip,
                    value: PadOutputValue::Motor {
                        motor: PadMotor::Low,
                        level: left_x.max(0) as u16,
                        duration: None,
                    },
                },
            );
            mock.push_pad_touch(
                0,
                crate::PadTouchEvent {
                    ts_us,
                    clock,
                    finger: PadTouch::First,
                    down: left_x > 0,
                    at: Touch::at(ts_us as u16, 0),
                },
            );
        }
        dev.query_stats().unwrap(); // replied to after the events
        for (i, (stream, want)) in streams.iter().enumerate() {
            let mut got = Vec::new();
            while let Some(e) = stream.try_recv() {
                got.push(match e {
                    CatchEvent::PadAxes(p) => p.ts_us,
                    CatchEvent::PadMotion(p) => p.ts_us,
                    CatchEvent::PadOutput(p) => p.ts_us,
                    CatchEvent::PadTouch(p) => p.ts_us,
                    other => panic!("{other:?}"),
                });
            }
            assert_eq!(got, *want, "stream {i}");
        }
    }

    #[test]
    fn an_input_stream_decodes_pad_buttons_fingers_and_values() {
        let (mock, dev) = open();
        assert!(matches!(
            dev.input_events([CatchFilter::watch_pad_outputs()]),
            Err(Error::NotAnInputFilter { .. })
        ));
        let input = dev.input_events(CatchFilter::all_input()).unwrap();
        dev.query_stats().unwrap(); // replied to after the starting states
        while input.try_recv().is_some() {}
        let south: Usage = PadButton::South.into();
        let first: Usage = PadTouch::First.into();
        mock.push_usages(0, 1, Class::PadButton, Direction::PRESS, &[south]);
        mock.push_usages(1, 1, Class::PadTouch, Direction::PRESS, &[first]);
        mock.push_pad_touch(
            2,
            crate::PadTouchEvent {
                ts_us: 1,
                clock: crate::ClockDomain::HostChip,
                finger: PadTouch::First,
                down: true,
                at: Touch::at(7, 8),
            },
        );
        mock.push_usages(3, 2, Class::PadButton, Direction::RELEASE, &[]);
        let got: Vec<Input> = (0..4)
            .map(|_| input.recv_timeout(SOON).unwrap().input)
            .collect();
        assert_eq!(
            got,
            [
                Input::Press(south),
                Input::Press(first),
                Input::PadTouch {
                    finger: PadTouch::First,
                    down: true,
                    at: Touch::at(7, 8)
                },
                Input::Release(south),
            ]
        );
        assert_eq!(input.held(Class::PadTouch), [first]);
        assert_eq!(input.held(Class::PadButton), []);
    }

    #[test]
    fn a_controller_lock_reads_back_control_by_control() {
        let mock = MockBox::new()
            .with_pad_caps(every_control())
            .with_kbd_caps(KbdCaps {
                n_keys: 255,
                lights: 1 << 2,
                ..KbdCaps::default()
            });
        let dev = Device::with_mock(mock);
        dev.lock_all(Blanket::PadAxes, Direction::Both).unwrap();
        let rows = |dev: &Device| -> Vec<(u8, u16, u8, i16)> {
            let l = dev.query_locks().unwrap();
            l.entries()
                .iter()
                .map(|e| {
                    let (class, id) = match e.scope {
                        LockScope::Target(t) => t.class_id(),
                        LockScope::Blanket(c) => (c.as_u8(), 0xFFFF),
                    };
                    (class, id, e.direction.as_u8(), e.scale)
                })
                .collect()
        };
        let every: Vec<_> = (0..6).map(|i| (13, i, 0, 0)).collect();
        assert_eq!(rows(&dev), every);
        dev.unlock_all(Blanket::PadAxes, Direction::Both).unwrap();

        dev.scale(PadMotor::Low, Direction::Both, 40).unwrap();
        dev.scale(PadOutput::EffectRight, Direction::Against, -50)
            .unwrap();
        dev.scale(PadTouchAxis::SecondY, Direction::Negative, -100)
            .unwrap();
        dev.scale(PadTouch::Second, Direction::Both, 99).unwrap();
        dev.lock_all(Blanket::KeyLights, Direction::PRESS).unwrap();
        dev.lock(PadButton::South, Direction::PRESS).unwrap();
        dev.lock(Key::A, Direction::PRESS).unwrap();
        assert_eq!(
            rows(&dev),
            [
                (17, 2, 1, 0),
                (15, 1, 0, 0),
                (15, 5, 2, -100),
                (16, 0, 0, 40),
                (16, 7, 4, -50),
                (12, 0, 1, 0),
                (1, 4, 1, 0),
            ]
        );
    }

    #[test]
    fn a_stick_in_vector_mode_reports_the_lower_scale_on_both_axes() {
        let (_, dev) = open();
        dev.set_bearing(Some(Duration::from_millis(50)), crate::BearingMode::Vector)
            .unwrap();
        dev.scale(PadAxis::RightX, Direction::Against, 40).unwrap();
        let l = dev.query_locks().unwrap();
        assert_eq!(l.scale_of(PadAxis::RightY, Direction::Against), 40);
        assert_eq!(l.scale_of(PadAxis::LeftX, Direction::Against), 100);
    }

    #[test]
    fn the_mock_drops_what_the_pad_lacks() {
        let mock = MockBox::new().with_pad_caps(PadCaps {
            kind: PadKind::XInput,
            buttons: 1,
            axes: 0x3F,
            ..PadCaps::default()
        });
        let dev = Device::with_mock(mock);
        dev.lock_all(Blanket::PadButtons, Direction::Both).unwrap();
        dev.lock_all(Blanket::PadMotion, Direction::Both).unwrap();
        assert_eq!(dev.query_locks().unwrap().entries().len(), 1);
        dev.transform_remap(PadButton::South, PadButton::Guide)
            .unwrap();
        dev.transform_swap(PadAxis::LeftX, PadAxis::RightX).unwrap();
        assert_eq!(
            dev.query_transforms().unwrap().entries,
            [Transform::swap(PadAxis::LeftX, PadAxis::RightX)]
        );
    }
}
