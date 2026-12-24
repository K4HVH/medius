use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};

use crate::device::inject::{validate_inject, validate_table_usage};
use crate::device::raw::{validate_raw_direction, validate_transfer_data};
use crate::error::{Error, Result};
use crate::link::Link;
use crate::link::reconcile::{clip_packet_key, clip_trigger_key};
use crate::protocol::command::{
    clip_op_payload, clip_packet_trigger_payload, clip_set_payload, clip_trigger_payload,
    output_payload,
};
use crate::protocol::opcode::{
    CLIP_COND_ANY_CLASS, CLIP_COND_ANY_ID, CLIP_OP_CLEAR, CLIP_OP_FINALIZE, CLIP_OP_PAUSE,
    CLIP_OP_RESTART, CLIP_OP_RESUME, CLIP_OP_START, CLIP_OP_STOP, CLIP_OP_TOGGLE,
    CLIP_SET_AUTOLOCK, CLIP_SET_LOOP, CLIP_SET_RETAIN, CLIP_SET_RIDE, CLIP_TRIG_F_PRESENT,
    LOCK_DIR_BOTH, MAX_PAYLOAD, PKT_MATCH_MAX, Q_CLIP, Q_CLIP_TRIGGERS,
};
use crate::protocol::opcode::{
    CLIP_F_EDGES, CLIP_F_MOVES, CLIP_F_OUTPUTS, CLIP_F_PAN, CLIP_F_RAW, CLIP_F_WHEEL, CLIP_F_XFER,
    CLIP_F_XY, CLIP_TAG_GAP,
};
use crate::protocol::{FrameType, Resp, parse_resp};
use crate::types::clip::ClipEntry;
use crate::types::lock::blanket_scope;
use crate::types::{
    Blanket, CLIP_EDGES_MAX, CLIP_ENTRY_MAX, CLIP_MOVES_MAX, CLIP_OUTPUTS_MAX, CLIP_RAW_MAX,
    ClipBuilder, ClipFrame, ClipPacketTrigger, ClipSettings, ClipSource, ClipStatus, ClipTrigger,
    Direction, Edge, TrafficClass,
};

use super::Device;

fn refuse_trigger<T>(reason: &'static str) -> Result<T> {
    Err(Error::ClipTrigger { reason })
}

fn validate_trigger_key(on: ClipSource, edge: Edge) -> Result<()> {
    match on {
        // 0xFFFF is any usage of the class.
        ClipSource::Usage(u) if u.id == CLIP_COND_ANY_ID => Ok(()),
        ClipSource::Usage(u) => validate_table_usage(u),
        ClipSource::Axis(_) if edge != Edge::Press => {
            refuse_trigger("on a mouse axis takes Edge::Press alone")
        }
        _ if edge == Edge::Both => refuse_trigger("takes Edge::Both on a usage alone"),
        _ => Ok(()),
    }
}

fn validate_trigger_level(on: ClipSource, level: i32) -> Result<()> {
    match (on.has_level(), level) {
        (true, 0) => refuse_trigger("on a number needs a level, whose sign is the side it's on"),
        (false, 1..) | (false, ..=-1) => refuse_trigger("on a usage or a bus event takes no level"),
        _ => Ok(()),
    }
}

// What the box requires to hold a trigger. Recording one it refuses would keep the link open for a trigger
// the box lacks.
fn validate_trigger(t: &ClipTrigger) -> Result<()> {
    validate_trigger_key(t.on, t.edge)?;
    validate_trigger_level(t.on, t.level)?;
    if t.consume && matches!(t.on, ClipSource::Bus(_)) {
        return refuse_trigger("can't hide a bus event");
    }
    if t.once_per_run && !matches!(t.on, ClipSource::Axis(_)) {
        return refuse_trigger("takes once_per_run on a mouse axis alone");
    }
    Ok(())
}

// Fields follow the tag in the order below, not the flags' bit order.
fn encode_frame(f: &ClipFrame, out: &mut Vec<u8>) -> Result<()> {
    for (what, count, limit) in [
        ("edges", f.edges.len(), CLIP_EDGES_MAX),
        ("raw reports", f.raw.len(), CLIP_RAW_MAX),
        ("moves", f.moves.len(), CLIP_MOVES_MAX),
        ("outputs", f.outputs.len(), CLIP_OUTPUTS_MAX),
    ] {
        if count > limit {
            return Err(Error::ClipFrameCount { what, count, limit });
        }
    }
    for &(usage, _) in &f.edges {
        validate_inject(usage)?;
    }
    let mut outputs = Vec::new();
    for &(target, value) in &f.outputs {
        target.check()?;
        let data = value.map(|v| target.data(v)).transpose()?;
        let (class, id) = target.class_id();
        outputs.extend(output_payload(class, id, data.as_deref()));
    }
    for item in &f.raw {
        validate_raw_direction(item.direction)?;
    }
    for item in &f.transfers {
        validate_transfer_data(item.setup, &item.out)?;
    }
    let len = f.byte_len();
    if len > CLIP_ENTRY_MAX {
        return Err(Error::ClipFrameTooLong { len });
    }
    let mut flags = 0u8;
    if f.dx != 0 || f.dy != 0 {
        flags |= CLIP_F_XY;
    }
    if f.wheel != 0 {
        flags |= CLIP_F_WHEEL;
    }
    if f.pan != 0 {
        flags |= CLIP_F_PAN;
    }
    if !f.edges.is_empty() {
        flags |= CLIP_F_EDGES;
    }
    if !f.raw.is_empty() {
        flags |= CLIP_F_RAW;
    }
    if !f.transfers.is_empty() {
        flags |= CLIP_F_XFER;
    }
    if !f.moves.is_empty() {
        flags |= CLIP_F_MOVES;
    }
    if !f.outputs.is_empty() {
        flags |= CLIP_F_OUTPUTS;
    }
    if flags == 0 {
        flags = CLIP_F_XY; // an empty content tick would collide with the gap tag: emit a zero XY tick
    }
    out.push(flags);
    if flags & CLIP_F_XY != 0 {
        out.extend_from_slice(&f.dx.to_le_bytes());
        out.extend_from_slice(&f.dy.to_le_bytes());
    }
    if flags & CLIP_F_WHEEL != 0 {
        out.extend_from_slice(&f.wheel.to_le_bytes());
    }
    if flags & CLIP_F_PAN != 0 {
        out.extend_from_slice(&f.pan.to_le_bytes());
    }
    if flags & CLIP_F_EDGES != 0 {
        out.push(f.edges.len() as u8);
        for &(usage, action) in &f.edges {
            let (class, id) = usage.class_id();
            out.push(class);
            out.extend_from_slice(&id.to_le_bytes());
            out.push(action.as_u8());
        }
    }
    if flags & CLIP_F_RAW != 0 {
        out.push(f.raw.len() as u8);
        for item in &f.raw {
            out.push(item.ep & 0x0f);
            out.push(item.direction.as_u8());
            out.extend_from_slice(&(item.bytes.len() as u16).to_le_bytes());
            out.extend_from_slice(&item.bytes);
        }
    }
    if flags & CLIP_F_XFER != 0 {
        // A frame that fits CLIP_ENTRY_MAX holds at most 56 transfers, so the count fits its byte.
        out.push(f.transfers.len() as u8);
        for item in &f.transfers {
            out.push(item.ep);
            out.extend_from_slice(&item.setup.to_bytes());
            out.extend_from_slice(&item.out);
        }
    }
    if flags & CLIP_F_MOVES != 0 {
        out.push(f.moves.len() as u8);
        for motion in &f.moves {
            out.extend(motion.fields());
        }
    }
    if flags & CLIP_F_OUTPUTS != 0 {
        out.push(f.outputs.len() as u8);
        out.extend(outputs);
    }
    Ok(())
}

// Pieces of at most `limit` bytes ending on entry boundaries, so no entry spans two `CLIP_APPEND`
// frames. Every entry is validated before any piece is returned.
pub(crate) fn encode_chunks(clip: &ClipBuilder, limit: usize) -> Result<Vec<Vec<u8>>> {
    let mut out: Vec<Vec<u8>> = Vec::new();
    let mut cur: Vec<u8> = Vec::new();
    let mut entry: Vec<u8> = Vec::new();
    for e in &clip.entries {
        entry.clear();
        match e {
            ClipEntry::Gap(n) => {
                entry.push(CLIP_TAG_GAP);
                entry.extend_from_slice(&n.to_le_bytes());
            }
            ClipEntry::Frame(f) => encode_frame(f, &mut entry)?,
        }
        if !cur.is_empty() && cur.len() + entry.len() > limit {
            out.push(std::mem::take(&mut cur));
        }
        cur.extend_from_slice(&entry);
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    Ok(out)
}

// `CLIP_TRIGGER` adding or overwriting `t`.
pub(crate) fn bind_payload(t: &ClipTrigger) -> Vec<u8> {
    let (class, id) = t.on.class_id();
    clip_trigger_payload(
        class,
        id,
        t.edge.as_u8(),
        t.action.as_u8(),
        CLIP_TRIG_F_PRESENT | t.flags(),
        t.on.has_level().then_some(t.level),
    )
}

// `CLIP_TRIGGER` adding or overwriting the packet trigger `t`.
pub(crate) fn bind_packet_payload(t: &ClipPacketTrigger) -> Vec<u8> {
    clip_packet_trigger_payload(
        t.class.as_u8(),
        t.id,
        t.direction.as_u8(),
        t.action.as_u8(),
        CLIP_TRIG_F_PRESENT | t.flags(),
        t.selector_len,
        &t.match_bytes,
        &t.mask,
    )
}

// Checks the key as the box does on a bind and a removal (clip_ptrig_set in clip_ptrig.h).
pub(crate) fn validate_packet_key(t: &ClipPacketTrigger) -> Result<()> {
    let refuse = |reason| Err(Error::ClipPacketTrigger { reason });
    if !ClipPacketTrigger::is_surface(t.class) {
        return refuse(
            "names a surface packets cross: HidIn, HidOut, VendorInterrupt, VendorBulk, Control or Emit",
        );
    }
    if t.direction.is_relative() {
        return Err(Error::RelativeDirection {
            direction: t.direction,
            what: "clip packet trigger",
            takes: "Both, Positive or Negative",
        });
    }
    if t.match_bytes.len() != t.mask.len() {
        return refuse("takes a match and a mask of one length");
    }
    if t.match_bytes.len() > PKT_MATCH_MAX {
        return refuse("compares at most 16 match bytes");
    }
    if t.direction != Direction::Both && !ClipPacketTrigger::class_carries(t.class, t.direction) {
        return refuse(
            "names a direction its class never carries: HidIn and Emit flow IN, HidOut flows OUT",
        );
    }
    if t.match_bytes.iter().zip(&t.mask).any(|(m, k)| m & !k != 0) {
        return refuse(
            "has a match bit outside its mask, which no packet can equal: a packet byte is masked before it is compared",
        );
    }
    Ok(())
}

// What the box requires to hold a packet trigger. Recording one the box refuses would keep the link
// open for a trigger the box lacks.
pub(crate) fn validate_packet_trigger(t: &ClipPacketTrigger) -> Result<()> {
    let refuse = |reason| Err(Error::ClipPacketTrigger { reason });
    validate_packet_key(t)?;
    if t.consume && t.class == TrafficClass::Control {
        return refuse(
            "takes consume on a report or vendor class; a Control transfer always runs to completion",
        );
    }
    if !t.once_per_run {
        return if t.selector_len == 0 {
            Ok(())
        } else {
            refuse("has a selector length only with once_per_run")
        };
    }
    let one_stream = t.class != TrafficClass::Control
        && t.id != ClipPacketTrigger::ANY_ID
        && t.direction != Direction::Both;
    if !one_stream {
        return refuse(
            "needs one stream for once_per_run to have a run over: a report class, a concrete id, and IN or OUT",
        );
    }
    if t.selector_len as usize >= t.match_bytes.len() {
        return refuse(
            "needs match bytes past its selector: they are the condition the run is over",
        );
    }
    if t.mask[t.selector_len as usize..].iter().all(|&k| k == 0) {
        return refuse(
            "needs a masked bit past its selector: a condition every packet of the stream meets is a run that never ends",
        );
    }
    Ok(())
}

impl Device {
    /// Handle to buffered-clip playback (§3.11): preload per-frame input into a ring the box drains
    /// one entry per native frame.
    pub fn clip(&self) -> ClipHandle {
        ClipHandle {
            link: self.link.clone(),
            seq: Arc::new(AtomicU8::new(0)),
        }
    }

    /// `QUERY(CLIP_TRIGGERS)`: the triggers on controls and bus events the box holds, in the order they were
    /// bound (§4.20). The box runs those one report fires in that order.
    pub fn query_clip_triggers(&self) -> Result<Vec<ClipTrigger>> {
        let payload = self.link.query(Q_CLIP_TRIGGERS)?;
        match parse_resp(&payload) {
            Some(Resp::ClipTriggers(t)) => Ok(t),
            _ => Err(Error::NoReply),
        }
    }
}

/// Handle to one box's buffered-clip playback, from [`Device::clip`]. Clones share the
/// append-sequence counter.
///
/// A trigger runs a clip verb on the box, with no host round trip. There are two kinds: one on a control or
/// a bus event ([`bind`](Self::bind)), read back with
/// [`query_clip_triggers`](Device::query_clip_triggers), and one on a packet crossing a traffic surface
/// ([`bind_packet`](Self::bind_packet)), read back with [`query_config`](Self::query_config).
/// [`clear_triggers`](Self::clear_triggers) removes both.
///
/// The keepalive keeps a loaded clip, a non-default setting and a bound trigger past the box's
/// silence window. A reconnect re-sends none of these; it keeps what the box still holds, less what an
/// unbind or clear that failed to send let go. After a link outage longer than that window the box holds
/// nothing, so reload the clip and its config. A device-chip restart or a session release counted in
/// [`Stats::session`](crate::Stats::session) can empty the ring (turning the opt-in off keeps the clip).
/// The crate then re-sends the settings and triggers, and [`lost`](Self::lost) says to reload the clip.
#[derive(Clone, Debug)]
pub struct ClipHandle {
    link: Link,
    seq: Arc<AtomicU8>,
}

impl ClipHandle {
    #[cfg_attr(not(feature = "async"), allow(dead_code))]
    pub(crate) fn link(&self) -> &Link {
        &self.link
    }

    /// Append the builder's entries to the ring, in whole-entry frames each stamped with the next
    /// append-sequence number. Fire-and-forget.
    ///
    /// Every entry is checked before the first frame is sent, so a refusal sends nothing. Refused:
    /// a [`ClipFrame`](crate::ClipFrame) over its edge, raw-report, move or output count, or encoding
    /// to more than [`CLIP_ENTRY_MAX`](crate::CLIP_ENTRY_MAX); an edge or output that
    /// [`inject`](Device::inject) or [`output`](Device::output) would refuse; a raw report neither IN nor
    /// OUT; a transfer whose data doesn't match its setup packet.
    pub fn append(&self, clip: &ClipBuilder) -> Result<()> {
        let chunks = encode_chunks(clip, MAX_PAYLOAD)?;
        let guard = self.link.state_guard();
        for chunk in chunks {
            let seq = self.seq.fetch_add(1, Ordering::Relaxed);
            guard.set_with_seq(seq, FrameType::ClipAppend, &chunk)?;
            self.link.desired().lock().clip_loaded(true);
        }
        Ok(())
    }

    fn ctrl(&self, op: u8) -> Result<()> {
        self.link.send(FrameType::ClipCtrl, &clip_op_payload(op))
    }

    // Recorded once the frame is sent, under the guard a reconnect holds while reading the clip
    // back, so a set and a read-back never interleave. A value back at its default, an unbind or a
    // clear is recorded whether it's sent or not.
    fn set(&self, id: u8, value: u8) -> Result<()> {
        let guard = self.link.state_guard();
        let payload = clip_set_payload(id, value);
        if value == 0 {
            self.link.desired().lock().clip_setting(id, value);
            return guard.let_go(FrameType::ClipSet, &payload);
        }
        guard.set(FrameType::ClipSet, &payload)?;
        self.link.desired().lock().clip_setting(id, value);
        Ok(())
    }

    // --- Scalar settings (`CLIP_SET`). Set `retain` before the first `append`. ---

    /// Auto-lock these native input groups while the clip plays (clip-owned, released on stop). The
    /// box reads the scope as playback starts. Fire-and-forget. [`Blanket::PadMotors`] gives
    /// [`Error::AutolockBlanket`](crate::Error::AutolockBlanket): motors aren't input.
    pub fn set_autolock(&self, scope: &[Blanket]) -> Result<()> {
        if let Some(&what) = scope.iter().find(|&&b| blanket_scope(&[b]) == 0) {
            return Err(Error::AutolockBlanket { what });
        }
        self.set(CLIP_SET_AUTOLOCK, blanket_scope(scope))
    }

    /// Loop playback at the clip end (retained mode only). Fire-and-forget.
    pub fn set_loop(&self, on: bool) -> Result<()> {
        self.set(CLIP_SET_LOOP, on as u8)
    }

    /// Retain the loaded clip so it can rewind and replay (`false` = streaming, the default). Set
    /// before the first [`append`](Self::append). Fire-and-forget.
    pub fn set_retain(&self, on: bool) -> Result<()> {
        self.set(CLIP_SET_RETAIN, on as u8)
    }

    /// Make clip motion ride native reports (`false` = emitted at once, the default). Fire-and-forget.
    pub fn set_ride(&self, on: bool) -> Result<()> {
        self.set(CLIP_SET_RIDE, on as u8)
    }

    // --- Trigger set (`CLIP_TRIGGER`): triggers on a control or bus event keyed by `(on, edge, level's
    // sign)`, packet triggers keyed by `(class, id, direction, match, mask)`. ---

    /// Add or overwrite a trigger on a control or a bus event: `trigger`'s edge fires its action on the
    /// box, no host round trip. Fire-and-forget.
    ///
    /// Refused with [`Error::ClipTrigger`](crate::Error::ClipTrigger), as the box would refuse: a number
    /// with no level, or a level on a usage or bus event; [`Edge::Both`] on anything but a usage;
    /// [`Edge::Release`] on a mouse axis; [`consume`](ClipTrigger::consume) on a bus event;
    /// [`once_per_run`](ClipTrigger::once_per_run) on anything but a mouse axis. A usage no device has gives
    /// [`Error::UnknownId`](crate::Error::UnknownId). Past [`CLIP_TRIG_MAX`](crate::CLIP_TRIG_MAX), the box
    /// drops a new one with no reply.
    pub fn bind(&self, trigger: ClipTrigger) -> Result<()> {
        validate_trigger(&trigger)?;
        let guard = self.link.state_guard();
        guard.set(FrameType::ClipTrigger, &bind_payload(&trigger))?;
        self.link.desired().lock().clip_bind(trigger);
        Ok(())
    }

    /// Remove the triggers on `on`'s `edge`, at any level. Fire-and-forget.
    pub fn unbind(&self, on: impl Into<ClipSource>, edge: Edge) -> Result<()> {
        let on = on.into();
        validate_trigger_key(on, edge)?;
        self.send_unbind(on, edge, None)
    }

    /// Remove the trigger on `on`'s `edge` at a level of `level`'s sign, and leave the one on the other
    /// side of 0. Fire-and-forget.
    pub fn unbind_past(&self, on: impl Into<ClipSource>, edge: Edge, level: i32) -> Result<()> {
        let on = on.into();
        validate_trigger_key(on, edge)?;
        validate_trigger_level(on, level)?;
        self.send_unbind(on, edge, on.has_level().then_some(level))
    }

    fn send_unbind(&self, on: ClipSource, edge: Edge, level: Option<i32>) -> Result<()> {
        let (class, id) = on.class_id();
        let guard = self.link.state_guard();
        self.link
            .desired()
            .lock()
            .clip_unbind(clip_trigger_key(on, edge, level.unwrap_or(0)));
        guard.let_go(
            FrameType::ClipTrigger,
            &clip_trigger_payload(class, id, edge.as_u8(), 0, 0, level),
        )
    }

    /// Add or overwrite a packet trigger: a matching packet fires its action on the box's next tick,
    /// no host round trip. Fire-and-forget.
    ///
    /// Refused here, before anything is sent, with
    /// [`Error::ClipPacketTrigger`](crate::Error::ClipPacketTrigger), as the box would refuse:
    ///
    /// - a class that is [`Bus`](TrafficClass::Bus) or [`ClipTransfer`](TrafficClass::ClipTransfer);
    /// - a match longer than [`PKT_MATCH_MAX`](crate::PKT_MATCH_MAX) bytes, or not the length of
    ///   its mask;
    /// - a direction the class never carries: [`OUT`](Direction::OUT) on
    ///   [`HidIn`](TrafficClass::HidIn) or [`Emit`](TrafficClass::Emit), [`IN`](Direction::IN) on
    ///   [`HidOut`](TrafficClass::HidOut);
    /// - a match bit outside its mask, which no packet can equal;
    /// - [`consume`](ClipPacketTrigger::consume) on [`Control`](TrafficClass::Control);
    /// - a selector length without [`once_per_run`](ClipPacketTrigger::once_per_run);
    /// - `once_per_run` without one stream (a report class, a concrete id, and `IN` or `OUT`),
    ///   without match bytes past its selector, or with no masked bit in them.
    ///
    /// A bearing-relative direction gives
    /// [`Error::RelativeDirection`](crate::Error::RelativeDirection). Match and mask are sent as
    /// given, so the key named here is the key the box holds.
    ///
    /// The box makes three checks this call cannot: a consuming trigger needs
    /// [`allow_imperfect_clones(true)`](crate::Device::allow_imperfect_clones), the set holds at
    /// most [`CLIP_PKT_TRIG_MAX`](crate::CLIP_PKT_TRIG_MAX) triggers, and their match bytes share a
    /// [`CLIP_PKT_MATCH_POOL`](crate::CLIP_PKT_MATCH_POOL) pool. A refused bind leaves the set as
    /// it was: a new key is not held, and a held key keeps its trigger, action and flags. To
    /// confirm a bind, compare what [`query_config`](Self::query_config) reads back with what was
    /// bound.
    ///
    /// The crate records a bind once its frame is sent, whether the box holds it or not, and the
    /// keepalive runs for what the crate records. A refused bind stays recorded until
    /// [`unbind_packet`](Self::unbind_packet), [`clear_triggers`](Self::clear_triggers), or a
    /// reconnect that adopts what the box holds.
    pub fn bind_packet(&self, trigger: &ClipPacketTrigger) -> Result<()> {
        validate_packet_trigger(trigger)?;
        let guard = self.link.state_guard();
        guard.set(FrameType::ClipTrigger, &bind_packet_payload(trigger))?;
        self.link.desired().lock().clip_packet_bind(trigger);
        Ok(())
    }

    /// Remove the packet trigger keyed by `trigger`'s `(class, id, direction, match_bytes, mask)`;
    /// other fields are ignored. A key the box cannot hold is refused as
    /// [`bind_packet`](Self::bind_packet) refuses it: class, lengths, direction, and a match bit
    /// outside the mask. Fire-and-forget.
    pub fn unbind_packet(&self, trigger: &ClipPacketTrigger) -> Result<()> {
        validate_packet_key(trigger)?;
        let guard = self.link.state_guard();
        self.link
            .desired()
            .lock()
            .clip_packet_unbind(&clip_packet_key(trigger));
        guard.let_go(
            FrameType::ClipTrigger,
            &clip_packet_trigger_payload(
                trigger.class.as_u8(),
                trigger.id,
                trigger.direction.as_u8(),
                0,
                0,
                0,
                &trigger.match_bytes,
                &trigger.mask,
            ),
        )
    }

    /// Remove every trigger of both kinds. Fire-and-forget.
    pub fn clear_triggers(&self) -> Result<()> {
        let guard = self.link.state_guard();
        self.link.desired().lock().clip_triggers_clear();
        guard.let_go(
            FrameType::ClipTrigger,
            &clip_trigger_payload(
                CLIP_COND_ANY_CLASS,
                CLIP_COND_ANY_ID,
                LOCK_DIR_BOTH,
                0,
                0,
                None,
            ),
        )
    }

    // --- Engine verbs (`CLIP_CTRL`). ---

    /// Rewind and play (resume from a pause). Fire-and-forget.
    pub fn start(&self) -> Result<()> {
        self.ctrl(CLIP_OP_START)
    }

    /// Stop, flush a streaming clip (rewind a retained one) and release the clip auto-lock. Each control
    /// the clip changed goes back to what the [`Device`] last asked for, as it does when a clip ends.
    /// Fire-and-forget.
    pub fn stop(&self) -> Result<()> {
        self.ctrl(CLIP_OP_STOP)
    }

    /// Halt mid-clip, retaining the cursor and any held input. Fire-and-forget.
    pub fn pause(&self) -> Result<()> {
        self.ctrl(CLIP_OP_PAUSE)
    }

    /// Continue from the paused cursor. Fire-and-forget.
    pub fn resume(&self) -> Result<()> {
        self.ctrl(CLIP_OP_RESUME)
    }

    /// Force a rewind and play, even mid-playback. Fire-and-forget.
    pub fn restart(&self) -> Result<()> {
        self.ctrl(CLIP_OP_RESTART)
    }

    /// Toggle: play if idle/paused, stop if playing. Fire-and-forget.
    pub fn toggle(&self) -> Result<()> {
        self.ctrl(CLIP_OP_TOGGLE)
    }

    /// Discard the loaded clip, free the ring, and clear a fault. Fire-and-forget.
    pub fn clear(&self) -> Result<()> {
        let guard = self.link.state_guard();
        self.link.desired().lock().clip_loaded(false);
        guard.let_go(FrameType::ClipCtrl, &clip_op_payload(CLIP_OP_CLEAR))
    }

    /// Finalize a retained clip: fix its end so it can replay and loop. Fire-and-forget.
    pub fn finalize(&self) -> Result<()> {
        self.ctrl(CLIP_OP_FINALIZE)
    }

    /// Whether the box dropped the clip appended since the last [`clear`](Self::clear) (the device
    /// chip restarted, the box released the session, or a reconnect found the clip gone). Goes true
    /// once the box can take a reload; the next `append` or `clear` resets it.
    pub fn lost(&self) -> bool {
        self.link.desired().lock().clip_lost()
    }

    // --- Readback (`QUERY(CLIP)`), two views over the one `RESP(CLIP)` frame. ---

    /// `QUERY(CLIP)`: ring depth, progress and playback counters (§4.15).
    pub fn query_status(&self) -> Result<ClipStatus> {
        let payload = self.link.query(Q_CLIP)?;
        match parse_resp(&payload) {
            Some(Resp::Clip(s)) => Ok(s),
            _ => Err(Error::NoReply),
        }
    }

    /// `QUERY(CLIP)`: clip config (autolock, loop, retain, finalized, packet triggers) (§4.15).
    pub fn query_config(&self) -> Result<ClipSettings> {
        let payload = self.link.query(Q_CLIP)?;
        ClipSettings::from_payload(&payload).ok_or(Error::NoReply)
    }
}
