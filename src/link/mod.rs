pub(crate) mod catch;
pub(crate) mod correlation;
pub(crate) mod counters;
pub(crate) mod keepalive;
pub(crate) mod logs;
pub(crate) mod reader;
pub(crate) mod reconcile;
pub(crate) mod reconnect;
pub(crate) mod restart;
pub(crate) mod slot;

use std::cell::Cell;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};
use std::thread::JoinHandle;
use std::time::Duration;

use parking_lot::{Mutex, MutexGuard};

use crate::error::{Error, Result};
use crate::protocol::opcode::{Q_DEVICE_INFO, Q_STATS};
use crate::protocol::{FrameType, encode};
use crate::transport::serial::{CTRL_BAUD, LEGACY_CTRL_BAUD};
use crate::transport::{Opener, Transport};
use crate::types::{CountersSnapshot, LogLine};

use catch::CatchReg;
use correlation::PendingEntry;
use counters::Counters;
use reconcile::{DesiredState, send_let_gos};
use reconnect::BoxIdentity;
use restart::{RestartWatch, SessionMark};
use slot::TransportSlot;

/// Default `RESP` wait before [`Error::QueryTimeout`](crate::Error::QueryTimeout).
pub const DEFAULT_QUERY_TIMEOUT: Duration = Duration::from_secs(1);

/// Cap on replies parked for another caller; a window is 16 frames, the rest is slack.
const HELD_UPDATES_MAX: usize = 64;

/// Default keepalive cadence for re-sending a held override.
pub const DEFAULT_KEEPALIVE_CADENCE: Duration = Duration::from_millis(500);

// Outlasts a parked read (the serial I/O timeout), so the reader has dropped a port being released.
const PORT_RELEASE_WAIT: Duration = Duration::from_millis(200);

pub(crate) struct LinkInner {
    transport: Arc<TransportSlot>,
    write_lock: Arc<Mutex<()>>,
    seq: Arc<AtomicU8>,
    query_gen: Arc<AtomicU64>,
    pending: Arc<Mutex<HashMap<u8, PendingEntry>>>,
    #[cfg(all(test, feature = "mock"))]
    updates_tx: flume::Sender<Vec<u8>>,
    logs_rx: flume::Receiver<LogLine>,
    updates_rx: flume::Receiver<Vec<u8>>,
    held_updates: Arc<Mutex<Vec<Vec<u8>>>>,
    desired: Arc<Mutex<DesiredState>>,
    events: Arc<Mutex<CatchReg>>,
    catch_gen: Arc<AtomicU64>,
    // Serialises each change to `desired` and its send against re-asserts, so the box never ends up
    // holding what the host dropped.
    catch_lock: Arc<Mutex<()>>,
    counters: Arc<Counters>,
    stop: Arc<AtomicBool>,
    reconnect_lock: Arc<Mutex<()>>,
    // CH343 serial + device-chip MAC, set after the handshake, so a reconnect never adopts a
    // different box that happens to be present.
    identity: Arc<Mutex<Option<BoxIdentity>>>,
    restart: Arc<RestartWatch>,
    rates: Mutex<Option<(Opener, u32)>>,
    activated: Mutex<Option<(u64, std::time::Instant)>>,
    query_timeout: Duration,
    reader: Option<JoinHandle<()>>,
    keepalive: Option<JoinHandle<()>>,
}

impl std::fmt::Debug for LinkInner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LinkInner")
            .field("transport", &self.transport)
            .field("seq", &self.seq.load(Ordering::Relaxed))
            .field("pending", &self.pending.lock().len())
            .field("counters", &self.counters.snapshot())
            .field("stopped", &self.stop.load(Ordering::Relaxed))
            .finish_non_exhaustive()
    }
}

impl Drop for LinkInner {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        self.transport.current().wake_read();
        if let Some(h) = self.reader.take() {
            let _ = h.join();
        }
        if let Some(h) = self.keepalive.take() {
            let _ = h.join();
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Link {
    inner: Arc<LinkInner>,
}

impl Link {
    pub(crate) fn from_transport(transport: Arc<dyn Transport>) -> Link {
        Self::from_transport_with_cadence(transport, DEFAULT_KEEPALIVE_CADENCE)
    }

    pub(crate) fn from_transport_with_cadence(
        transport: Arc<dyn Transport>,
        keepalive_cadence: Duration,
    ) -> Link {
        let query_timeout = DEFAULT_QUERY_TIMEOUT;
        let pending: Arc<Mutex<HashMap<u8, PendingEntry>>> = Arc::new(Mutex::new(HashMap::new()));
        let (logs_tx, logs_rx) = flume::bounded(logs::LOGS_CAPACITY);
        // Unbounded: a stalled reader must never drop an acknowledgement. The sender waits for the
        // acknowledgement before its next window.
        let (updates_tx, updates_rx) = flume::unbounded();
        let counters = Arc::new(Counters::default());
        let stop = Arc::new(AtomicBool::new(false));
        let desired = Arc::new(Mutex::new(DesiredState::default()));
        let events = Arc::new(Mutex::new(CatchReg::default()));
        let catch_gen = Arc::new(AtomicU64::new(0));
        let catch_lock = Arc::new(Mutex::new(()));
        let write_lock = Arc::new(Mutex::new(()));
        let seq = Arc::new(AtomicU8::new(0));
        let query_gen = Arc::new(AtomicU64::new(0));
        let transport = Arc::new(TransportSlot::new(transport));
        let reconnect_lock = Arc::new(Mutex::new(()));
        let identity: Arc<Mutex<Option<BoxIdentity>>> = Arc::new(Mutex::new(None));
        let held_updates: Arc<Mutex<Vec<Vec<u8>>>> = Arc::new(Mutex::new(Vec::new()));
        let restart = Arc::new(RestartWatch::default());

        let reader = reader::spawn_reader(
            Arc::clone(&transport),
            Arc::clone(&pending),
            logs_tx.clone(),
            logs_rx.clone(),
            updates_tx.clone(),
            Arc::clone(&events),
            Arc::clone(&counters),
            Arc::clone(&stop),
            Arc::clone(&restart),
            reconnect::ReconnectCtx {
                transport: Arc::clone(&transport),
                write_lock: Arc::clone(&write_lock),
                seq: Arc::clone(&seq),
                counters: Arc::clone(&counters),
                desired: Arc::clone(&desired),
                events: Arc::clone(&events),
                reconnect_lock: Arc::clone(&reconnect_lock),
                identity: Arc::clone(&identity),
                catch_lock: Arc::clone(&catch_lock),
                held_updates: Arc::clone(&held_updates),
                updates_rx: updates_rx.clone(),
                restart: Arc::clone(&restart),
            },
        );

        let keepalive = keepalive::spawn_keepalive(keepalive::KeepaliveCtx {
            transport: Arc::clone(&transport),
            write_lock: Arc::clone(&write_lock),
            seq: Arc::clone(&seq),
            counters: Arc::clone(&counters),
            desired: Arc::clone(&desired),
            events: Arc::clone(&events),
            catch_lock: Arc::clone(&catch_lock),
            stop: Arc::clone(&stop),
            cadence: keepalive_cadence,
            pending: Arc::clone(&pending),
            query_gen: Arc::clone(&query_gen),
            restart: Arc::clone(&restart),
        });

        Link {
            inner: Arc::new(LinkInner {
                transport,
                write_lock,
                seq,
                query_gen,
                pending,
                logs_rx,
                #[cfg(all(test, feature = "mock"))]
                updates_tx,
                updates_rx,
                held_updates: Arc::clone(&held_updates),
                desired,
                events,
                catch_gen,
                catch_lock,
                counters,
                stop,
                reconnect_lock,
                identity,
                restart,
                rates: Mutex::new(None),
                activated: Mutex::new(None),
                query_timeout,
                reader: Some(reader),
                keepalive: Some(keepalive),
            }),
        }
    }

    pub(crate) fn next_seq(&self) -> u8 {
        self.inner.seq.fetch_add(1, Ordering::Relaxed)
    }

    pub(crate) fn send_with_seq(&self, seq: u8, ty: FrameType, payload: &[u8]) -> Result<()> {
        self.send_all(&[(seq, ty, payload)])
    }

    // Sends the frames in one write.
    fn send_all(&self, frames: &[(u8, FrameType, &[u8])]) -> Result<()> {
        if let Some(got) = self.update_only()
            && !frames.iter().all(|&(_, ty, p)| is_update_path(ty, p))
        {
            return Err(Error::BadProtoVer { got });
        }
        write_frames(
            &self.inner.transport,
            &self.inner.write_lock,
            &self.inner.counters,
            frames,
        )
    }

    pub(crate) fn send(&self, ty: FrameType, payload: &[u8]) -> Result<()> {
        let seq = self.next_seq();
        self.send_with_seq(seq, ty, payload)
    }

    pub(crate) fn update_only(&self) -> Option<u8> {
        self.inner.restart.update_only()
    }

    pub(crate) fn swap_transport(&self, transport: Arc<dyn Transport>) {
        self.inner.transport.swap(transport);
    }

    pub(crate) fn release_transport(&self) {
        self.inner
            .transport
            .swap(Arc::new(crate::transport::Disconnected));
        std::thread::sleep(PORT_RELEASE_WAIT);
    }

    pub(crate) fn note_activated(&self) {
        *self.inner.activated.lock() =
            Some((self.inner.restart.boots(), std::time::Instant::now()));
    }

    pub(crate) fn take_activated(&self) -> Option<(u64, std::time::Instant)> {
        self.inner.activated.lock().take()
    }

    pub(crate) fn boots(&self) -> u64 {
        self.inner.restart.boots()
    }

    pub(crate) fn set_rates(&self, opener: Opener, baud: u32) {
        *self.inner.rates.lock() = Some((opener, baud));
    }

    pub(crate) fn switch_rate(&self) -> bool {
        let mut rates = self.inner.rates.lock();
        let Some((opener, baud)) = rates.as_mut() else {
            return false;
        };
        let next = if *baud == CTRL_BAUD {
            LEGACY_CTRL_BAUD
        } else {
            CTRL_BAUD
        };
        self.release_transport();
        match opener(next) {
            Ok(transport) => {
                *baud = next;
                self.inner.transport.swap(transport);
                true
            }
            Err(_) => false,
        }
    }

    pub(crate) fn open_for_update(&self) {
        self.inner.restart.open_for_update();
    }

    pub(crate) fn reaches_update_only(&self, proto: u8) -> bool {
        self.inner.restart.reaches_update_only(proto)
    }

    pub(crate) fn counters(&self) -> CountersSnapshot {
        self.inner.counters.snapshot()
    }

    pub(crate) fn query_timeout_default(&self) -> Duration {
        self.inner.query_timeout
    }

    pub(crate) fn desired(&self) -> &Mutex<DesiredState> {
        &self.inner.desired
    }

    pub(crate) fn restart_watch(&self) -> &RestartWatch {
        &self.inner.restart
    }

    // Taken ahead of a change to `DesiredState` and held across its send, so a re-assert can't leave
    // the box holding what DesiredState dropped. Not reentrant.
    pub(crate) fn state_guard(&self) -> StateGuard<'_> {
        let serial = self.inner.catch_lock.lock();
        StateGuard {
            link: self,
            idle: Cell::new(self.inner.desired.lock().is_idle()),
            _serial: serial,
        }
    }

    pub(crate) fn updates_rx(&self) -> &flume::Receiver<Vec<u8>> {
        &self.inner.updates_rx
    }

    /// Replies taken off the channel for another caller's op; see `Device::recv_update`.
    pub(crate) fn held_updates(&self) -> &Mutex<Vec<Vec<u8>>> {
        &self.inner.held_updates
    }

    // Injects a reply as if from the box, for tests of a reply outliving its caller.
    #[cfg(all(test, feature = "mock"))]
    pub(crate) fn inject_update(&self, payload: Vec<u8>) {
        let _ = self.inner.updates_tx.send(payload);
    }

    pub(crate) fn hold_update(&self, payload: Vec<u8>) {
        let mut held = self.inner.held_updates.lock();
        if held.len() >= HELD_UPDATES_MAX {
            held.remove(0);
        }
        held.push(payload);
    }

    pub(crate) fn logs_rx(&self) -> flume::Receiver<LogLine> {
        self.inner.logs_rx.clone()
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn transport_slot(&self) -> &Arc<TransportSlot> {
        &self.inner.transport
    }

    #[cfg(feature = "async")]
    pub(crate) fn weak(&self) -> std::sync::Weak<LinkInner> {
        Arc::downgrade(&self.inner)
    }
}

// Sends the commands `DesiredState` records.
pub(crate) struct StateGuard<'a> {
    link: &'a Link,
    // Nothing was held when the guard was taken, and nothing has been set under it.
    idle: Cell<bool>,
    _serial: MutexGuard<'a, ()>,
}

impl StateGuard<'_> {
    /// Sends a command that sets something the keepalive holds.
    pub(crate) fn set(&self, ty: FrameType, payload: &[u8]) -> Result<()> {
        self.set_with_seq(self.link.next_seq(), ty, payload)
    }

    pub(crate) fn set_with_seq(&self, seq: u8, ty: FrameType, payload: &[u8]) -> Result<()> {
        self.send_let_gos()?;
        if !self.idle.get() {
            return self.link.send_with_seq(seq, ty, payload);
        }
        // The keepalive reads the box's session count only while something is held, so a release from
        // before this would read as one of what this sets. One write: the queries can't hold the command up.
        let mark = SessionMark {
            stats: self.link.register_unread(Q_STATS),
            clone: self.link.register_unread(Q_DEVICE_INFO),
        };
        let (stats, clone) = (mark.stats.seq, mark.clone.seq);
        self.link.inner.restart.mark_session(mark);
        self.link.send_all(&[
            (stats, FrameType::Query, &[Q_STATS]),
            (clone, FrameType::Query, &[Q_DEVICE_INFO]),
            (seq, ty, payload),
        ])?;
        self.idle.set(false);
        Ok(())
    }

    /// Sends a command that lets something go. One the link can't take goes ahead of the next command,
    /// the next tick or a reconnect's replay.
    pub(crate) fn let_go(&self, ty: FrameType, payload: &[u8]) -> Result<()> {
        self.let_go_all(ty, [payload])
    }

    pub(crate) fn let_go_all<P: AsRef<[u8]>>(
        &self,
        ty: FrameType,
        payloads: impl IntoIterator<Item = P>,
    ) -> Result<()> {
        {
            let mut desired = self.link.inner.desired.lock();
            for payload in payloads {
                desired.let_go(ty, payload.as_ref());
            }
        }
        self.send_let_gos()
    }

    fn send_let_gos(&self) -> Result<()> {
        send_let_gos(&self.link.inner.desired, |ty, payload| {
            self.link.send(ty, payload)
        })
    }
}

fn write_frame(
    transport: &TransportSlot,
    write_lock: &Mutex<()>,
    counters: &Counters,
    seq: u8,
    ty: FrameType,
    payload: &[u8],
) -> Result<()> {
    write_frames(transport, write_lock, counters, &[(seq, ty, payload)])
}

fn write_frames(
    transport: &TransportSlot,
    write_lock: &Mutex<()>,
    counters: &Counters,
    frames: &[(u8, FrameType, &[u8])],
) -> Result<()> {
    if let Some(got) = transport.refused() {
        return Err(crate::Error::BadProtoVer { got });
    }
    let mut bytes = Vec::new();
    for &(seq, ty, payload) in frames {
        bytes.extend(encode(ty, seq, payload)?);
    }
    let current = transport.current();
    {
        let _guard = write_lock.lock();
        current.write_all(&bytes)?;
    }
    for &(_seq, _ty, _payload) in frames {
        counters.inc_tx();
        trace_event!(
            target: "medius::transport",
            tracing::Level::TRACE,
            dir = "tx",
            opcode = u8::from(_ty),
            seq = _seq,
            len = _payload.len(),
        );
    }
    Ok(())
}

fn is_update_path(ty: FrameType, payload: &[u8]) -> bool {
    use crate::protocol::opcode::{Q_FIRMWARE, Q_VERSION};
    ty == FrameType::Update
        || ty == FrameType::Query && matches!(payload.first(), Some(&Q_VERSION) | Some(&Q_FIRMWARE))
}
