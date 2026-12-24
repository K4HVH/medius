use std::sync::Arc;
use std::time::Duration;

use std::time::Instant;

use crate::Device;
use crate::link::reconnect::probe_clip;
use crate::protocol::opcode::{Q_CLIP, Q_CLIP_TRIGGERS};
use crate::protocol::{FrameType, encode};
use crate::transport::Disconnected;
use crate::transport::mock::MockTransport;
use crate::types::{
    Button, ClipAction, ClipBuilder, ClipPacketTrigger, ClipTrigger, Direction, Edge, LogLevel,
    PadAxis, TrafficClass,
};

#[test]
fn transport_swap_resets_decoder() {
    let mock_a = Arc::new(MockTransport::new());
    let device = Device::from_transport_with_cadence(mock_a.clone(), Duration::from_secs(60));
    let rx = device.logs();

    let partial = encode(FrameType::Log, 0, &[2, b'o', b'l', b'd']).unwrap();
    let cut = partial.len() / 2;
    mock_a.push_bytes(&partial[..cut]);
    std::thread::sleep(Duration::from_millis(20));

    let mock_b = Arc::new(MockTransport::new());
    device.link.transport_slot().swap(mock_b.clone());
    mock_b.push_frame(FrameType::Log, 0, &[2, b'n', b'e', b'w']);

    let line = rx
        .recv_timeout(Duration::from_secs(1))
        .expect("the post-swap LOG must decode cleanly");
    assert_eq!(line.level, LogLevel::Info);
    assert_eq!(line.text, "new");
}

// RESP(CLIP) with `total` bytes loaded, nothing held and no packet triggers.
fn clip_reply(total: u32) -> Vec<u8> {
    let mut p = vec![0u8; 31];
    p[0] = Q_CLIP;
    p[6..10].copy_from_slice(&total.to_le_bytes());
    p.extend_from_slice(&[0, 0, 0]);
    p
}

const NO_TRIGGERS: [u8; 2] = [Q_CLIP_TRIGGERS, 0];

// Every query gets every reply.
fn answering(replies: Vec<Vec<u8>>) -> MockTransport {
    MockTransport::with_responder(move |ty, seq, _| {
        let mut out = Vec::new();
        if ty == FrameType::Query {
            for r in &replies {
                out.extend(encode(FrameType::Resp, seq, r).unwrap());
            }
        }
        out
    })
}

// A reconnect reads the box's clip off the reopened port before the reader thread is on it.
#[test]
fn the_clip_probe_takes_the_first_reply_for_its_selector() {
    // A reply for another selector ahead of it is some other query's.
    let other = vec![1u8, 7, 3, 4, 1];
    let got = probe_clip(&answering(vec![
        other,
        clip_reply(40),
        NO_TRIGGERS.to_vec(),
    ]))
    .expect("a clip reply");
    assert_eq!(got.0.total, 40);

    // A later reply never replaces the one already taken, readable or not.
    let got = probe_clip(&answering(vec![
        clip_reply(40),
        clip_reply(9),
        vec![Q_CLIP, 0],
        NO_TRIGGERS.to_vec(),
    ]))
    .expect("the first reply stands");
    assert_eq!(got.0.total, 40);
}

// The reconnect adopts what the probe reads; a trigger the box holds keeps the keepalive running by
// itself.
#[test]
fn the_clip_probe_reads_the_triggers_the_reconnect_adopts() {
    let mut reply = clip_reply(0);
    *reply.last_mut().unwrap() = 1;
    reply.extend_from_slice(&[
        0x04, 0x02, 0x00, 0x01, 0x00, 0x04, 0x01, 0x02, 0x09, 0x00, 0x07, 0x20, 0xFF, 0x20,
    ]);
    // The right trigger past -5 (class 13, id 5), pressed, toggles.
    let mut rows = vec![Q_CLIP_TRIGGERS, 1];
    rows.extend_from_slice(&[13, 5, 0, 1, 5, 0, 0xFB, 0xFF, 0xFF, 0xFF]);
    let (status, settings, triggers) =
        probe_clip(&answering(vec![reply, rows])).expect("a clip reply");
    let trigger = ClipTrigger::new(PadAxis::RightTrigger, Edge::Press, ClipAction::Toggle).past(-5);
    assert_eq!(triggers, [trigger]);
    let held = ClipPacketTrigger::new(TrafficClass::HidIn, 2, Direction::IN, ClipAction::Start)
        .matching([0x07, 0x20], [0xFF, 0x20])
        .once_per_run(1);
    assert_eq!(settings.packet_triggers.len(), 1);
    assert_eq!(settings.packet_triggers[0].trigger, held);
    assert_eq!(settings.packet_triggers[0].hits, 9);

    let mock = Arc::new(MockTransport::new());
    let device = Device::from_transport_with_cadence(mock, Duration::from_secs(60));
    let idle = || device.link.desired().lock().is_idle();
    device
        .link
        .desired()
        .lock()
        .clip_adopt(&status, &settings, &triggers);
    // The adopted keys are the ones the caller's triggers name, so their unbinds let the keepalive idle.
    device.clip().unbind_packet(&held).unwrap();
    assert!(!idle(), "the adopted trigger is held");
    device
        .clip()
        .unbind_past(trigger.on, trigger.edge, trigger.level)
        .unwrap();
    assert!(idle());
}

// A box that replies in an unreadable shape does so to every re-send, so the probe ends on the
// first reply and the reconnect doesn't wait out the deadline.
#[test]
fn a_clip_reply_the_crate_cannot_read_ends_the_probe_at_once() {
    let mut older = vec![0u8; 25];
    older[0] = Q_CLIP;
    older.extend_from_slice(&[0, 0]);
    let start = Instant::now();
    assert!(probe_clip(&answering(vec![older])).is_none());
    assert!(
        start.elapsed() < Duration::from_millis(300),
        "{:?}",
        start.elapsed()
    );
}

// Clip state is recorded once the frame is sent, so a call that set some on a dropped link leaves nothing
// for the keepalive.
#[test]
fn a_clip_call_that_never_went_out_records_nothing() {
    let mock = Arc::new(MockTransport::new());
    let device = Device::from_transport_with_cadence(mock.clone(), Duration::from_secs(60));
    let clip = device.clip();
    let idle = || device.link.desired().lock().is_idle();
    let mut one = ClipBuilder::new();
    one.move_by(1, 0);
    let trigger = ClipTrigger::new(Button::SIDE1, Edge::Press, ClipAction::Start);
    let packet = ClipPacketTrigger::new(TrafficClass::Emit, 1, Direction::IN, ClipAction::Start);

    device.link.transport_slot().swap(Arc::new(Disconnected));
    assert!(clip.append(&one).is_err());
    assert!(clip.set_ride(true).is_err());
    assert!(clip.bind(trigger).is_err());
    assert!(clip.bind_packet(&packet).is_err());
    assert!(idle());
}

// RESP(VERSION) for a box on `proto` with base MAC `mac`.
fn version_reply(proto: u8, mac: [u8; 6]) -> Vec<u8> {
    let mut p = vec![crate::protocol::opcode::Q_VERSION, proto, 3, 4, 0];
    p.extend_from_slice(&mac);
    p
}

// The same box after a reflash: every other query gets an unreadable reply, ending that probe at
// once.
fn reflashed(proto: u8, mac: [u8; 6]) -> Arc<dyn crate::transport::Transport> {
    Arc::new(MockTransport::with_responder(
        move |ty, seq, payload| match (ty, payload.first()) {
            (FrameType::Query, Some(&crate::protocol::opcode::Q_VERSION)) => {
                encode(FrameType::Resp, seq, &version_reply(proto, mac)).unwrap()
            }
            (FrameType::Query, Some(&what)) => encode(FrameType::Resp, seq, &[what]).unwrap(),
            _ => Vec::new(),
        },
    ))
}

#[test]
fn a_rescan_refuses_the_box_back_on_another_protocol() {
    let mac = [0x5A, 0x4E, 0x00, 0x11, 0x1E, 0x28];
    let device = Device::from_transport_with_cadence(
        Arc::new(MockTransport::new()),
        Duration::from_secs(60),
    );
    device
        .link
        .set_identity(crate::link::reconnect::BoxIdentity { serial: None, mac });

    // v3.4.1 firmware reports protocol 8, and a later firmware a higher one. Neither is taken back.
    for proto in [8, crate::PROTO_VER + 1] {
        let port = reflashed(proto, mac);
        let err = device
            .link
            .adopt_reopened(vec![("/dev/ttyACM0".into(), Arc::clone(&port))])
            .unwrap_err();
        assert!(
            matches!(err, crate::Error::BadProtoVer { got } if got == proto),
            "{proto}: {err:?}"
        );
        assert_eq!(Arc::strong_count(&port), 1, "{proto}: the port was adopted");
        assert_eq!(device.counters().reconnects, 0);
    }

    // On this build's protocol the same box is taken back.
    let port = reflashed(crate::PROTO_VER, mac);
    device
        .link
        .adopt_reopened(vec![("/dev/ttyACM0".into(), Arc::clone(&port))])
        .expect("the box on this build's protocol is adopted");
    assert_eq!(device.counters().reconnects, 1);
}

#[cfg(feature = "mock")]
#[test]
fn an_open_stream_carries_on_after_a_reconnect() {
    use crate::types::{CatchFilter, Class, TrafficClass};

    let device = Device::from_transport_with_cadence(
        Arc::new(MockTransport::new()),
        Duration::from_secs(60),
    );
    let events = device
        .catch_events([
            CatchFilter::watch(Button::LEFT),
            CatchFilter::traffic(TrafficClass::VendorBulk, 3),
        ])
        .unwrap();

    device.link.transport_slot().swap(Arc::new(Disconnected));
    let err = device.press(Button::LEFT).unwrap_err();
    assert!(matches!(err, crate::Error::Io(_)), "{err:?}");
    assert!(events.is_connected());

    let resubscribed = |device: &Device| {
        let back = crate::mock::MockBox::new();
        device
            .link
            .adopt_reopened(vec![("/dev/ttyACM0".into(), back.transport())])
            .unwrap();
        let frames = back.recorded_frames().into_iter();
        let catch: Vec<_> = frames
            .filter(|f| f.ty == FrameType::Catch)
            .map(|f| f.payload)
            .collect();
        (back, catch)
    };
    // The box sends a state only for an entry it turns on, and the button may have been let go unseen.
    let (back, catch) = resubscribed(&device);
    assert_eq!(
        catch,
        [
            [0, 0xFF, 0xFF, 0, 0, 0],
            [0, 0xFF, 0xFF, 0, 1, 0],
            [7, 3, 0, 0, 1, 0]
        ]
    );
    let start = events.recv_timeout(Duration::from_secs(1));
    assert_eq!(start.map(|e| e.ts_us()), Some(0));
    back.push_usages(
        0,
        7,
        Class::Button,
        Direction::PRESS,
        &[Button::LEFT.into()],
    );
    let event = events.recv_timeout(Duration::from_secs(1));
    assert_eq!(event.map(|e| e.ts_us()), Some(7));

    // Turning the wildcard off turns off everything, so it comes once and first.
    let _all = device.catch_events([CatchFilter::everything()]).unwrap();
    let (_, catch) = resubscribed(&device);
    assert_eq!(catch.len(), 4);
    assert_eq!(catch[0], [0xFF, 0xFF, 0xFF, 0, 0, 0]);
    assert!(catch[1..].iter().all(|p| p[4] == 1), "{catch:?}");
}

#[cfg(feature = "mock")]
mod let_go {
    use super::*;
    use crate::types::{
        Axis, CatchFilter, Class, Key, KeyLight, MediaKey, PadButton, PadMotor, PadStick, PadTouch,
        PadTrigger, RewriteAction, RewriteClass, RewriteRule, Transform,
    };
    use crate::{Blanket, MockBox, Result};

    type LetGo = Box<dyn FnOnce(&Device) -> Result<()>>;
    type Kind = (&'static str, fn(&Device) -> LetGo);

    // Every kind of state a program can hold: each sets one and gives back the call that lets it go.
    fn kinds() -> Vec<Kind> {
        fn rule() -> RewriteRule {
            RewriteRule::new(RewriteClass::Emit, 1, Direction::IN, RewriteAction::Drop)
        }
        fn trigger() -> ClipTrigger {
            ClipTrigger::new(Button::SIDE1, Edge::Press, ClipAction::Start)
        }
        fn packet() -> ClipPacketTrigger {
            ClipPacketTrigger::new(TrafficClass::Emit, 1, Direction::IN, ClipAction::Start)
        }
        vec![
            ("button", |d| {
                d.press(Button::LEFT).unwrap();
                Box::new(|d| d.release(Button::LEFT))
            }),
            ("forced key", |d| {
                d.force_release(Key::A).unwrap();
                Box::new(|d| d.release(Key::A))
            }),
            ("media", |d| {
                d.press(MediaKey::MUTE).unwrap();
                Box::new(|d| d.release(MediaKey::MUTE))
            }),
            ("pad button", |d| {
                d.press(PadButton::South).unwrap();
                Box::new(|d| d.release(PadButton::South))
            }),
            ("finger", |d| {
                d.press(PadTouch::First).unwrap();
                Box::new(|d| d.release(PadTouch::First))
            }),
            ("finger position", |d| {
                d.move_finger(PadTouch::First, 5, 6).unwrap();
                Box::new(|d| d.move_finger(PadTouch::First, 0, 0))
            }),
            ("stick", |d| {
                d.move_stick(PadStick::Left, 5, 6).unwrap();
                Box::new(|d| d.move_stick(PadStick::Left, 0, 0))
            }),
            ("pad trigger", |d| {
                d.move_trigger(PadTrigger::Left, 5).unwrap();
                Box::new(|d| d.move_trigger(PadTrigger::Left, 0))
            }),
            ("gyro", |d| {
                d.move_gyro(1, 2, 3).unwrap();
                Box::new(|d| d.move_gyro(0, 0, 0))
            }),
            ("accelerometer", |d| {
                d.move_accel(1, 2, 3).unwrap();
                Box::new(|d| d.move_accel(0, 0, 0))
            }),
            ("motor", |d| {
                d.output(PadMotor::Low, 5).unwrap();
                Box::new(|d| d.release(PadMotor::Low))
            }),
            ("keyboard light", |d| {
                d.output(KeyLight::CapsLock, true).unwrap();
                Box::new(|d| d.release(KeyLight::CapsLock))
            }),
            ("lock", |d| {
                d.lock(Axis::X, Direction::Both).unwrap();
                Box::new(|d| d.unlock(Axis::X, Direction::Both))
            }),
            ("two locks", |d| {
                d.lock_all(Blanket::Aim, Direction::Both).unwrap();
                Box::new(|d| d.unlock_all(Blanket::Aim, Direction::Both))
            }),
            ("transform", |d| {
                let t = Transform::swap(Axis::X, Axis::Y);
                d.transform(&t).unwrap();
                Box::new(move |d| d.untransform(&t))
            }),
            ("transforms", |d| {
                d.transform_swap(Axis::X, Axis::Y).unwrap();
                Box::new(|d| d.clear_transforms())
            }),
            ("rewrite rule", |d| {
                d.set_rewrite(&rule()).unwrap();
                Box::new(|d| d.remove_rewrite(&rule()))
            }),
            ("rewrite rules", |d| {
                d.set_rewrite(&rule()).unwrap();
                Box::new(|d| d.clear_rewrite())
            }),
            ("clip setting", |d| {
                d.clip().set_ride(true).unwrap();
                Box::new(|d| d.clip().set_ride(false))
            }),
            ("clip trigger", |d| {
                d.clip().bind(trigger()).unwrap();
                Box::new(|d| d.clip().unbind(Button::SIDE1, Edge::Press))
            }),
            ("packet trigger", |d| {
                d.clip().bind_packet(&packet()).unwrap();
                Box::new(|d| d.clip().unbind_packet(&packet()))
            }),
            ("clip triggers", |d| {
                d.clip().bind(trigger()).unwrap();
                Box::new(|d| d.clip().clear_triggers())
            }),
            ("clip", |d| {
                let mut one = ClipBuilder::new();
                one.move_by(1, 0);
                d.clip().append(&one).unwrap();
                Box::new(|d| d.clip().clear())
            }),
        ]
    }

    // Every command that isn't a query, recorded from `from` on.
    fn commands(mock: &MockBox, from: usize) -> Vec<(FrameType, Vec<u8>)> {
        mock.recorded_frames()[from..]
            .iter()
            .filter(|f| f.ty != FrameType::Query)
            .map(|f| (f.ty, f.payload.clone()))
            .collect()
    }

    fn opened() -> (MockBox, Device) {
        let mock = MockBox::new().with_imperfect(true);
        let device = Device::from_transport_with_cadence(mock.transport(), Duration::from_secs(60));
        (mock, device)
    }

    fn drop_link(device: &Device) {
        device.link.transport_slot().swap(Arc::new(Disconnected));
    }

    fn reconnect(device: &Device, mock: &MockBox) {
        let port = vec![("/dev/ttyACM0".into(), mock.transport())];
        device.link.adopt_reopened(port).unwrap();
    }

    #[test]
    fn what_was_let_go_on_a_dropped_link_is_let_go_by_the_reconnect() {
        for (what, hold) in kinds() {
            let (mock, device) = opened();
            let let_go = hold(&device);
            let from = mock.recorded();
            let_go(&device).unwrap();
            let live = commands(&mock, from);

            let (mock, device) = opened();
            let let_go = hold(&device);
            drop_link(&device);
            let sent = let_go(&device);
            assert!(matches!(sent, Err(crate::Error::Io(_))), "{what}: {sent:?}");
            let from = mock.recorded();
            reconnect(&device, &mock);
            assert_eq!(commands(&mock, from), live, "{what}");
            assert!(device.link.desired().lock().is_idle(), "{what}");
            reconnect(&device, &mock);
            assert_eq!(commands(&mock, from), live, "{what}: sent twice");
        }
    }

    // Closing a stream reports nothing, so the reconnect is all that takes its entries off the box.
    #[test]
    fn a_stream_closed_on_a_dropped_link_leaves_the_box() {
        let (mock, device) = opened();
        let keys = CatchFilter::watch_class(Class::Key);
        let bulk = |id| CatchFilter::traffic(TrafficClass::VendorBulk, id);
        let kept = device.catch_events([keys]).unwrap();
        let closed = device.catch_events([bulk(3), bulk(4)]).unwrap();
        drop_link(&device);
        drop(closed);
        reconnect(&device, &mock);
        let on: Vec<_> = device.query_catch().unwrap().entries;
        let on: Vec<_> = on.into_iter().map(|e| e.filter).collect();
        assert_eq!(on, [keys]);
        drop(kept);
    }

    #[test]
    fn a_reset_on_a_dropped_link_is_sent_by_the_reconnect() {
        for reset in [Device::reset, Device::factory_reset] {
            let (mock, device) = opened();
            device.lock(Axis::X, Direction::Both).unwrap();
            drop_link(&device);
            assert!(reset(&device).is_err());
            let from = mock.recorded();
            reconnect(&device, &mock);
            // Never the factory reset's: erasing the box's store waits for a call that returns Ok.
            assert_eq!(commands(&mock, from), [(FrameType::Reset, vec![0])]);
        }
    }

    // A press stays asked for when it can't be sent, so it goes on after the release that came before it.
    #[test]
    fn what_is_held_goes_on_after_what_was_let_go() {
        let (mock, device) = opened();
        device.press(Key::A).unwrap();
        drop_link(&device);
        assert!(device.release(Key::A).is_err());
        assert!(device.press(Key::A).is_err());
        let from = mock.recorded();
        reconnect(&device, &mock);
        let sent: Vec<_> = commands(&mock, from).into_iter().map(|c| c.1).collect();
        assert_eq!(sent, [[1, 4, 0, 0], [1, 4, 0, 1]]);
    }

    // A write can fail with the port still open, so the next command or the next tick sends it.
    #[test]
    fn what_was_let_go_is_ahead_of_the_next_command() {
        let (mock, device) = opened();
        device.lock(Axis::X, Direction::Both).unwrap();
        drop_link(&device);
        assert!(device.unlock(Axis::X, Direction::Both).is_err());
        device.link.transport_slot().swap(mock.transport());
        let from = mock.recorded();
        device.lock(Axis::X, Direction::Positive).unwrap();
        let sent: Vec<_> = commands(&mock, from).into_iter().map(|c| c.1).collect();
        assert_eq!(sent, [[3, 0, 0, 0, 100, 0], [3, 0, 0, 1, 0, 0]]);
    }

    #[test]
    fn the_keepalive_sends_what_was_let_go_once() {
        let mock = MockBox::new();
        let device = Device::with_mock(mock.clone());
        device.press(Button::LEFT).unwrap();
        drop_link(&device);
        assert!(device.release(Button::LEFT).is_err());
        let from = mock.recorded();
        device.link.transport_slot().swap(mock.transport());
        std::thread::sleep(Duration::from_millis(1200));
        let after: Vec<_> = mock.recorded_frames()[from..].to_vec();
        let after: Vec<_> = after.iter().map(|f| (f.ty, &f.payload[..])).collect();
        assert_eq!(after, [(FrameType::Inject, &[0, 0, 0, 0][..])]);
    }
}
