use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use crate::error::{Error, Result};
use crate::link::Link;
use crate::link::catch::{FilterSet, collapse};
use crate::types::{CatchClass, CatchEvent, CatchFilter, Class, Usage};

use super::Device;
use super::closer::{Close, StreamCloser};
use super::inject::validate_usage;

/// Live stream of [`CatchEvent`]s from the box (`CATCH`, §3.9).
///
/// Unsubscribes when the last clone drops, or at once on [`Self::close`]. [`Device::input_events`]
/// decodes held-usage snapshots into press and release edges.
#[derive(Clone, Debug)]
pub struct EventStream {
    rx: flume::Receiver<CatchEvent>,
    dropped: Arc<AtomicU64>,
    // Shared so a clone keeps the subscription.
    guard: Arc<CatchGuard>,
}

#[derive(Debug)]
struct CatchGuard {
    link: Link,
    id: u64,
    closed: AtomicBool,
}

impl Close for CatchGuard {
    // Unsubscribing drops the stream's sender, which wakes every receiver blocked on it.
    fn close(&self) {
        if !self.closed.swap(true, Ordering::AcqRel) {
            self.link.catch_unsubscribe(self.id);
        }
    }
}

impl Drop for CatchGuard {
    fn drop(&mut self) {
        self.close();
    }
}

impl EventStream {
    pub(crate) fn new(
        rx: flume::Receiver<CatchEvent>,
        dropped: Arc<AtomicU64>,
        link: Link,
        id: u64,
    ) -> EventStream {
        EventStream {
            rx,
            dropped,
            guard: Arc::new(CatchGuard {
                link,
                id,
                closed: AtomicBool::new(false),
            }),
        }
    }

    pub(crate) fn closed(&self) -> bool {
        self.guard.closed.load(Ordering::Acquire)
    }

    /// Block until the next event; `Disconnected` once a reset or a close ends the stream. A dropped
    /// link leaves it open.
    pub fn recv(&self) -> Result<CatchEvent> {
        if self.closed() {
            return Err(Error::Disconnected);
        }
        self.rx.recv().map_err(|_| Error::Disconnected)
    }

    /// Next buffered event, or `None` if none is queued. Never blocks.
    pub fn try_recv(&self) -> Option<CatchEvent> {
        if self.closed() {
            return None;
        }
        self.rx.try_recv().ok()
    }

    /// Block up to `timeout` for the next event; `None` on timeout or a closed channel.
    ///
    /// A closed stream returns at once, so a poll loop that ignores [`Self::is_connected`] spins.
    pub fn recv_timeout(&self, timeout: Duration) -> Option<CatchEvent> {
        if self.closed() {
            return None;
        }
        self.rx.recv_timeout(timeout).ok()
    }

    /// Blocking iterator, ending when a reset or a close ends the stream.
    pub fn iter(&self) -> impl Iterator<Item = CatchEvent> + '_ {
        std::iter::from_fn(|| self.recv().ok())
    }

    /// Drain buffered events without blocking.
    pub fn try_iter(&self) -> impl Iterator<Item = CatchEvent> + '_ {
        std::iter::from_fn(|| self.try_recv())
    }

    /// Await the next event; runs under any executor.
    #[cfg(feature = "async")]
    pub async fn recv_async(&self) -> Result<CatchEvent> {
        if self.closed() {
            return Err(Error::Disconnected);
        }
        self.rx.recv_async().await.map_err(|_| Error::Disconnected)
    }

    /// As a [`Stream`](futures_core::Stream), for `.next().await` and the combinators.
    #[cfg(feature = "async")]
    pub fn stream(&self) -> impl futures_core::Stream<Item = CatchEvent> + '_ {
        ClosingStream {
            inner: self.rx.stream(),
            closed: &self.guard.closed,
        }
    }

    /// End the subscription for this stream and every clone of it. Every blocked receive returns at
    /// once, as does every later one; events still queued are dropped.
    ///
    /// For a thread that holds no handle to the stream, see [`Self::closer`].
    pub fn close(&self) {
        self.guard.close();
    }

    /// A handle that closes this stream from any thread.
    pub fn closer(&self) -> StreamCloser {
        let guard: Arc<dyn Close> = self.guard.clone();
        StreamCloser(Arc::downgrade(&guard))
    }

    /// Events dropped because the consumer fell behind (host-side back-pressure).
    pub fn dropped(&self) -> u64 {
        self.dropped.load(Ordering::Relaxed)
    }

    /// Whether this stream is still open, a dropped link included.
    ///
    /// Separates the two meanings of `None` from [`Self::recv_timeout`] and [`Self::try_recv`]:
    /// "nothing yet" (wait longer) and "nothing ever again" (stop).
    pub fn is_connected(&self) -> bool {
        !self.closed() && !self.rx.is_disconnected()
    }
}

// The channel's stream, ending as soon as the stream is closed rather than after what is queued.
#[cfg(feature = "async")]
struct ClosingStream<'a> {
    inner: flume::r#async::RecvStream<'a, CatchEvent>,
    closed: &'a AtomicBool,
}

#[cfg(feature = "async")]
impl futures_core::Stream for ClosingStream<'_> {
    type Item = CatchEvent;

    fn poll_next(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Option<CatchEvent>> {
        if self.closed.load(Ordering::Acquire) {
            return std::task::Poll::Ready(None);
        }
        std::pin::Pin::new(&mut self.inner).poll_next(cx)
    }
}

impl Iterator for EventStream {
    type Item = CatchEvent;

    fn next(&mut self) -> Option<CatchEvent> {
        self.recv().ok()
    }
}

impl<'a> IntoIterator for &'a EventStream {
    type Item = CatchEvent;
    type IntoIter = Box<dyn Iterator<Item = CatchEvent> + 'a>;

    fn into_iter(self) -> Self::IntoIter {
        Box::new(self.iter())
    }
}

// Checks a subscription and collapses it to one entry per box table slot.
pub(crate) fn prepare(filters: impl IntoIterator<Item = CatchFilter>) -> Result<FilterSet> {
    let wanted: Vec<CatchFilter> = filters.into_iter().collect();
    // An empty subscription never yields, which reads as a dead box.
    if wanted.is_empty() {
        return Err(Error::EmptySubscription);
    }
    // WITH/AGAINST only resolve when a report is weighed, against the bearing at that moment.
    if let Some(f) = wanted.iter().find(|f| f.direction().is_relative()) {
        return Err(Error::RelativeDirection {
            direction: f.direction(),
            what: "catch subscription",
            takes: "Both, Positive or Negative",
        });
    }
    if let Some(f) = wanted.iter().find(|f| !f.capture_is_meaningful()) {
        return Err(Error::CaptureNotApplicable {
            class: f.class().expect("a meaningless capture names a class"),
        });
    }
    for f in &wanted {
        let class = match f.class() {
            Some(CatchClass::PadButton) => Class::PadButton,
            Some(CatchClass::PadTouch) => Class::PadTouch,
            Some(CatchClass::KeyLight) => Class::KeyLight,
            _ => continue,
        };
        if let Some(id) = f.id() {
            validate_usage(Usage::new(class, id))?;
        }
    }
    // 0xFFFF is the every-id sentinel: an exact subscription to it would be sent as the class
    // blanket, a much wider stream than asked for, with no error.
    let id = crate::protocol::opcode::CATCH_ID_ANY;
    if let Some(f) = wanted.iter().find(|f| f.id() == Some(id)) {
        return Err(Error::ReservedId {
            class: f.class().expect("an exact id names a class"),
            id,
        });
    }
    Ok(collapse(wanted))
}

impl Device {
    /// Subscribe to the catch stream for `filters` (`CATCH`, §3.9).
    ///
    /// Overlapping subscriptions from different callers collapse into the box's one table; each
    /// consumer still receives only what it asked for.
    ///
    /// ```no_run
    /// # use medius::{Capture, CatchFilter, Device, TrafficClass};
    /// # fn f(dev: &Device) -> medius::Result<()> {
    /// let events = dev.catch_events([
    ///     CatchFilter::everything().with_capture(Capture::First(16)),
    ///     CatchFilter::traffic(TrafficClass::VendorBulk, 3),
    /// ])?;
    /// # Ok(()) }
    /// ```
    ///
    /// # Errors
    ///
    /// [`Error::EmptySubscription`] for no filters, [`Error::CaptureNotApplicable`] for a
    /// [`Capture`](crate::Capture) on an input class, [`Error::RelativeDirection`] for a filter
    /// addressed [`With`](crate::Direction::With) or [`Against`](crate::Direction::Against),
    /// [`Error::UnknownId`] for a controller button, finger or keyboard light with an id its class lacks, and
    /// [`Error::CatchTableFull`] when the union with every other subscription in this process
    /// exceeds the box's table.
    pub fn catch_events(
        &self,
        filters: impl IntoIterator<Item = CatchFilter>,
    ) -> Result<EventStream> {
        let (id, rx, dropped) = self.link.catch_subscribe(prepare(filters)?)?;
        Ok(EventStream::new(rx, dropped, self.link.clone(), id))
    }
}
