//! `TRANSFORM`: payload bytes, op and control vocabulary, `RESP(TRANSFORMS)` decode, and the
//! MockBox round trip through the table lifecycle.

use crate::protocol::command::transform_payload;
use crate::protocol::{Resp, parse_resp};
use crate::types::{
    Axis, Button, Class, Key, KeyLight, LockTarget, PadAxis, PadHaptic, PadLight, PadTrigger,
    Transform, TransformOp, Usage,
};

#[test]
fn transform_payload_bytes() {
    // Remap X (class 3, id 0) to Y (id 1).
    let p = transform_payload(0, (3, 0), (3, 1), 1, None);
    assert_eq!(p, [0, 3, 0x00, 0x00, 3, 0x01, 0x00, 1]);
    // Button 6 (class 0) to media 0x0233 (class 2): a u8 truncation of the id fails here.
    let p = transform_payload(0, (0, 6), (2, 0x0233), 1, None);
    assert_eq!(p, [0, 0, 0x06, 0x00, 2, 0x33, 0x02, 1]);
    // The whole-table clear: op ignored, both classes 0xFF, both ids 0xFFFF, state 0.
    let p = transform_payload(0, (0xFF, 0xFFFF), (0xFF, 0xFFFF), 0, None);
    assert_eq!(p, [0, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00]);
}

// A u8 truncation of `did` (0x0233 to 0x33) fails here.
#[test]
fn resp_transforms_high_bytes_and_full_flag() {
    let p = [
        16, 0x01, 1, 0, 0x00, 0x06, 0x00, 2, 0x33, 0x02, 0, 0, 0, 0, 0, 0, 0, 0,
    ];
    let Some(Resp::Transforms(t)) = parse_resp(&p) else {
        panic!("not a RESP(TRANSFORMS)");
    };
    assert!(t.table_full);
    let to_media = Transform::remap(Button::new(6), Usage::new(Class::Media, 0x0233));
    assert_eq!(t.entries, [to_media]);
}

#[test]
fn resp_transforms_empty() {
    let Some(Resp::Transforms(t)) = parse_resp(&[16, 0x00, 0]) else {
        panic!("not a RESP(TRANSFORMS)");
    };
    assert!(!t.table_full);
    assert!(t.entries.is_empty());
}

#[test]
fn transform_op_wire() {
    assert_eq!(TransformOp::Remap.as_u8(), 0);
    assert_eq!(TransformOp::Swap.as_u8(), 1);
    assert_eq!(TransformOp::from_u8(0), Some(TransformOp::Remap));
    assert_eq!(TransformOp::from_u8(1), Some(TransformOp::Swap));
    assert_eq!(TransformOp::from_u8(2), Some(TransformOp::Copy));
    assert_eq!(TransformOp::from_u8(3), None);
}

#[test]
fn transform_field_class_id_roundtrips() {
    // Axis carries class 3; a usage carries INJECT's class byte.
    assert_eq!(LockTarget::Axis(Axis::X).class_id(), (3, 0));
    assert_eq!(LockTarget::Axis(Axis::Pan).class_id(), (3, 3));
    assert_eq!(LockTarget::from(Button::new(6)).class_id(), (0, 6));
    assert_eq!(
        LockTarget::from(Usage::new(Class::Media, 0x0233)).class_id(),
        (2, 0x0233)
    );

    for (cls, id) in [(3, 0), (3, 3), (0, 6), (1, 0x04), (2, 0x0233)] {
        let f = LockTarget::from_class_id(cls, id).unwrap();
        assert_eq!(f.class_id(), (cls, id));
    }
    // An axis id past pan, and a class no field names, decode to nothing.
    assert_eq!(LockTarget::from_class_id(3, 4), None);
    assert_eq!(LockTarget::from_class_id(0x0A, 0), None);

    // as_axis pulls the axis back out, and is None for a momentary usage.
    assert_eq!(LockTarget::Axis(Axis::X).as_axis(), Some(Axis::X));
    assert_eq!(LockTarget::from(Button::new(6)).as_axis(), None);
}

#[test]
fn transform_key_identifies_the_entry() {
    let a = Transform::remap(Axis::X, Axis::Y);
    assert_eq!(a.key(), Transform::swap(Axis::X, Axis::Y).key());
    assert_ne!(a.key(), Transform::remap(Axis::X, Axis::Wheel).key());
    // Each side of 0 is an entry; the size of the level isn't.
    let past = |level| Transform::remap(PadAxis::LeftX, Key::A).past(level).key();
    assert_eq!(past(100), past(200));
    assert_ne!(past(100), past(-100));
}

#[test]
fn a_factor_is_in_65536ths() {
    let scaled = |f| Transform::copy(Axis::X, Axis::Y).scaled(f).amount;
    assert_eq!(
        [1.0, 0.5, -1.0, 2.25, 0.1].map(scaled),
        [65536, 32768, -65536, 147456, 6554]
    );
}

// Any two different controls pair, but nothing sets the audio a haptic plays.
#[test]
fn transform_op_admits_mirrors_the_box() {
    let haptic: LockTarget = PadHaptic::Left.into();
    let controls = [
        Button::new(6).into(),
        KeyLight::CapsLock.into(),
        Axis::X.into(),
        PadAxis::LeftX.into(),
        LockTarget::PadEffect(PadTrigger::Right),
        PadLight::Colour.into(),
        PadLight::Player.into(),
        haptic,
    ];
    for op in [TransformOp::Remap, TransformOp::Swap, TransformOp::Copy] {
        for from in controls {
            for to in controls {
                let refused =
                    from == to || to == haptic || (op == TransformOp::Swap && from == haptic);
                assert_eq!(op.admits(from, to), !refused, "{op:?} {from:?} {to:?}");
            }
        }
    }
}

#[cfg(feature = "mock")]
mod mock_roundtrip {
    use crate::error::Error;
    use crate::types::{
        Axis, Button, Key, LockTarget, MouseCaps, Transform, TransformOp, Transforms,
    };
    use crate::{Device, FrameType, MockBox, PadAxis, PadButton, PadCaps, PadKind};

    // A set the crate wouldn't send.
    fn raw_set(device: &Device, t: &Transform) {
        let payload = crate::device::transform::set_payload(t);
        device.link.send(FrameType::Transform, &payload).unwrap();
    }

    #[test]
    fn set_query_and_clear_roundtrip() {
        let device = Device::with_mock(MockBox::new());
        device
            .transform(&Transform::swap(Axis::X, Axis::Y))
            .unwrap();

        let table = device.query_transforms().unwrap();
        assert_eq!(table.entries.len(), 1);
        assert_eq!(table.entries[0].op, TransformOp::Swap);
        assert_eq!(table.entries[0].source, LockTarget::Axis(Axis::X));
        assert_eq!(table.entries[0].dest, LockTarget::Axis(Axis::Y));
        assert!(device.query_health().unwrap().transform_on);

        device.clear_transforms().unwrap();
        assert!(device.query_transforms().unwrap().entries.is_empty());
        assert!(!device.query_health().unwrap().transform_on);
    }

    #[test]
    fn transform_is_ungated_no_opt_in_needed() {
        // The default mock has the opt-in off; a transform still installs, as it is faithful.
        let device = Device::with_mock(MockBox::new());
        assert!(!device.query_imperfect().unwrap().allowed);
        device.transform_swap(Axis::X, Axis::Y).unwrap();
        assert_eq!(device.query_transforms().unwrap().entries.len(), 1);
    }

    #[test]
    fn ergonomic_helpers_install_the_right_entries() {
        let caps = MouseCaps {
            n_buttons: 5,
            has_x: true,
            has_y: true,
            has_wheel: true,
            pan: true,
            has_report_id: false,
            n_hid: 1,
        };
        let device = Device::with_mock(MockBox::new().with_mouse_caps(caps));
        device.transform_remap(Axis::Wheel, Axis::Pan).unwrap();
        device.transform_swap(Axis::X, Axis::Y).unwrap();

        let entries = device.query_transforms().unwrap().entries;
        assert_eq!(entries.len(), 2);
        assert!(entries.iter().any(|e| e.op == TransformOp::Remap
            && e.source == LockTarget::Axis(Axis::Wheel)
            && e.dest == LockTarget::Axis(Axis::Pan)));
        assert!(entries.iter().any(|e| e.op == TransformOp::Swap
            && e.source == LockTarget::Axis(Axis::X)
            && e.dest == LockTarget::Axis(Axis::Y)));
    }

    #[test]
    fn same_key_overwrites_the_op() {
        // remap(X -> Y) and swap(X, Y) share the key (X, Y): the second overwrites, not appends.
        let device = Device::with_mock(MockBox::new());
        device.transform_remap(Axis::X, Axis::Y).unwrap();
        device.transform_swap(Axis::X, Axis::Y).unwrap();
        let entries = device.query_transforms().unwrap().entries;
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].op, TransformOp::Swap);
    }

    #[test]
    fn untransform_drops_one_entry_by_key() {
        let device = Device::with_mock(MockBox::new());
        device.transform_swap(Axis::X, Axis::Y).unwrap();
        device.transform_remap(Axis::Wheel, Axis::X).unwrap();
        assert_eq!(device.query_transforms().unwrap().entries.len(), 2);
        device
            .untransform(&Transform::swap(Axis::X, Axis::Y))
            .unwrap();
        let entries = device.query_transforms().unwrap().entries;
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].source, LockTarget::Axis(Axis::Wheel));
    }

    // A swap runs both ways, so it takes the level one way needs and the amount the other does.
    #[test]
    fn a_swap_takes_what_each_way_needs() {
        let mock = MockBox::new().with_pad_caps(PadCaps {
            kind: PadKind::XInput,
            buttons: 0x1,
            axes: 0x3F,
            ..PadCaps::default()
        });
        let device = Device::with_mock(mock.clone());
        for (a, b, takes_level, takes_amount) in [
            (Button::LEFT.into(), Axis::X.into(), true, true),
            (PadAxis::LeftX.into(), PadButton::South.into(), true, true),
            (PadAxis::LeftX.into(), Axis::X.into(), false, true),
            (Button::LEFT.into(), PadButton::South.into(), false, false),
        ] {
            let (a, b): (LockTarget, LockTarget) = (a, b);
            for (level, amount) in [(0, 0), (0, 7), (5, 0), (5, 7)] {
                mock.clear_recorded();
                let t = Transform::swap(a, b).past(level).amount(amount);
                let got = device.transform(&t);
                if (level != 0, amount != 0) == (takes_level, takes_amount) {
                    got.unwrap();
                    assert_eq!(device.query_transforms().unwrap().entries, [t]);
                    device.clear_transforms().unwrap();
                } else {
                    assert!(
                        matches!(got, Err(Error::TransformValue { .. })),
                        "{t:?}: {got:?}"
                    );
                    assert!(!mock.saw(FrameType::Transform), "{t:?}");
                }
            }
        }
    }

    #[test]
    fn a_control_onto_itself_is_rejected_before_the_wire() {
        let mock = MockBox::new();
        let device = Device::with_mock(mock.clone());
        for bad in [
            Transform::remap(Axis::X, Axis::X),
            Transform::swap(Axis::X, Axis::X),
            Transform::remap(Button::LEFT, Button::LEFT),
        ] {
            assert!(
                matches!(device.transform(&bad), Err(Error::TransformOpFields { .. })),
                "{bad:?} should be refused"
            );
        }
        assert!(!mock.saw(FrameType::Transform));
    }

    #[test]
    fn the_box_refuses_a_self_pair_on_its_own() {
        // The crate refuses one too, so use the raw send: a host without the guard must not install a
        // control onto itself, which would zero it with no error.
        let mock = MockBox::new();
        let device = Device::with_mock(mock.clone());
        raw_set(&device, &Transform::remap(Axis::X, Axis::X));
        raw_set(&device, &Transform::swap(Axis::X, Axis::X));
        assert!(mock.saw(FrameType::Transform), "both reached the wire");
        assert!(
            device.query_transforms().unwrap().entries.is_empty(),
            "and the box held neither"
        );
    }

    // The box holds no transform or clip trigger on these, so the crate would replay them for good.
    #[test]
    fn a_usage_no_device_has_is_refused_by_both_tables() {
        use crate::types::{Class, ClipAction, ClipTrigger, Edge, Usage};
        let mock = MockBox::new();
        let device = Device::with_mock(mock.clone());
        let clip = device.clip();
        let calls = |u: Usage| {
            [
                device.transform(&Transform::remap(u, Button::LEFT)),
                device.transform(&Transform::remap(Button::LEFT, u)),
                device.untransform(&Transform::remap(u, Button::LEFT)),
                clip.bind(ClipTrigger::new(u, Edge::Press, ClipAction::Stop)),
                clip.unbind(u, Edge::Press),
            ]
        };
        for (class, id) in [
            (Class::Button, 16),
            (Class::Key, 0x03),
            (Class::Key, 0x100),
            (Class::Media, 0),
        ] {
            for got in calls(Usage::new(class, id)) {
                assert!(
                    matches!(got, Err(Error::UnknownId { class: c, id: i }) if (c, i) == (class, id)),
                    "{class:?} {id}: {got:?}"
                );
            }
        }
        assert_eq!(mock.recorded(), 0);
        for (class, id) in [
            (Class::Button, 15),
            (Class::Key, 0x04),
            (Class::Key, 0xFF),
            (Class::Media, 1),
        ] {
            for got in calls(Usage::new(class, id)) {
                got.unwrap();
            }
        }
    }

    #[test]
    fn the_crate_refuses_a_set_past_the_ceiling_rather_than_holding_it_forever() {
        // Otherwise the host keeps an entry the box refused: the keepalive re-sends it every tick,
        // the state never reads idle, and after a reconnect the replay order sets which entries
        // land.
        let mock = MockBox::new();
        let device = Device::with_mock(mock.clone());
        for i in 0..Transforms::CAPACITY {
            let src = Button::new((i % 16) as u8);
            let dst = Button::new(((i + 1 + i / 16) % 16) as u8);
            device.transform(&Transform::remap(src, dst)).unwrap();
        }
        assert!(matches!(
            device.transform(&Transform::swap(Axis::X, Axis::Y)),
            Err(Error::TransformTableFull { .. })
        ));
        // An overwrite of a key already held is not an insert, so it still goes.
        device
            .transform(&Transform::remap(Button::new(0), Button::new(1)))
            .unwrap();
        // And removing one makes room again.
        device
            .untransform(&Transform::remap(Button::new(0), Button::new(1)))
            .unwrap();
        device
            .transform(&Transform::swap(Axis::X, Axis::Y))
            .unwrap();
    }

    #[test]
    fn an_undeclared_control_is_refused_by_the_box_not_the_crate() {
        // The default mock has no AC Pan or keyboard, so these structurally valid entries are sent
        // and the box refuses them: sent, but absent from the readback.
        let mock = MockBox::new();
        let device = Device::with_mock(mock.clone());
        device.transform_remap(Axis::X, Axis::Pan).unwrap(); // pan not declared
        device.transform_remap(Button::LEFT, Key::A).unwrap(); // no keyboard collection
        assert!(
            mock.saw(FrameType::Transform),
            "structurally-valid entries reach the wire"
        );
        assert!(
            device.query_transforms().unwrap().entries.is_empty(),
            "the clone declares neither control, so the box holds neither entry"
        );
        assert!(!device.query_health().unwrap().transform_on);
    }

    #[test]
    fn the_table_full_flag_is_reported() {
        let caps = MouseCaps {
            n_buttons: 16,
            has_x: true,
            has_y: true,
            has_wheel: true,
            pan: false,
            has_report_id: false,
            n_hid: 1,
        };
        let device = Device::with_mock(MockBox::new().with_mouse_caps(caps));
        // Distinct button->button remaps fill the table.
        for i in 0..Transforms::CAPACITY {
            let src = Button::new((i % 16) as u8);
            let dst = Button::new(((i + 1 + i / 16) % 16) as u8);
            device.transform(&Transform::remap(src, dst)).unwrap();
        }
        let table = device.query_transforms().unwrap();
        assert_eq!(table.entries.len(), Transforms::CAPACITY);
        assert!(!table.table_full);
        // One past is refused by the crate before it is sent, so make the box say so itself.
        raw_set(&device, &Transform::swap(Axis::X, Axis::Y));
        let table = device.query_transforms().unwrap();
        assert_eq!(table.entries.len(), Transforms::CAPACITY);
        assert!(table.table_full);
        // A removal makes room, and the flag stops advertising a table that has some.
        device
            .untransform(&Transform::remap(Button::new(0), Button::new(1)))
            .unwrap();
        let table = device.query_transforms().unwrap();
        assert_eq!(table.entries.len(), Transforms::CAPACITY - 1);
        assert!(!table.table_full);
    }

    #[test]
    fn reset_clears_the_transform_table() {
        let device = Device::with_mock(MockBox::new());
        device.transform_swap(Axis::X, Axis::Y).unwrap();
        device.reset().unwrap();
        assert!(device.query_transforms().unwrap().entries.is_empty());
    }

    #[test]
    fn each_side_of_0_is_one_entry_and_a_reapply_repeats_both() {
        let mock = MockBox::new().with_pad_caps(PadCaps {
            kind: PadKind::XInput,
            buttons: u64::MAX,
            axes: 0x3F,
            ..PadCaps::default()
        });
        let device = Device::with_mock(mock.clone());
        let left = Transform::remap(PadAxis::LeftX, PadButton::DpadLeft);
        let half = left.past(-16000);
        device.transform(&half).unwrap();
        device.transform(&left.past(100)).unwrap();
        device.transform(&left.past(16000)).unwrap();
        let entries = device.query_transforms().unwrap().entries;
        assert_eq!(entries, [half, left.past(16000)]);

        mock.clear_recorded();
        device.reapply().unwrap();
        let sent: Vec<Vec<u8>> = mock
            .recorded_frames()
            .into_iter()
            .filter(|f| f.ty == FrameType::Transform)
            .map(|f| f.payload)
            .collect();
        assert_eq!(
            sent,
            [
                [
                    0, 13, 0, 0, 12, 13, 0, 1, 0x80, 0xC1, 0xFF, 0xFF, 0, 0, 0, 0
                ],
                [
                    0, 13, 0, 0, 12, 13, 0, 1, 0x80, 0x3E, 0x00, 0x00, 0, 0, 0, 0
                ],
            ]
        );

        device.untransform(&left.past(-1)).unwrap();
        let entries = device.query_transforms().unwrap().entries;
        assert_eq!(entries, [left.past(16000)]);
        device.transform(&half).unwrap();
        device.untransform(&left).unwrap();
        assert!(device.query_transforms().unwrap().entries.is_empty());
        assert!(device.link.desired().lock().is_idle());
    }

    #[test]
    fn the_keepalive_re_asserts_a_held_transform() {
        use std::time::Duration;
        let mock = MockBox::new();
        let device =
            Device::from_transport_with_cadence(mock.transport(), Duration::from_millis(60));
        device.transform_swap(Axis::X, Axis::Y).unwrap();
        mock.clear_recorded();
        std::thread::sleep(Duration::from_millis(220));
        assert!(
            mock.saw(FrameType::Transform),
            "the keepalive must re-send the TRANSFORM entry (feeds the silence timer and rebuilds a \
             box-side clear); saw {} frames",
            mock.recorded()
        );
        drop(device);
    }
}

#[cfg(all(feature = "async", feature = "mock"))]
mod async_roundtrip {
    use futures::executor::block_on;

    use crate::types::{Axis, LockTarget, Transform, TransformOp};
    use crate::{Device, MockBox};

    #[test]
    fn async_set_and_query_transforms() {
        let device = Device::with_mock(MockBox::new()).into_async();
        device
            .transform(&Transform::swap(Axis::X, Axis::Y))
            .unwrap();
        let table = block_on(device.query_transforms()).unwrap();
        assert_eq!(table.entries.len(), 1);
        assert_eq!(table.entries[0].op, TransformOp::Swap);
        assert_eq!(table.entries[0].source, LockTarget::Axis(Axis::X));

        device.clear_transforms().unwrap();
        assert!(
            block_on(device.query_transforms())
                .unwrap()
                .entries
                .is_empty()
        );
    }

    #[test]
    fn async_ergonomics_forward_to_the_core() {
        let device = Device::with_mock(MockBox::new()).into_async();
        device.transform_remap(Axis::Wheel, Axis::X).unwrap();
        let table = block_on(device.query_transforms()).unwrap();
        assert_eq!(table.entries.len(), 1);
        assert_eq!(table.entries[0].op, TransformOp::Remap);
        assert_eq!(table.entries[0].dest, LockTarget::Axis(Axis::X));
    }
}
