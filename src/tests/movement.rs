//! `MOVE` payload bytes and the per-command movement-riding override, pinned to the `ctrl_proto.h` wire format.

use crate::protocol::command::move_payload;
use crate::protocol::opcode::{MV_F_DISCARD, MV_F_FLUSH, MV_F_NOW};
use crate::types::{Motion, MoveTiming, PendingMotion};

fn cursor(dx: i16, dy: i16, flags: u8) -> Vec<u8> {
    move_payload(Motion::Cursor { dx, dy }, flags)
}

#[test]
fn move_payload_bytes() {
    assert_eq!(cursor(10, -3, 0), [0, 10, 0, 0xFD, 0xFF, 0]);
    assert_eq!(cursor(0, 0, 0), [0, 0, 0, 0, 0, 0]);
    assert_eq!(cursor(-32768, 32767, 0), [0, 0x00, 0x80, 0xFF, 0x7F, 0]);
    assert_eq!(move_payload(Motion::Wheel(-1), 0), [1, 0xFF, 0xFF, 0]);
    assert_eq!(move_payload(Motion::Wheel(300), 0), [1, 0x2C, 0x01, 0]);
    assert_eq!(move_payload(Motion::Pan(-1), 0), [2, 0xFF, 0xFF, 0]);
    assert_eq!(move_payload(Motion::Pan(300), 0), [2, 0x2C, 0x01, 0]);
}

#[test]
fn move_flag_bytes() {
    assert_eq!(MoveTiming::default(), MoveTiming::Ride);
    assert_eq!(PendingMotion::default(), PendingMotion::Keep);
    assert_eq!(cursor(1, 1, MV_F_NOW)[5], 0x01);
    assert_eq!(cursor(1, 1, MV_F_FLUSH)[5], 0x02);
    assert_eq!(cursor(1, 1, MV_F_DISCARD)[5], 0x04);
    assert_eq!(cursor(1, 1, MV_F_NOW | MV_F_FLUSH)[5], 0x03);
}

#[cfg(feature = "mock")]
#[test]
fn move_verbs_send_the_flags_they_promise() {
    use crate::protocol::FrameType;
    use crate::{Device, MockBox};

    let mock = MockBox::new();
    let device = Device::with_mock(mock.clone());
    mock.clear_recorded();

    device.move_rel(7, -2).unwrap();
    device.move_rel_now(7, -2).unwrap();
    device.wheel(3).unwrap();
    device.wheel_now(3).unwrap();
    device.pan(6).unwrap();
    device.pan_now(6).unwrap();
    device.flush_motion().unwrap();
    device.discard_motion().unwrap();
    device
        .move_axis(
            Motion::Cursor { dx: 5, dy: 5 },
            MoveTiming::Now,
            PendingMotion::Flush,
        )
        .unwrap();

    device
        .move_axis(Motion::Wheel(4), MoveTiming::Ride, PendingMotion::Flush)
        .unwrap();
    device
        .move_axis(Motion::Wheel(0), MoveTiming::Now, PendingMotion::Discard)
        .unwrap();
    device
        .move_axis(Motion::Pan(4), MoveTiming::Ride, PendingMotion::Flush)
        .unwrap();

    let sent: Vec<Vec<u8>> = mock
        .recorded_frames()
        .into_iter()
        .filter(|f| f.ty == FrameType::Move)
        .map(|f| f.payload)
        .collect();
    assert_eq!(
        sent,
        vec![
            vec![0, 7, 0, 0xFE, 0xFF, 0x00], // move_rel: rides, hoard kept
            vec![0, 7, 0, 0xFE, 0xFF, 0x01], // move_rel_now: NOW
            vec![1, 3, 0, 0x00],             // wheel: rides
            vec![1, 3, 0, 0x01],             // wheel_now: NOW
            vec![2, 6, 0, 0x00],             // pan: motion kind 2, rides
            vec![2, 6, 0, 0x01],             // pan_now: NOW
            vec![0, 0, 0, 0, 0, 0x02],       // flush_motion: zero delta, FLUSH
            vec![0, 0, 0, 0, 0, 0x04],       // discard_motion: zero delta, DISCARD
            vec![0, 5, 0, 5, 0, 0x03],       // move_axis: NOW | FLUSH
            vec![1, 4, 0, 0x02],             // the wheel entry point takes the pending flags too
            vec![1, 0, 0, 0x05],             // ...and NOW | DISCARD
            vec![2, 4, 0, 0x02],             // pan through move_axis: FLUSH
        ]
    );
}

#[cfg(feature = "mock")]
#[test]
fn pad_moves_send_their_values_now_or_not() {
    use crate::protocol::FrameType;
    use crate::{Device, MockBox, PadStick, PadTouch, PadTrigger};

    let mock = MockBox::new();
    let device = Device::with_mock(mock.clone());
    mock.clear_recorded();
    device.move_stick(PadStick::Left, 1, -2).unwrap();
    device.move_stick_now(PadStick::Right, 1, -2).unwrap();
    device.move_trigger(PadTrigger::Left, 3).unwrap();
    device.move_trigger_now(PadTrigger::Right, 3).unwrap();
    device.move_gyro(1, 2, 3).unwrap();
    device.move_gyro_now(1, 2, 3).unwrap();
    device.move_accel(1, 2, 3).unwrap();
    device.move_accel_now(1, 2, 3).unwrap();
    device.move_finger(PadTouch::First, 1, 2).unwrap();
    device.move_finger_now(PadTouch::Second, 1, 2).unwrap();
    device
        .move_axis(
            Motion::Trigger {
                trigger: PadTrigger::Left,
                value: 4,
            },
            MoveTiming::Now,
            PendingMotion::Flush,
        )
        .unwrap();

    let stick = [1, 0, 0, 0, 0xFE, 0xFF, 0xFF, 0xFF];
    let xyz = [1, 0, 0, 0, 2, 0, 0, 0, 3, 0, 0, 0];
    let want: [(u8, &[u8], u8); 11] = [
        (3, &stick, 0),
        (4, &stick, 1),
        (5, &[3, 0, 0, 0], 0),
        (6, &[3, 0, 0, 0], 1),
        (7, &xyz, 0),
        (7, &xyz, 1),
        (8, &xyz, 0),
        (8, &xyz, 1),
        (9, &[1, 0, 2, 0], 0),
        (10, &[1, 0, 2, 0], 1),
        (5, &[4, 0, 0, 0], 3),
    ];
    let sent: Vec<Vec<u8>> = mock
        .recorded_frames()
        .into_iter()
        .filter(|f| f.ty == FrameType::Move)
        .map(|f| f.payload)
        .collect();
    let want: Vec<Vec<u8>> = want
        .iter()
        .map(|&(motion, values, flags)| [&[motion], values, &[flags]].concat())
        .collect();
    assert_eq!(sent, want);
}
