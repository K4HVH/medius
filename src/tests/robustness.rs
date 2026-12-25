//! Decoder resilience tests through the public API.
#![cfg(feature = "mock")]

use std::time::{Duration, Instant};

use super::started;
use crate::{Device, LogLevel, MockBox};

fn wait_until(mut f: impl FnMut() -> bool) -> bool {
    let deadline = Instant::now() + Duration::from_secs(1);
    while Instant::now() < deadline {
        if f() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    f()
}

#[test]
fn garbage_then_valid_frame_resyncs_without_panicking() {
    let mock = MockBox::new();
    let device = Device::with_mock(mock.clone());
    let rx = device.logs();

    mock.push_raw(&[0x00, 0xFF, 0x13, 0x37, 0xAB, 0xCD, 0xEF, 0x42]);
    mock.push_log(LogLevel::Info, "alive");

    let line = rx
        .recv_timeout(Duration::from_secs(1))
        .expect("a valid frame must survive preceding junk");
    assert_eq!(line.text, "alive");
}

#[test]
fn bad_crc_frame_is_dropped_and_counted() {
    let mock = MockBox::new();
    let device = Device::with_mock(mock.clone());
    let before = device.counters().crc_drops;

    mock.push_raw(&[0xA5, 0x06, 0x00, 0x02, 0x00, 0x00, 0x01, 0xFF, 0xFF]);

    assert!(
        wait_until(|| device.counters().crc_drops > before),
        "a bad-CRC frame must be dropped and counted (crc_drops did not rise)"
    );
}

// The head of a LOG frame whose LEN says `len`, with 5 bytes of its payload and nothing after.
fn cut_log(len: u8) -> [u8; 10] {
    [0xA5, 0x08, 0x00, len, 0x00, 0x02, b'c', b'u', b't', b' ']
}

#[test]
fn every_frame_behind_a_cut_one_is_read() {
    // LEN 20 is covered by the frames behind the cut one; LEN 200 never is.
    for len in [20, 200] {
        let mock = MockBox::new();
        let device = Device::with_mock(mock.clone());
        let rx = device.logs();
        let before = device.counters().crc_drops;

        mock.push_raw(&cut_log(len));
        for i in 0..4u8 {
            mock.push_log(LogLevel::Info, &format!("m{i}"));
        }

        let got: Vec<_> = (0..4)
            .filter_map(|_| rx.recv_timeout(Duration::from_secs(1)))
            .map(|line| line.text)
            .collect();
        assert_eq!(got, ["m0", "m1", "m2", "m3"], "LEN {len}");
        assert!(
            wait_until(|| device.counters().crc_drops == before + 1),
            "LEN {len}: the cut frame counts once"
        );
    }
}

// Every box reply is bounded: past the bound the box appends what fits and replies anyway.
// The mock's builders take lengths from public setters, so each truncates the same way. Unbounded,
// the count byte would wrap past 255 or the payload outgrow a frame, and `encode` would fail the
// caller's query.
use crate::types::{
    CatchClass, CatchEntry, CatchFilter, CatchState, ClipAction, ClipPacketTrigger,
    ClipPacketTriggerEntry, ClipSettings, ClipStatus, ClipTrigger, ClockDomain, DeviceInfo,
    Direction, Edge, Key, MediaKey, TrafficClass, Usage, Version,
};

fn many_usages(n: usize) -> Vec<Usage> {
    (0..n)
        .map(|i| Usage::from(MediaKey::new(0x100 + i as u16)))
        .collect()
}

#[test]
fn a_name_past_the_wire_cap_still_answers_and_reads_back_cut() {
    // A name is 32 bytes at most, and 600 bytes is more than a frame carries.
    let mock = MockBox::new();
    mock.set_version(Version {
        proto_ver: crate::protocol::PROTO_VER,
        fw_major: 3,
        fw_minor: 2,
        fw_patch: 0,
        mac: [0; 6],
        name: "n".repeat(600),
    });
    let device = Device::with_mock(mock);
    assert_eq!(device.query_version().unwrap().name, "n".repeat(32));
}

#[test]
fn a_product_past_the_wire_cap_still_answers_and_reads_back_cut() {
    // A product name is 127 bytes at most.
    let mock = MockBox::new().with_device_info(DeviceInfo {
        product: "p".repeat(600),
        ..DeviceInfo::default()
    });
    let device = Device::with_mock(mock);
    assert_eq!(device.device_info().unwrap().product, "p".repeat(127));
}

#[test]
fn a_catch_table_past_the_wire_cap_still_answers() {
    // The box's table holds 32 filters, so its reply can't name more.
    let entries: Vec<CatchEntry> = (0..256u16)
        .map(|i| CatchEntry {
            filter: CatchFilter::traffic(crate::types::TrafficClass::HidIn, i),
            dropped: 0,
        })
        .collect();
    let mock = MockBox::new().with_catch_state(CatchState {
        table_full: false,
        dropped: 7,
        clock: crate::types::ClockEstimate {
            offset_us: 0,
            rate_ppb: None,
            delay_us: 0,
            age: None,
        },
        entries,
    });
    let device = Device::with_mock(mock);
    let got = device.query_catch().unwrap();
    assert_eq!(got.entries.len(), 32);
    assert_eq!(got.dropped, 7);
    // The first 32 are what survived, in order.
    assert_eq!(got.entries[0].filter.id(), Some(0));
    assert_eq!(got.entries[31].filter.id(), Some(31));
}

#[test]
fn a_clip_status_past_the_wire_caps_still_answers() {
    // A clip holds 40 usages at most, and CLIP_TRIG_MAX is 32.
    let triggers: Vec<ClipTrigger> = (0..256u16)
        .map(|i| ClipTrigger::new(MediaKey::new(0x200 + i), Edge::Press, ClipAction::Start))
        .collect();
    let mock = MockBox::new();
    mock.set_clip_status(ClipStatus {
        ticks: 99,
        held: many_usages(256),
        ..ClipStatus::default()
    });
    // CLIP_PKT_TRIG_MAX is 8 and CLIP_PKT_MATCH_POOL is 112, which seven 16-byte matches spend. With
    // the held list full, that is the longest RESP(CLIP) the box sends: 458 bytes.
    let packet_triggers: Vec<ClipPacketTriggerEntry> = (0..256u16)
        .map(|i| ClipPacketTriggerEntry {
            trigger: ClipPacketTrigger::new(
                TrafficClass::HidIn,
                i,
                Direction::IN,
                ClipAction::Start,
            )
            .matching([i as u8; 16], [0xFF; 16]),
            hits: i,
        })
        .chain(
            [
                // Entries the box could never hold: a match longer than its compare length, and a
                // match not the length of its mask.
                ClipPacketTrigger::new(TrafficClass::Emit, 1, Direction::IN, ClipAction::Stop)
                    .matching([0; 17], [0; 17]),
                ClipPacketTrigger::new(TrafficClass::Emit, 2, Direction::IN, ClipAction::Stop)
                    .matching([0; 2], [0; 1]),
                ClipPacketTrigger::new(TrafficClass::Emit, 3, Direction::IN, ClipAction::Stop),
            ]
            .map(|trigger| ClipPacketTriggerEntry { trigger, hits: 0 }),
        )
        .collect();
    mock.set_clip_settings(ClipSettings {
        packet_triggers,
        ..ClipSettings::default()
    });
    mock.set_clip_triggers(triggers);
    let device = Device::with_mock(mock.clone());
    let clip = device.clip();
    let status = clip.query_status().unwrap();
    assert_eq!(status.held.len(), 40);
    assert_eq!(status.ticks, 99);
    assert!(status.is_held(MediaKey::new(0x100)));
    assert!(!status.is_held(MediaKey::new(0x128)));
    let config = clip.query_config().unwrap();
    let ids: Vec<u16> = config
        .packet_triggers
        .iter()
        .map(|e| e.trigger.id)
        .collect();
    assert_eq!(
        ids,
        [0, 1, 2, 3, 4, 5, 6, 3],
        "seven spend the pool; one bare entry fits after"
    );
    assert_eq!(config.packet_triggers[6].hits, 6);
    let reply = mock.replied_frames().pop().unwrap().payload;
    assert_eq!(reply.len(), 459);
    assert_eq!(device.query_clip_triggers().unwrap().len(), 32);
    let reply = mock.replied_frames().pop().unwrap().payload;
    assert_eq!(reply.len(), 322);
}

#[test]
fn a_usage_snapshot_past_the_wire_cap_still_arrives() {
    // A usage event lists 40 usages at most.
    let mock = MockBox::new();
    let device = Device::with_mock(mock.clone());
    let s = started(&device, [CatchFilter::everything()]);
    mock.push_usages(
        0,
        1_000,
        crate::types::Class::Media,
        Direction::PRESS,
        &many_usages(256),
    );
    match s
        .recv_timeout(Duration::from_secs(1))
        .expect("the snapshot must arrive")
    {
        crate::CatchEvent::Usages(u) => {
            assert_eq!(u.usages.len(), 40);
            assert_eq!(u.usages[0], Usage::from(MediaKey::new(0x100)));
        }
        other => panic!("expected a usage snapshot, got {other:?}"),
    }
}

#[test]
fn a_traffic_packet_past_the_wire_cap_still_arrives() {
    // A traffic event carries 180 bytes at most; true_len still gives the length before the cut.
    let mock = MockBox::new();
    let device = Device::with_mock(mock.clone());
    let s = started(&device, [CatchFilter::everything()]);
    let bytes: Vec<u8> = (0..600u16).map(|i| i as u8).collect();
    mock.push_traffic(
        0,
        1_000,
        ClockDomain::DeviceChip,
        CatchClass::Emit,
        1,
        Direction::IN,
        0,
        600,
        &bytes,
    );
    match s
        .recv_timeout(Duration::from_secs(1))
        .expect("the packet must arrive")
    {
        crate::CatchEvent::Traffic(t) => {
            assert_eq!(t.bytes.len(), 180);
            assert_eq!(t.bytes[..4], bytes[..4]);
            assert_eq!(t.true_len, 600);
            assert!(t.truncated());
        }
        other => panic!("expected traffic, got {other:?}"),
    }
}

#[test]
fn a_log_line_past_what_a_frame_carries_still_arrives() {
    // The only LOG text bound is the frame's: MAX_PAYLOAD less the level byte.
    let mock = MockBox::new();
    let device = Device::with_mock(mock.clone());
    let rx = device.logs();
    mock.push_log(LogLevel::Warn, &"x".repeat(600));
    let line = rx
        .recv_timeout(Duration::from_secs(1))
        .expect("the line must arrive");
    assert_eq!(line.level, LogLevel::Warn);
    assert_eq!(line.text.len(), crate::protocol::opcode::MAX_PAYLOAD - 1);
}

#[test]
fn a_key_snapshot_at_the_cap_is_untouched() {
    // The caps cut only past the bound, never what fits: 40 usages is exactly the bound.
    let mock = MockBox::new();
    let device = Device::with_mock(mock.clone());
    let s = started(&device, [CatchFilter::everything()]);
    let usages: Vec<Usage> = (0..40u8).map(|i| Usage::from(Key::new(0x04 + i))).collect();
    mock.push_usages(
        0,
        1_000,
        crate::types::Class::Key,
        Direction::PRESS,
        &usages,
    );
    match s
        .recv_timeout(Duration::from_secs(1))
        .expect("the snapshot must arrive")
    {
        crate::CatchEvent::Usages(u) => assert_eq!(u.usages, usages),
        other => panic!("expected a usage snapshot, got {other:?}"),
    }
}
