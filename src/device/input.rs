use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant};

use parking_lot::Mutex;

use crate::error::{Error, Result};
use crate::types::{CatchEvent, CatchFilter, Class, Direction, Input, InputEvent, Usage};

use super::Device;
use super::catch::EventStream;
use super::closer::StreamCloser;

/// Live stream of decoded [`InputEvent`]s: press and release edges, motion, and a controller's values.
///
/// An [`EventStream`] subscription with held-usage snapshots decoded into edges. What is held when the
/// stream starts gives no press: a receive adds it to [`Self::held`], and its release is an event. A usage
/// that went down or came up while the link was dropped is one event once it's back. The stream can be
/// shared between threads. Receives run one at a time, since one report can decode to several events that
/// must come out in order. [`Self::held`], [`Self::dropped`] and [`Self::is_connected`] never wait
/// for a receive.
#[derive(Debug)]
pub struct InputStream {
    events: EventStream,
    // Held through a whole receive, so two receivers cannot decode reports out of order.
    turn: Mutex<()>,
    // Held only while decoding or reading, so the accessors never wait behind a blocked receive.
    state: Mutex<Decoded>,
}

#[derive(Debug, Default)]
struct Decoded {
    held: HashMap<Class, Vec<Usage>>,
    pending: VecDeque<InputEvent>,
}

impl Decoded {
    fn pump(&mut self, event: CatchEvent) {
        let (ts_us, clock) = (event.ts_us(), event.clock());
        let mut push = |input| {
            self.pending.push_back(InputEvent {
                ts_us,
                clock,
                input,
            })
        };
        match event {
            CatchEvent::Motion(m) if m.axes().next().is_some() => push(Input::Motion {
                dx: m.dx,
                dy: m.dy,
                dz: m.dz,
                pan: m.pan,
            }),
            CatchEvent::Motion(_) => {}
            CatchEvent::PadAxes(p) => push(Input::PadAxes {
                left_x: p.left_x,
                left_y: p.left_y,
                right_x: p.right_x,
                right_y: p.right_y,
                left_trigger: p.left_trigger,
                right_trigger: p.right_trigger,
            }),
            CatchEvent::PadMotion(p) => push(Input::PadMotion {
                gyro_x: p.gyro_x,
                gyro_y: p.gyro_y,
                gyro_z: p.gyro_z,
                accel_x: p.accel_x,
                accel_y: p.accel_y,
                accel_z: p.accel_z,
            }),
            CatchEvent::PadTouch(p) => push(Input::PadTouch {
                finger: p.finger,
                down: p.down,
                at: p.at,
            }),
            CatchEvent::Usages(u) => {
                // Deduplicated: a snapshot listing a usage twice would fire two presses with no
                // release between, and leave `held` a multiset. A usage of another class would be filed
                // under this one and never released.
                let mut now: Vec<Usage> = Vec::with_capacity(u.usages.len());
                for usage in u.usages {
                    if usage.class == u.class && !now.contains(&usage) {
                        now.push(usage);
                    }
                }
                let was = self.held.remove(&u.class);
                // What is held as the stream starts is no press. A state after that corrects the stream.
                let start = was.is_none() && u.direction == Direction::Both;
                let was = was.unwrap_or_default();
                // Releases first: within one report a swap reads as "A came up, B went down".
                for old in was.iter().filter(|o| !now.contains(o)) {
                    push(Input::Release(*old));
                }
                if !start {
                    for fresh in now.iter().filter(|n| !was.contains(n)) {
                        push(Input::Press(*fresh));
                    }
                }
                self.held.insert(u.class, now);
            }
            CatchEvent::Traffic(_) | CatchEvent::PadOutput(_) => {}
        }
    }
}

impl InputStream {
    fn new(events: EventStream) -> InputStream {
        InputStream {
            events,
            turn: Mutex::new(()),
            state: Mutex::new(Decoded::default()),
        }
    }

    fn pop(&self) -> Option<InputEvent> {
        self.state.lock().pending.pop_front()
    }

    fn pump(&self, event: CatchEvent) {
        self.state.lock().pump(event);
    }

    /// Block until the next input event; `Disconnected` once a reset or a close ends the stream. A
    /// dropped link leaves it open.
    pub fn recv(&self) -> Result<InputEvent> {
        let _turn = self.turn.lock();
        loop {
            // Checked under the turn, so a receiver queued behind another gets nothing after a close.
            if self.events.closed() {
                return Err(Error::Disconnected);
            }
            if let Some(e) = self.pop() {
                return Ok(e);
            }
            let event = self.events.recv()?;
            self.pump(event);
        }
    }

    /// Next decoded event, or `None` if nothing is queued or another thread is receiving. Never
    /// blocks.
    pub fn try_recv(&self) -> Option<InputEvent> {
        let _turn = self.turn.try_lock()?;
        loop {
            if self.events.closed() {
                return None;
            }
            if let Some(e) = self.pop() {
                return Some(e);
            }
            let event = self.events.try_recv()?;
            self.pump(event);
        }
    }

    /// Block up to `timeout` for the next input event, waiting for another thread's receive first.
    ///
    /// `None` means "nothing yet" **or** "nothing ever again"; on a closed stream it returns at
    /// once, so a poll loop that ignores [`Self::is_connected`] spins.
    pub fn recv_timeout(&self, timeout: Duration) -> Option<InputEvent> {
        // A timeout too large to add to `now` means wait indefinitely; `?` would give up at once.
        let Some(deadline) = Instant::now().checked_add(timeout) else {
            return self.recv().ok();
        };
        let _turn = self.turn.try_lock_until(deadline)?;
        loop {
            if self.events.closed() {
                return None;
            }
            if let Some(e) = self.pop() {
                return Some(e);
            }
            // A report can decode to nothing (an empty snapshot for an already-empty class), so the
            // deadline must survive a pump that yields no event. Past the deadline, what is queued
            // is still read: a zero wait takes a queued report instead of giving up before looking.
            let left = deadline.saturating_duration_since(Instant::now());
            let event = self.events.recv_timeout(left)?;
            self.pump(event);
        }
    }

    /// Await the next input event; runs under any executor. Takes the stream mutably, so no other
    /// receive runs beside it.
    #[cfg(feature = "async")]
    pub async fn recv_async(&mut self) -> Result<InputEvent> {
        loop {
            if self.events.closed() {
                return Err(Error::Disconnected);
            }
            if let Some(e) = self.state.get_mut().pending.pop_front() {
                return Ok(e);
            }
            let event = self.events.recv_async().await?;
            self.state.get_mut().pump(event);
        }
    }

    /// Events the subscription dropped because the consumer fell behind.
    pub fn dropped(&self) -> u64 {
        self.events.dropped()
    }

    /// Whether this stream is still open, a dropped link included. Separates the two meanings of `None` from
    /// [`Self::recv_timeout`] and [`Self::try_recv`]: "nothing yet" and "nothing ever again".
    pub fn is_connected(&self) -> bool {
        !self.events.closed()
            && (!self.state.lock().pending.is_empty() || self.events.is_connected())
    }

    /// Usages of `class` held, as this stream tracked them.
    pub fn held(&self, class: Class) -> Vec<Usage> {
        self.state
            .lock()
            .held
            .get(&class)
            .cloned()
            .unwrap_or_default()
    }

    /// End the subscription. Every blocked receive returns at once, as does every later one; events
    /// still queued are dropped.
    ///
    /// For a thread that holds no handle to the stream, see [`Self::closer`].
    pub fn close(&self) {
        self.events.close();
    }

    /// A handle that closes this stream from any thread.
    pub fn closer(&self) -> StreamCloser {
        self.events.closer()
    }
}

impl Iterator for InputStream {
    type Item = InputEvent;

    fn next(&mut self) -> Option<InputEvent> {
        self.recv().ok()
    }
}

impl Device {
    /// Subscribe to decoded input: press and release edges, motion, and a controller's values.
    ///
    /// ```no_run
    /// # use medius::{CatchFilter, Device, Input, Key};
    /// # fn f(dev: &Device) -> medius::Result<()> {
    /// for ev in dev.input_events([CatchFilter::watch(Key::F)])? {
    ///     match ev.input {
    ///         Input::Press(u) => println!("down {u:?}"),
    ///         Input::Release(u) => println!("up {u:?}"),
    ///         _ => {}
    ///     }
    /// }
    /// # Ok(()) }
    /// ```
    ///
    /// # Errors
    ///
    /// Every filter must name an input class and cover both edges of a usage or both signs of an axis. A
    /// traffic class, [`CatchClass::PadOutput`](crate::CatchClass::PadOutput) or
    /// [`CatchClass::KeyLight`](crate::CatchClass::KeyLight) gives [`Error::NotAnInputFilter`].
    /// [`CatchFilter::everything`] gives [`Error::WildcardNotInput`]; use [`CatchFilter::all_input`]. A filter
    /// narrowed to one edge or sign gives [`Error::HalfEdgeInputFilter`]: match on [`Input::Press`] or the
    /// value's sign instead.
    pub fn input_events(
        &self,
        filters: impl IntoIterator<Item = CatchFilter>,
    ) -> Result<InputStream> {
        let wanted: Vec<CatchFilter> = filters.into_iter().collect();
        for f in &wanted {
            match f.class() {
                None => return Err(Error::WildcardNotInput),
                Some(c) if !c.is_input() => return Err(Error::NotAnInputFilter { class: c }),
                Some(_) if f.direction() != Direction::Both => {
                    return Err(Error::HalfEdgeInputFilter);
                }
                Some(_) => {}
            }
        }
        Ok(InputStream::new(self.catch_events(wanted)?))
    }
}
