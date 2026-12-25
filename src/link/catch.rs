//! `CATCH` event stream: subscriber registry plus Link subscribe/unsubscribe plumbing.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use parking_lot::Mutex;

use crate::error::Result;
use crate::protocol::FrameType;
use crate::protocol::command::catch_payload;
use crate::protocol::opcode::{CATCH_CLS_ANY, CATCH_ID_ANY, CATCH_MAX_ENTRIES};
use crate::types::catch::FilterKey;
use crate::types::pad_event::decode_pad_event;
use crate::types::{
    CatchClass, CatchEvent, CatchFilter, Class, Direction, MotionEvent, TrafficEvent, UsageSnapshot,
};

use super::{Link, StateGuard};

/// Host-side buffer depth per subscription (~0.25 s at 1 kHz).
pub(crate) const CATCH_CAPACITY: usize = 256;

// The box holds one entry per `(class, id, direction)`. The host collapses onto that key; otherwise
// two subscribers overwrite each other with no error.
pub(crate) type FilterSet = BTreeMap<FilterKey, CatchFilter>;

// The entry that turns off everything.
const CLEAR_TABLE: [u8; 6] = catch_payload(CATCH_CLS_ANY, CATCH_ID_ANY, 0, 0, 0);

// The class and id a state is of; a usage or axis event is the state of its whole class.
type StateKey = (CatchClass, u16);
const STATE_WHOLE_CLASS: u16 = CATCH_ID_ANY;

// The entry that has the box send what `f` asks for: a usage class goes on whole. The box starts an entry
// with the held usages its table names so far. With one entry per usage, every state but the last would
// lack held ones, which reads as their release. `narrowed` takes out what a subscriber didn't ask for.
fn table_entry(f: CatchFilter) -> CatchFilter {
    let class = match f.class() {
        Some(CatchClass::Button) => Class::Button,
        Some(CatchClass::Key) => Class::Key,
        Some(CatchClass::Media) => Class::Media,
        Some(CatchClass::PadButton) => Class::PadButton,
        Some(CatchClass::PadTouch) => Class::PadTouch,
        Some(CatchClass::KeyLight) => Class::KeyLight,
        _ => return f,
    };
    CatchFilter::watch_class(class)
}

// `CATCH` for one entry, on (1) or off (0).
pub(crate) fn entry_payload(f: &CatchFilter, state: u8) -> [u8; 6] {
    let (class, id) = f.wire();
    catch_payload(class, id, f.direction().as_u8(), state, f.capture().as_u8())
}

// Collapse filters onto one entry per address, keeping the widest capture.
pub(crate) fn collapse(filters: impl IntoIterator<Item = CatchFilter>) -> FilterSet {
    let mut out = FilterSet::new();
    for f in filters {
        out.entry(f.key())
            .and_modify(|e| *e = e.with_capture(e.capture().widest(f.capture())))
            .or_insert(f);
    }
    out
}

// Whether `o` covers `f`'s address and is no more specific, so every event resolving to `f` is one
// `o` asked for.
fn covers(o: CatchFilter, f: CatchFilter) -> bool {
    let class_ok = match (o.class(), f.class()) {
        (None, _) => true,
        (Some(oc), Some(fc)) => oc == fc,
        (Some(_), None) => false,
    };
    let id_ok = match (o.id(), f.id()) {
        (None, _) => true,
        (Some(oi), Some(fi)) => oi == fi,
        (Some(_), None) => false,
    };
    if !(class_ok && id_ok) {
        return false;
    }
    // Direction ranks in specificity only between entries at the same address.
    if o.class() == f.class() && o.id() == f.id() {
        o.direction() == Direction::Both
    } else {
        o.direction().admits(f.direction())
    }
}

// The box raises BUS events with direction BOTH, which match an entry of any direction. A
// `Positive` and a `Negative` entry at one address then tie on rank, and the firmware breaks the
// tie by registration order, which the host doesn't model. Collapsing the pair to one BOTH entry
// removes the tie at no extra traffic: the pair already had the box sending both directions.
fn collapse_opposite_siblings(set: &mut FilterSet) {
    let addresses: Vec<(Option<CatchClass>, Option<u16>)> = set
        .values()
        .filter(|f| f.direction() != Direction::Both)
        .map(|f| (f.class(), f.id()))
        .collect();
    for (class, id) in addresses {
        let at = |dir| {
            set.values()
                .find(|f| f.class() == class && f.id() == id && f.direction() == dir)
                .copied()
        };
        let (Some(pos), Some(neg)) = (at(Direction::Positive), at(Direction::Negative)) else {
            continue;
        };
        let mut merged = pos
            .with_direction(Direction::Both)
            .with_capture(pos.capture().widest(neg.capture()));
        if let Some(both) = at(Direction::Both) {
            merged = merged.with_capture(merged.capture().widest(both.capture()));
        }
        set.remove(&pos.key());
        set.remove(&neg.key());
        set.insert(merged.key(), merged);
    }
}

pub(crate) struct CatchSub {
    id: u64,
    filters: FilterSet,
    tx: flume::Sender<CatchEvent>,
    // Reader-side clone for drop-oldest eviction; the consumer's receiver is in the EventStream, on
    // the same MPMC channel.
    evict_rx: flume::Receiver<CatchEvent>,
    dropped: Arc<AtomicU64>,
    // The last values seen since the subscribe, delivered or not, by wire id.
    pad_axes: Option<[i32; 6]>,
    pad_motion: Option<[i32; 6]>,
    pad_touch: [Option<bool>; 2],
    pad_outputs: BTreeMap<u16, i32>,
}

#[derive(Default)]
pub(crate) struct CatchReg {
    subs: Vec<CatchSub>,
    // The last of each event that is a whole state. The box sends a subscription its starting state only
    // for an entry new to its table, so a subscriber that adds none starts from these.
    state: HashMap<StateKey, CatchEvent>,
}

impl CatchReg {
    // Union of all subscriptions, each entry's capture widened to the widest of every filter
    // covering it.
    fn effective(&self) -> FilterSet {
        let all: Vec<CatchFilter> = self
            .subs
            .iter()
            .flat_map(|s| s.filters.values().copied().map(table_entry))
            .collect();
        let mut out = collapse(all.iter().copied());
        for f in out.values_mut() {
            let widened = all
                .iter()
                .filter(|o| covers(**o, *f))
                .fold(f.capture(), |acc, o| acc.widest(o.capture()));
            *f = f.with_capture(widened);
        }
        collapse_opposite_siblings(&mut out);
        out
    }

    // Ahead of a re-subscription, whose states replace every one held.
    pub(crate) fn forget_state(&mut self) {
        self.state.clear();
    }

    // Drops each state the box is about to send, for an entry of `next` it turns on. What is held may date
    // from an entry since turned off.
    fn drop_state_sent(&mut self, prev: &FilterSet, next: &FilterSet) {
        self.state
            .retain(|_, event| !new_entries(prev, next).any(|f| watches(f, event)));
    }

    // Queues the newest subscriber the state the box won't send it: that of each class whose entry was in
    // the box's table before (`prev`).
    fn queue_state(&mut self, prev: &FilterSet, next: &FilterSet) {
        let Some(sub) = self.subs.last_mut() else {
            return;
        };
        for event in self.state.values() {
            // The wildcard can be on for one edge, which leaves a usage's state out of date.
            let whole = |f: &CatchFilter| {
                watches(f, event)
                    && (f.direction() == Direction::Both || !matches!(event, CatchEvent::Usages(_)))
            };
            if new_entries(prev, next).any(|f| watches(f, event)) || !prev.values().any(whole) {
                continue;
            }
            let mut event = event.clone();
            if let CatchEvent::Usages(u) = &mut event {
                u.direction = Direction::Both;
            }
            if wanted(sub, &event) {
                let _ = sub.tx.try_send(narrowed(sub, &event));
            }
        }
    }
}

// What an event is the whole state of, or `None`.
fn state_key(event: &CatchEvent) -> Option<StateKey> {
    match event {
        CatchEvent::Usages(u) => Some((CatchClass::from(u.class), STATE_WHOLE_CLASS)),
        CatchEvent::PadAxes(_) => Some((CatchClass::PadAxis, STATE_WHOLE_CLASS)),
        CatchEvent::PadTouch(p) => Some((CatchClass::PadTouch, p.finger.as_u16())),
        CatchEvent::PadOutput(p) => Some((CatchClass::PadOutput, p.output().as_u16())),
        CatchEvent::Motion(_) | CatchEvent::PadMotion(_) | CatchEvent::Traffic(_) => None,
    }
}

// Whether `f` names what the state `event` is of.
fn watches(f: &CatchFilter, event: &CatchEvent) -> bool {
    state_key(event).is_some_and(|(class, id)| match id {
        STATE_WHOLE_CLASS => f.matches_class_only(class),
        id => f.matches(class, id, Direction::Both),
    })
}

// Unsubscribing the wildcard entry is byte for byte the box's "clear the whole table" frame, whatever
// the direction.
fn clears_table(prev: &FilterSet, next: &FilterSet) -> bool {
    prev.iter()
        .any(|(key, f)| f.class().is_none() && !next.contains_key(key))
}

// The entries of `next` that a box holding `prev` turns on: after a whole-table clear, every one.
fn new_entries<'a>(
    prev: &'a FilterSet,
    next: &'a FilterSet,
) -> impl Iterator<Item = &'a CatchFilter> {
    let cleared = clears_table(prev, next);
    next.iter()
        .filter(move |(key, _)| cleared || !prev.contains_key(key))
        .map(|(_, f)| f)
}

// The entries `next` has to send a box holding `prev`: the new ones, and each whose capture changed.
fn sent_entries<'a>(
    prev: &'a FilterSet,
    next: &'a FilterSet,
) -> impl Iterator<Item = &'a CatchFilter> {
    let cleared = clears_table(prev, next);
    next.iter()
        .filter(move |(key, f)| {
            cleared || prev.get(key).is_none_or(|had| had.capture() != f.capture())
        })
        .map(|(_, f)| f)
}

// The `CATCH` payloads that subscribe a box to `set` again, when it may still hold some of it. The box
// sends a starting state only for an entry it turns on, so an entry with a state goes off first.
pub(crate) fn resubscribe_payloads(set: &FilterSet) -> Vec<[u8; 6]> {
    // Turning the wildcard off clears the whole table, so it goes ahead of every entry.
    let cleared = set.values().any(|f| f.class().is_none());
    let mut out = Vec::new();
    if cleared {
        out.push(CLEAR_TABLE);
    }
    for f in set.values() {
        if !cleared && f.class().is_some_and(has_state) {
            out.push(entry_payload(f, 0));
        }
        out.push(entry_payload(f, 1));
    }
    out
}

// Whether the box sends a starting state for the class.
fn has_state(class: CatchClass) -> bool {
    matches!(
        class,
        CatchClass::Button
            | CatchClass::Key
            | CatchClass::Media
            | CatchClass::PadButton
            | CatchClass::PadAxis
            | CatchClass::PadTouch
            | CatchClass::PadOutput
            | CatchClass::KeyLight
    )
}

fn decode_event(ty: FrameType, payload: &[u8]) -> Option<CatchEvent> {
    match ty {
        FrameType::MotionEvent => MotionEvent::from_payload(payload).map(CatchEvent::Motion),
        FrameType::UsageEvent => UsageSnapshot::from_payload(payload).map(CatchEvent::Usages),
        FrameType::TrafficEvent => TrafficEvent::from_payload(payload).map(CatchEvent::Traffic),
        FrameType::PadEvent => decode_pad_event(payload),
        _ => None,
    }
}

// Whether a value going from `was` to `now` is on the side of 0 that `dir` names, or leaves it.
fn on_side(dir: Direction, was: i32, now: i32) -> bool {
    match dir {
        Direction::Positive => was > 0 || now > 0,
        Direction::Negative => was < 0 || now < 0,
        _ => true,
    }
}

// A controller event carries every axis and doesn't say which changed, so a filter on one axis takes the
// first after its subscribe, then each that differs there from the event before. The box sends the motion
// axes on every native report, and the sticks and triggers when one changes. The first of the sticks and
// triggers is the starting state, which every direction takes.
fn wants_values(
    filters: &FilterSet,
    class: CatchClass,
    was: Option<[i32; 6]>,
    now: [i32; 6],
) -> bool {
    let first = was.is_none();
    if first && has_state(class) {
        return filters.values().any(|f| f.matches_class_only(class));
    }
    let was = was.unwrap_or_default();
    filters
        .values()
        .filter(|f| f.matches_class_only(class))
        .any(|f| {
            let whole = f.id().is_none()
                && (f.direction() == Direction::Both || class == CatchClass::PadMotion);
            (0..now.len())
                .filter(|&i| f.id().is_none_or(|id| usize::from(id) == i))
                .filter(|&i| whole || first || was[i] != now[i])
                .any(|i| on_side(f.direction(), was[i], now[i]))
        })
}

// A traffic event carries its `(class, id, direction)` and matches directly.
fn wanted(sub: &mut CatchSub, event: &CatchEvent) -> bool {
    let any = |class, id, dir| sub.filters.values().any(|f| f.matches(class, id, dir));
    let any_of = |class| sub.filters.values().any(|f| f.matches_class_only(class));
    match event {
        // Delivered if any axis the report moved was subscribed, with that axis's sign.
        CatchEvent::Motion(m) => {
            let mut moved = m.axes().peekable();
            if moved.peek().is_none() {
                return any_of(CatchClass::Axis);
            }
            moved.any(|(ax, d)| any(CatchClass::Axis, ax.as_u16(), Direction::of_delta(d)))
        }
        // A snapshot is the class's state, so it routes on class and edge.
        CatchEvent::Usages(u) => sub.filters.values().any(|f| {
            f.matches_class_only(CatchClass::from(u.class)) && f.direction().admits(u.direction)
        }),
        CatchEvent::Traffic(t) => any(t.class, t.id, t.direction),
        CatchEvent::PadAxes(p) => {
            let now = p.values();
            let was = sub.pad_axes.replace(now);
            wants_values(&sub.filters, CatchClass::PadAxis, was, now)
        }
        CatchEvent::PadMotion(p) => {
            let now = p.values();
            let was = sub.pad_motion.replace(now);
            wants_values(&sub.filters, CatchClass::PadMotion, was, now)
        }
        CatchEvent::PadTouch(p) => {
            let id = p.finger.as_u16();
            let was = sub.pad_touch[usize::from(id)].replace(p.down);
            let edge = match (was, p.down) {
                (Some(false), true) => Some(Direction::PRESS),
                (Some(true), false) => Some(Direction::RELEASE),
                _ => None,
            };
            sub.filters.values().any(|f| {
                f.matches(CatchClass::PadTouch, id, Direction::Both)
                    && (was.is_none()
                        || f.direction() == Direction::Both
                        || edge == Some(f.direction()))
            })
        }
        CatchEvent::PadOutput(p) => {
            let (id, now) = (p.output().as_u16(), p.value.number());
            let was = sub.pad_outputs.insert(id, now);
            sub.filters.values().any(|f| {
                f.matches(CatchClass::PadOutput, id, Direction::Both)
                    && was.is_none_or(|was| on_side(f.direction(), was, now))
            })
        }
    }
}

// `event` with the usages the subscriber asked for.
fn narrowed(sub: &CatchSub, event: &CatchEvent) -> CatchEvent {
    let mut event = event.clone();
    if let CatchEvent::Usages(u) = &mut event {
        u.usages.retain(|x| {
            let class = CatchClass::from(x.class);
            let asked = |f: &CatchFilter| f.matches(class, x.id, Direction::Both);
            sub.filters.values().any(asked)
        });
    }
    event
}

// Drops the oldest on a full buffer.
pub(crate) fn deliver_event(reg: &Mutex<CatchReg>, ty: FrameType, payload: &[u8]) {
    let Some(event) = decode_event(ty, payload) else {
        return;
    };
    let mut reg = reg.lock();
    if let Some(key) = state_key(&event) {
        reg.state.insert(key, event.clone());
    }
    for sub in &mut reg.subs {
        if !wanted(sub, &event) {
            continue;
        }
        match sub.tx.try_send(narrowed(sub, &event)) {
            Ok(()) => {}
            Err(flume::TrySendError::Full(e)) => {
                let _ = sub.evict_rx.try_recv();
                let _ = sub.tx.try_send(e);
                sub.dropped.fetch_add(1, Ordering::Relaxed);
            }
            Err(flume::TrySendError::Disconnected(_)) => {}
        }
    }
}

impl Link {
    // Sends only the changes: each frame is a blocking serial write under the guard, so a whole-table
    // re-send would hold other subscribes and the keepalive for a write per entry.
    fn catch_sync(guard: &StateGuard<'_>, prev: &FilterSet, next: &FilterSet) -> Result<()> {
        let mut off: Vec<_> = prev
            .iter()
            .filter(|(key, f)| f.class().is_some() && !next.contains_key(key))
            .map(|(_, f)| entry_payload(f, 0))
            .collect();
        if clears_table(prev, next) {
            off.push(CLEAR_TABLE);
        }
        guard.let_go_all(FrameType::Catch, off)?;
        sent_entries(prev, next).try_for_each(|f| guard.set(FrameType::Catch, &entry_payload(f, 1)))
    }

    // Registers, widens the box's table to the new union, returns the receiver and drop counter.
    pub(crate) fn catch_subscribe(
        &self,
        filters: FilterSet,
    ) -> Result<(u64, flume::Receiver<CatchEvent>, Arc<AtomicU64>)> {
        // The registry change, union recompute and CATCH sends commit atomically; otherwise the box
        // can stream a table the registry dropped.
        let guard = self.state_guard();
        let (tx, rx) = flume::bounded::<CatchEvent>(CATCH_CAPACITY);
        let evict_rx = rx.clone();
        let dropped = Arc::new(AtomicU64::new(0));
        let id = self.inner.catch_gen.fetch_add(1, Ordering::Relaxed);
        let prev = self.inner.events.lock().effective();
        let effective = {
            let mut reg = self.inner.events.lock();
            reg.subs.push(CatchSub {
                id,
                filters,
                tx,
                evict_rx,
                dropped: Arc::clone(&dropped),
                pad_axes: None,
                pad_motion: None,
                pad_touch: [None; 2],
                pad_outputs: BTreeMap::new(),
            });
            let effective = reg.effective();
            reg.queue_state(&prev, &effective);
            effective
        };
        // Refused before any send or registration. The box drops entries that don't fit its table
        // and flags that only in `table_full`, so the stream would miss those addresses.
        if effective.len() > CATCH_MAX_ENTRIES {
            let needed = effective.len();
            self.inner.events.lock().subs.retain(|s| s.id != id);
            return Err(crate::error::Error::CatchTableFull {
                needed,
                limit: CATCH_MAX_ENTRIES,
            });
        }
        self.inner.events.lock().drop_state_sent(&prev, &effective);
        self.inner.desired.lock().set_catch(effective.clone());
        if let Err(e) = Self::catch_sync(&guard, &prev, &effective) {
            // A partial send leaves earlier entries live on the box. Undoing only the registry
            // would leave a table no later diff narrows (a vendor-bulk entry streams ~630 kB/s for
            // the connection's life), so narrow the box back to `prev` too.
            let restored = self.detach_sub(id);
            let _ = Self::catch_sync(&guard, &effective, &restored);
            return Err(e);
        }
        Ok((id, rx, dropped))
    }

    /// Drop a subscription and narrow the box's table to what remains.
    pub(crate) fn catch_unsubscribe(&self, id: u64) {
        let guard = self.state_guard();
        let prev = self.inner.events.lock().effective();
        let effective = self.detach_sub(id);
        let _ = Self::catch_sync(&guard, &prev, &effective);
    }

    // For `reset()`, which holds the subscribe/unsubscribe lock. One blanket clear, since nothing
    // is left.
    pub(crate) fn catch_disconnect_all_locked(&self) {
        self.inner.events.lock().subs.clear();
        self.inner.desired.lock().set_catch(FilterSet::new());
        let _ = self.send(FrameType::Catch, &CLEAR_TABLE);
    }

    fn detach_sub(&self, id: u64) -> FilterSet {
        let effective = {
            let mut reg = self.inner.events.lock();
            reg.subs.retain(|s| s.id != id);
            reg.effective()
        };
        self.inner.desired.lock().set_catch(effective.clone());
        effective
    }
}
