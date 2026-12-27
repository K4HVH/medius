use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use parking_lot::Mutex;

use crate::protocol::command::query_payload;
use crate::protocol::opcode::{Q_CAPS, Q_CLIP, Q_DEVICE_INFO, Q_STATS};
use crate::protocol::{FrameType, MIN_PROTO_VER, PROTO_VER, Resp, parse_resp};
use crate::types::{ClipStatus, Stats};

use super::correlation::{self, Unread};
use super::keepalive::KeepaliveCtx;
use super::reconnect::reapply_locked;
use super::slot::TransportSlot;
use super::write_frame;

// How often a recovery checks whether the clone is up: often at first, then slowly for a box with
// no device to clone.
const CLONE_POLL: Duration = Duration::from_millis(50);
const CLONE_POLL_SLOW: Duration = Duration::from_millis(500);
const CLONE_POLL_CLOSE: Duration = Duration::from_secs(5);
const QUERY_TIMEOUT: Duration = Duration::from_millis(250);
const QUERY_SLICE: Duration = Duration::from_millis(20);
// After a command that can re-present the clone, the keepalive checks every slice for this long.
const REPRESENT_WATCH: Duration = Duration::from_secs(5);

/// Cause of the recovery.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Cause {
    /// The device chip booted.
    Restart,
    /// The box released the session without a boot: a re-clone, a detach, the inter-chip link
    /// dropping, a reset or a silence.
    Released,
}

/// Outcome of one recovery step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Outcome {
    Done,
    /// No clone yet, or no link: check again later.
    Wait,
    /// A hello came after the clone replied: another boot to recover from.
    Again,
}

/// A recovery the keepalive owes, and when it next checks whether the clone is up.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Pending {
    pub(crate) cause: Cause,
    since: Instant,
    pub(crate) next: Instant,
}

impl Pending {
    pub(crate) fn new(cause: Cause, now: Instant) -> Pending {
        Pending {
            cause,
            since: now,
            next: now,
        }
    }

    pub(crate) fn wait(&mut self, now: Instant) {
        let gap = if now - self.since < CLONE_POLL_CLOSE {
            CLONE_POLL
        } else {
            CLONE_POLL_SLOW
        };
        self.next = now + gap;
    }
}

/// The queries sent ahead of the first command to set anything. A release of what it sets moves the
/// session count from theirs, and a box with no clone up drops the command.
pub(crate) struct SessionMark {
    pub(crate) stats: Unread,
    pub(crate) clone: Unread,
}

/// Device-chip hellos seen by the reader, the recovery a hello owes, and the `RESP(STATS)` session
/// counter.
#[derive(Default)]
pub(crate) struct RestartWatch {
    state: Mutex<Watch>,
    for_update: AtomicBool,
    update_only: AtomicU8,
    boots: AtomicU64,
}

#[derive(Default)]
struct Watch {
    // The chip has replied on this link since its last hello, so another hello is a new boot.
    armed: bool,
    // One boot sends two hellos (at boot and on first contact); the second lands while this is set.
    recovering: bool,
    owed: bool,
    hellos: u64,
    // A hello landed while a recovery was running: a boot to count when it ends.
    booted: bool,
    // `RESP(STATS)` session at the last read; it changes each time the box releases host-set state.
    session: Option<u16>,
    // Replaces `session` once its replies are in.
    mark: Option<SessionMark>,
    represent_until: Option<Instant>,
}

impl RestartWatch {
    pub(crate) fn open_for_update(&self) {
        self.for_update.store(true, Ordering::SeqCst);
    }

    pub(crate) fn boots(&self) -> u64 {
        self.boots.load(Ordering::SeqCst)
    }

    pub(crate) fn update_only(&self) -> Option<u8> {
        match self.update_only.load(Ordering::SeqCst) {
            0 => None,
            p => Some(p),
        }
    }

    pub(crate) fn reaches_update_only(&self, proto: u8) -> bool {
        if !self.for_update.load(Ordering::SeqCst) || proto == PROTO_VER || proto < MIN_PROTO_VER {
            return false;
        }
        self.update_only.store(proto, Ordering::SeqCst);
        true
    }

    pub(crate) fn note_reply(&self) {
        self.state.lock().armed = true;
    }

    // An unrequested hello that is a new boot owes a recovery. A box back on another protocol is
    // refused, as on reconnect: every command then fails with `BadProtoVer`.
    pub(crate) fn note_hello(&self, payload: &[u8], transport: &TransportSlot) {
        let proto = match parse_resp(payload) {
            Some(Resp::Version(v)) => v.proto_ver,
            _ => return,
        };
        self.boots.fetch_add(1, Ordering::SeqCst);
        if self.reaches_update_only(proto) {
            return;
        }
        if proto != PROTO_VER {
            trace_event!(
                target: "medius::device",
                tracing::Level::WARN,
                got = proto,
                expected = PROTO_VER,
                "restart: the box came back on another protocol",
            );
            transport.refuse(proto);
            return;
        }
        // Back on this build's protocol, after a refusal: a boot like any other.
        let was_refused = transport.refused().is_some();
        transport.accept();
        let mut w = self.state.lock();
        w.armed |= was_refused;
        if w.recovering {
            w.hellos += 1;
            w.booted = true;
            return;
        }
        if !w.armed {
            return;
        }
        w.armed = false;
        w.recovering = true;
        w.owed = true;
        w.hellos += 1;
        trace_event!(
            target: "medius::device",
            tracing::Level::INFO,
            "device chip restarted",
        );
    }

    // A reconnect found the chip freshly booted.
    pub(crate) fn begin(&self) {
        let mut w = self.state.lock();
        w.recovering = true;
        w.owed = true;
        w.hellos += 1;
    }

    pub(crate) fn take_owed(&self) -> bool {
        let mut w = self.state.lock();
        if w.owed {
            w.recovering = true;
        }
        std::mem::take(&mut w.owed)
    }

    fn hellos(&self) -> u64 {
        self.state.lock().hellos
    }

    // Ends the recovery unless a hello arrived after `seen`, which is another boot.
    fn finish(&self, seen: u64) -> bool {
        let mut w = self.state.lock();
        if w.hellos != seen {
            return false;
        }
        w.recovering = false;
        true
    }

    pub(crate) fn note_session(&self, session: u16) {
        let mut w = self.state.lock();
        w.session = Some(session);
        w.mark = None;
    }

    pub(crate) fn mark_session(&self, mark: SessionMark) {
        self.state.lock().mark = Some(mark);
    }

    fn mark(&self) -> Option<u64> {
        self.state.lock().mark.as_ref().map(|m| m.stats.gen_id)
    }

    fn session_is(&self, session: u16) -> bool {
        let w = self.state.lock();
        w.mark.is_none() && w.session == Some(session)
    }

    // Records `session` and says whether it moved since the mark, or since the last reading, or the mark
    // found no clone. `mark` is the one there when the reading was asked for: the box replies in order, so
    // its replies are in unless they were lost.
    fn session_moved(&self, session: u16, mark: Option<u64>) -> bool {
        let mut w = self.state.lock();
        if w.mark.as_ref().map(|m| m.stats.gen_id) != mark {
            return false;
        }
        let mut dropped = false;
        if let Some(m) = w.mark.take() {
            if let Some(Resp::Stats(s)) = m.stats.reply() {
                w.session = Some(s.session);
            }
            dropped = matches!(m.clone.reply(), Some(Resp::DeviceInfo(d)) if !d.is_cloned());
        }
        let was = w.session.replace(session);
        dropped || was.is_some_and(|was| was != session)
    }

    // A command was sent that may present the clone again.
    pub(crate) fn expect_represent(&self) {
        self.state.lock().represent_until = Some(Instant::now() + REPRESENT_WATCH);
    }

    pub(crate) fn expecting_represent(&self, now: Instant) -> bool {
        self.state.lock().represent_until.is_some_and(|t| now < t)
    }

    // Keeps the close watch open: a release can come in two parts, and the second needs it (turning
    // the opt-in off drops rules at once and re-presents the clone later).
    pub(crate) fn begin_release(&self) {
        self.state.lock().recovering = true;
    }

    fn take_booted(&self) -> bool {
        std::mem::take(&mut self.state.lock().booted)
    }
}

// Whether the box released host-set session state since the counter's last reading, or dropped it for want
// of a clone.
pub(crate) fn session_released(ctx: &KeepaliveCtx) -> bool {
    let mark = ctx.restart.mark();
    let Some(stats) = read_stats(ctx) else {
        return false;
    };
    if !ctx.restart.session_moved(stats.session, mark) {
        return false;
    }
    trace_event!(
        target: "medius::device",
        tracing::Level::INFO,
        session = stats.session,
        "the box released the session",
    );
    true
}

fn read_stats(ctx: &KeepaliveCtx) -> Option<Stats> {
    match query(ctx, Q_STATS).as_deref().and_then(parse_resp) {
        Some(Resp::Stats(s)) => Some(s),
        _ => None,
    }
}

// Declared button count when a clone is up (0 if the clone has no HID interface); `None` if no
// clone is up or the box didn't reply.
fn clone_up(ctx: &KeepaliveCtx) -> Option<u8> {
    match query(ctx, Q_CAPS).as_deref().and_then(parse_resp) {
        Some(Resp::Caps(c)) if c.mouse.n_hid > 0 => Some(c.mouse.n_buttons),
        // A clone with no HID interface reads like no clone; the clone's identity tells them apart.
        Some(Resp::Caps(_)) => match query(ctx, Q_DEVICE_INFO).as_deref().and_then(parse_resp) {
            Some(Resp::DeviceInfo(d)) if d.is_cloned() => Some(0),
            _ => None,
        },
        _ => None,
    }
}

// Notes the clip ring's contents against the last append before the read. A failed read notes
// nothing. A read across a release or boot is left to that recovery, which reports the loss; noting
// it here would clear the ring as if nothing were lost.
pub(crate) fn read_ring(ctx: &KeepaliveCtx) {
    let seen = ctx.desired.lock().clip_ring_gen();
    let hellos = ctx.restart.hellos();
    let Some(status) = query(ctx, Q_CLIP).and_then(|p| ClipStatus::from_payload(&p)) else {
        return;
    };
    let Some(stats) = read_stats(ctx) else {
        return;
    };
    if ctx.restart.hellos() != hellos || !ctx.restart.session_is(stats.session) {
        return;
    }
    ctx.desired.lock().clip_note_ring(seen, &status, false);
}

// Runs on the keepalive thread. Held state is re-sent only once the clone is up: the box drops a
// lock, transform or clip append sent before the clone exists. After a release that left the clone
// standing (the link, a silence, a short detach), the clone is up at once.
pub(crate) fn step(ctx: &KeepaliveCtx, cause: Cause) -> Outcome {
    let Some(buttons) = clone_up(ctx) else {
        return Outcome::Wait;
    };
    // Read after the reply, so every hello the box sent before it is counted.
    let seen = ctx.restart.hellos();
    if buttons > 0 {
        ctx.desired.lock().note_declared_buttons(buttons);
    }
    // Everything released up to this reading is covered by the re-send below.
    let Some(before) = read_stats(ctx).map(|s| s.session) else {
        return Outcome::Wait;
    };
    let sent = {
        let _serial = ctx.catch_lock.lock();
        ctx.events.lock().forget_state();
        reapply_locked(
            &ctx.transport,
            &ctx.write_lock,
            &ctx.seq,
            &ctx.counters,
            &ctx.desired,
            true,
        )
    };
    if sent.is_err() {
        return Outcome::Wait;
    }
    // A release can come in two parts (a detach counts at once and takes the clone down after its
    // grace), and a re-send between them lands on a departing clone. If the clone is still up and
    // nothing was released since, the re-send took and the ring reading describes this release.
    let up = clone_up(ctx).is_some();
    let ring_seen = ctx.desired.lock().clip_ring_gen();
    let ring = query(ctx, Q_CLIP).and_then(|p| ClipStatus::from_payload(&p));
    let settled = up && read_stats(ctx).map(|s| s.session) == Some(before);
    if !settled {
        return Outcome::Wait;
    }
    if let Some(status) = ring {
        ctx.desired.lock().clip_note_ring(ring_seen, &status, true);
    }
    ctx.restart.note_session(before);
    if ctx.restart.take_booted() || cause == Cause::Restart {
        ctx.counters.inc_restarts();
    }
    if ctx.restart.finish(seen) {
        Outcome::Done
    } else {
        Outcome::Again
    }
}

fn query(ctx: &KeepaliveCtx, what: u8) -> Option<Vec<u8>> {
    query_sent(ctx, what).flatten()
}

// The outer `None` means the frame wasn't sent. The wait ends early if the device is dropped.
fn query_sent(ctx: &KeepaliveCtx, what: u8) -> Option<Option<Vec<u8>>> {
    let (seq, gen_id, rx) = correlation::register(&ctx.pending, &ctx.query_gen, &ctx.seq, what);
    let sent = write_frame(
        &ctx.transport,
        &ctx.write_lock,
        &ctx.counters,
        seq,
        FrameType::Query,
        &query_payload(what),
    );
    if sent.is_err() {
        correlation::cancel(&ctx.pending, seq, gen_id);
        return None;
    }
    let deadline = Instant::now() + QUERY_TIMEOUT;
    let reply = loop {
        match rx.recv_timeout(QUERY_SLICE) {
            Ok(reply) => break Some(reply),
            Err(_) if ctx.stop.load(Ordering::SeqCst) || Instant::now() >= deadline => break None,
            Err(_) => {}
        }
    };
    if reply.is_none() {
        correlation::cancel(&ctx.pending, seq, gen_id);
    }
    Some(reply)
}
