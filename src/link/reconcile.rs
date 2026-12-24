use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, VecDeque};

use parking_lot::Mutex;

use crate::device::clip::{bind_packet_payload, bind_payload};
use crate::error::{Error, Result};
use crate::link::catch::FilterSet;
use crate::protocol::FrameType;
use crate::protocol::command::clip_set_payload;
use crate::protocol::opcode::{
    BTN_COUNT, CLIP_SET_AUTOLOCK, CLIP_SET_LOOP, CLIP_SET_RETAIN, CLIP_SET_RIDE, CLIP_TRIG_MAX,
    LOCK_CLS_BTN, LOCK_CLS_MEDIA, LOCK_DIR_AGAINST, LOCK_DIR_BOTH, LOCK_DIR_NEG, LOCK_DIR_POS,
    LOCK_DIR_WITH, LOCK_ID_ALL, LOCK_SCALE_BLOCK, LOCK_SCALE_PASS, MAX_BUTTONS,
};
use crate::types::lock::{LockShape, blanket_scope, lock_ids};
use crate::types::{
    Action, Class, ClipPacketTrigger, ClipSettings, ClipSource, ClipState, ClipStatus, ClipTrigger,
    Direction, Edge, Usage,
};

/// A lock the host holds, keyed by its wire fields so a reapply is exact and idempotent.
pub(crate) type LockKey = (u8, u16, u8);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Override {
    #[default]
    None,
    Press,
    Force,
}

impl Override {
    pub(crate) fn as_action(self) -> Option<Action> {
        match self {
            Override::None => None,
            Override::Press => Some(Action::Press),
            Override::Force => Some(Action::ForceRelease),
        }
    }

    fn applied(action: Action) -> Override {
        match action {
            Action::Press => Override::Press,
            Action::ForceRelease => Override::Force,
            Action::SoftRelease => Override::None,
        }
    }
}

const SLOT_DIRS: [u8; 4] = [LOCK_DIR_POS, LOCK_DIR_NEG, LOCK_DIR_WITH, LOCK_DIR_AGAINST];

// One row of the box's lock table: the scale each of the four slots holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Slots([i16; 4]);

impl Default for Slots {
    fn default() -> Slots {
        Slots([LOCK_SCALE_PASS; 4])
    }
}

impl Slots {
    fn write(&mut self, shape: LockShape, dir: u8, scale: i16) {
        if dir == LOCK_DIR_BOTH {
            let negative = if shape.has_negative_side() {
                scale
            } else {
                LOCK_SCALE_PASS
            };
            self.0 = [scale, negative, LOCK_SCALE_PASS, LOCK_SCALE_PASS];
        } else if let Some(i) = SLOT_DIRS.iter().position(|&d| d == dir) {
            self.0[i] = scale;
        }
    }

    fn is_clear(self) -> bool {
        self.0.iter().all(|&s| s == LOCK_SCALE_PASS)
    }

    // The fewest LOCK commands that rebuild this row on a box holding nothing.
    fn commands(self) -> Vec<(u8, i16)> {
        let [p, n, w, a] = self.0;
        if p == n && w == LOCK_SCALE_PASS && a == LOCK_SCALE_PASS {
            return if p == LOCK_SCALE_PASS {
                Vec::new()
            } else {
                vec![(LOCK_DIR_BOTH, p)]
            };
        }
        (0..4)
            .filter(|&i| self.0[i] != LOCK_SCALE_PASS)
            .map(|i| (SLOT_DIRS[i], self.0[i]))
            .collect()
    }
}

/// What [`DesiredState::apply_lock`] overwrote, to restore when the frame was never sent.
#[derive(Debug)]
pub(crate) struct LockUndo {
    pub(crate) unlock: bool,
    rows: Vec<((u8, u16), Option<Slots>)>,
    media_order: Vec<u16>,
}

/// A held rewrite rule in wire fields, so a reconnect re-sends it byte for byte. Session state,
/// with the same lifecycle as locks and catches (§3.14).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StoredRewrite {
    pub(crate) class: u8,
    pub(crate) id: u16,
    pub(crate) direction: u8,
    pub(crate) action: u8,
    pub(crate) offset: u16,
    pub(crate) match_bytes: Vec<u8>,
    pub(crate) mask: Vec<u8>,
    pub(crate) payload: Vec<u8>,
}

/// The box's `(class, id, direction, match, mask)` rule key; rules differing in any field are
/// separate entries.
pub(crate) type RewriteWireKey = (u8, u16, u8, Vec<u8>, Vec<u8>);

impl StoredRewrite {
    pub(crate) fn key(&self) -> RewriteWireKey {
        (
            self.class,
            self.id,
            self.direction,
            self.match_bytes.clone(),
            self.mask.clone(),
        )
    }
}

/// What [`DesiredState::apply_rewrite`] changed, to restore when the frame was never sent.
#[derive(Debug)]
pub(crate) struct RewriteUndo {
    key: RewriteWireKey,
    prior: Option<(usize, StoredRewrite)>,
}

/// The box's transform key: the source's `(class, id)`, the destination's, and the level's sign.
pub(crate) type TransformWireKey = ((u8, u16), (u8, u16), i8);

/// PC-owned injection and subscription state, re-asserted after a reconnect so held usages and open
/// catches survive a control-link blip.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct DesiredState {
    overrides: BTreeMap<(u8, u16), Override>, // never sits at None in the map
    // Game pad moves by motion id, each as `MOVE`'s payload without its flags. All zeros is what the box
    // holds at rest, so it never sits here.
    moves: BTreeMap<u8, Vec<u8>>,
    // `OUTPUT` payloads by `(class, id)`.
    outputs: BTreeMap<(u8, u16), Vec<u8>>,
    // One entry per box lock-table row. A row with every slot at pass is dropped, so this is
    // exactly what a reconnect re-sends.
    locks: BTreeMap<(u8, u16), Slots>,
    // Granular media rows in the order they were taken.
    media_order: Vec<u16>,
    catch: FilterSet,
    // In the box's order, which breaks ties between equally specific rules by the earlier entry.
    rewrites: Vec<StoredRewrite>,
    // `TRANSFORM` payloads. The box adds up what several give one control, so their order is free.
    transforms: BTreeMap<TransformWireKey, Vec<u8>>,
    // Cached from `RESP(CAPS)`; the handshake reads it, a reconnect re-reads it.
    declared_buttons: Option<u8>,
    clip: ClipHeld,
    // Frames that let something go and are yet to be sent. The box may still hold what they name.
    let_gos: VecDeque<(FrameType, Vec<u8>)>,
}

// Sends what was let go, oldest first, and keeps what the link couldn't take. Under the caller's
// `catch_lock`, ahead of anything set since.
pub(crate) fn send_let_gos(
    desired: &Mutex<DesiredState>,
    send: impl Fn(FrameType, &[u8]) -> Result<()>,
) -> Result<()> {
    loop {
        let Some((ty, payload)) = desired.lock().let_gos.front().cloned() else {
            return Ok(());
        };
        let sent = send(ty, &payload);
        if let Err(Error::Io(_)) = sent {
            return sent;
        }
        desired.lock().let_gos.pop_front();
        sent?;
    }
}

// Undoes a write to `map`. A key the write removed stays removed.
fn restore_kept<K: Ord, V>(map: &mut BTreeMap<K, V>, key: K, prior: Option<V>) {
    if let Entry::Occupied(mut held) = map.entry(key) {
        match prior {
            Some(prior) => {
                held.insert(prior);
            }
            None => {
                held.remove();
            }
        }
    }
}

// A loaded ring, settings off their defaults, and both trigger kinds.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct ClipHeld {
    // Appended since the last clear.
    loaded: bool,
    // Whether the ring held the clip when last known: set by an append, cleared by a clear or a
    // reading of an empty idle ring. A release loses a clip only while this is set.
    ring: bool,
    // Moved by every append and clear, so a reading taken across one is not trusted.
    ring_gen: u64,
    // The box dropped the loaded clip; the next append or clear resets it.
    lost: bool,
    settings: [u8; 4], // by CLIP_SET id; every default is 0
    // Both in the box's order: it runs what one report fires in that order, and the earlier of two equally
    // specific packet triggers wins.
    triggers: Vec<ClipTrigger>,
    packet_triggers: Vec<ClipPacketTrigger>,
}

// A ring with bytes in it, or a non-idle engine (a streaming clip that ran dry stays playing),
// counts as a loaded clip.
fn ring_holds(status: &ClipStatus) -> bool {
    status.total != 0 || status.state != ClipState::Idle
}

// The (class, id, edge, level's sign) key the box holds a trigger under.
pub(crate) type ClipTriggerKey = (u8, u16, u8, i8);

pub(crate) fn clip_trigger_key(on: ClipSource, edge: Edge, level: i32) -> ClipTriggerKey {
    let (class, id) = on.class_id();
    (class, id, edge.as_u8(), level.signum() as i8)
}

fn held_key(t: &ClipTrigger) -> ClipTriggerKey {
    clip_trigger_key(t.on, t.edge, t.level)
}

// The (class, id, dir, match, mask) key the box holds a packet trigger under.
pub(crate) type ClipPacketKey = (u8, u16, u8, Vec<u8>, Vec<u8>);

pub(crate) fn clip_packet_key(t: &ClipPacketTrigger) -> ClipPacketKey {
    (
        t.class.as_u8(),
        t.id,
        t.direction.as_u8(),
        t.match_bytes.clone(),
        t.mask.clone(),
    )
}

impl DesiredState {
    // An append or a clear: either way the caller has dealt with a lost clip.
    pub(crate) fn clip_loaded(&mut self, loaded: bool) {
        self.clip.loaded = loaded;
        self.clip.ring = loaded;
        self.clip.ring_gen += 1;
        self.clip.lost = false;
    }

    pub(crate) fn clip_ring_gen(&self) -> u64 {
        self.clip.ring_gen
    }

    pub(crate) fn clip_ring_held(&self) -> bool {
        self.clip.ring
    }

    // Notes a ring reading taken when `ring_gen` was `seen`. `released` means the box released the
    // session first, so a clip the ring held is lost.
    pub(crate) fn clip_note_ring(&mut self, seen: u64, status: &ClipStatus, released: bool) {
        if seen != self.clip.ring_gen {
            return;
        }
        let holds = ring_holds(status);
        if released && self.clip.ring && !holds {
            self.clip.lost = true;
            self.clip.loaded = false;
        }
        self.clip.ring = holds;
    }

    pub(crate) fn clip_lost(&self) -> bool {
        self.clip.lost
    }

    pub(crate) fn clip_setting(&mut self, id: u8, value: u8) {
        if let Some(s) = self.clip.settings.get_mut(id as usize) {
            *s = value;
        }
    }

    // As the box holds them: an overwrite keeps its place, and a new one past the table is dropped.
    pub(crate) fn clip_bind(&mut self, trigger: ClipTrigger) {
        let key = held_key(&trigger);
        let triggers = &mut self.clip.triggers;
        match triggers.iter().position(|t| held_key(t) == key) {
            Some(i) => triggers[i] = trigger,
            None if triggers.len() < CLIP_TRIG_MAX => triggers.push(trigger),
            None => {}
        }
    }

    // A key with no sign drops both signs, as the box does.
    pub(crate) fn clip_unbind(&mut self, (class, id, edge, side): ClipTriggerKey) {
        self.clip.triggers.retain(|t| {
            let (c, i, e, s) = held_key(t);
            (c, i, e) != (class, id, edge) || (side != 0 && s != side)
        });
    }

    // An overwrite keeps its place, as the firmware's clip_ptrig_set does.
    pub(crate) fn clip_packet_bind(&mut self, trigger: &ClipPacketTrigger) {
        let key = clip_packet_key(trigger);
        match self
            .clip
            .packet_triggers
            .iter_mut()
            .find(|t| clip_packet_key(t) == key)
        {
            Some(held) => *held = trigger.clone(),
            None => self.clip.packet_triggers.push(trigger.clone()),
        }
    }

    pub(crate) fn clip_packet_unbind(&mut self, key: &ClipPacketKey) {
        self.clip
            .packet_triggers
            .retain(|t| clip_packet_key(t) != *key);
    }

    // The opt-in went off, removing every consuming packet trigger. Returns the dropped triggers,
    // so a caller whose frame was never sent can restore them.
    pub(crate) fn clip_packet_drop_consuming(&mut self) -> Vec<ClipPacketTrigger> {
        let dropped: Vec<ClipPacketTrigger> = self
            .clip
            .packet_triggers
            .iter()
            .filter(|t| t.consume)
            .cloned()
            .collect();
        self.clip.packet_triggers.retain(|t| !t.consume);
        dropped
    }

    // Frames that rebuild the held clip settings and triggers on a box holding none.
    pub(crate) fn clip_config_frames(&self) -> Vec<(FrameType, Vec<u8>)> {
        let settings = (0u8..)
            .zip(self.clip.settings)
            .filter(|&(_, v)| v != 0)
            .map(|(id, v)| (FrameType::ClipSet, clip_set_payload(id, v).to_vec()));
        let triggers = self
            .clip
            .triggers
            .iter()
            .map(|t| (FrameType::ClipTrigger, bind_payload(t)));
        let packets = self
            .clip
            .packet_triggers
            .iter()
            .map(|t| (FrameType::ClipTrigger, bind_packet_payload(t)));
        settings.chain(triggers).chain(packets).collect()
    }

    pub(crate) fn clip_triggers_clear(&mut self) {
        self.clip.triggers.clear();
        self.clip.packet_triggers.clear();
    }

    // Adopts what the box reports it holds, read back after a reconnect.
    pub(crate) fn clip_adopt(
        &mut self,
        status: &ClipStatus,
        settings: &ClipSettings,
        triggers: &[ClipTrigger],
    ) {
        let mut scalars = [0u8; 4];
        scalars[CLIP_SET_AUTOLOCK as usize] = blanket_scope(&settings.autolock);
        scalars[CLIP_SET_LOOP as usize] = settings.loop_ as u8;
        scalars[CLIP_SET_RETAIN as usize] = settings.retain as u8;
        scalars[CLIP_SET_RIDE as usize] = settings.ride as u8;
        let loaded = ring_holds(status);
        self.clip = ClipHeld {
            loaded,
            ring: loaded,
            ring_gen: self.clip.ring_gen + 1,
            lost: self.clip.lost || (self.clip.ring && !loaded),
            settings: scalars,
            triggers: triggers.to_vec(),
            packet_triggers: settings
                .packet_triggers
                .iter()
                .map(|e| e.trigger.clone())
                .collect(),
        };
    }

    /// Records a momentary-usage override (any class) for replay.
    pub(crate) fn apply(&mut self, usage: Usage, action: Action) {
        let key = usage.class_id();
        match Override::applied(action) {
            Override::None => {
                self.overrides.remove(&key);
            }
            ov => {
                self.overrides.insert(key, ov);
            }
        }
    }

    /// Records a pad move for replay, returning what it overwrote. `fields` is `MOVE`'s payload without
    /// its flags.
    pub(crate) fn apply_move(&mut self, fields: Vec<u8>) -> Option<Vec<u8>> {
        let motion = fields[0];
        if fields[1..].iter().all(|&b| b == 0) {
            self.moves.remove(&motion)
        } else {
            self.moves.insert(motion, fields)
        }
    }

    /// Restores what an `apply_move` overwrote, for a frame never sent. A control the frame handed back
    /// stays handed back, so a reconnect doesn't move it again.
    pub(crate) fn restore_move(&mut self, motion: u8, prior: Option<Vec<u8>>) {
        restore_kept(&mut self.moves, motion, prior);
    }

    /// Every pad move in force, for the reconnect reapply.
    pub(crate) fn held_moves(&self) -> Vec<Vec<u8>> {
        self.moves.values().cloned().collect()
    }

    /// Records an output for replay, returning what it overwrote. `payload` is `OUTPUT`'s, or `None` for
    /// a release.
    pub(crate) fn apply_output(
        &mut self,
        key: (u8, u16),
        payload: Option<Vec<u8>>,
    ) -> Option<Vec<u8>> {
        match payload {
            Some(payload) => self.outputs.insert(key, payload),
            None => self.outputs.remove(&key),
        }
    }

    /// Restores what an `apply_output` overwrote, for a frame never sent. A release stands.
    pub(crate) fn restore_output(&mut self, key: (u8, u16), prior: Option<Vec<u8>>) {
        restore_kept(&mut self.outputs, key, prior);
    }

    /// Every output in force, for the reconnect reapply.
    pub(crate) fn held_outputs(&self) -> Vec<Vec<u8>> {
        self.outputs.values().cloned().collect()
    }

    // Tracks a scale as the box's table holds it. A momentary usage carries one bit, so the box
    // stores block or pass. Stored raw, a scale above full pass would stay here as a lock the box
    // released. A button blanket is one unexpanded row, expanded onto the declared count at
    // reassert (see `held_locks`). Writing one button while the blanket is held expands the blanket
    // first, so the replay doesn't undo a later single-button release. A pad blanket is expanded at
    // once, as its ids don't depend on the device.
    pub(crate) fn apply_lock(&mut self, key: LockKey, scale: i16) -> LockUndo {
        let (class, id, dir) = key;
        let one_bit = LockShape::of(class, id) == Some(LockShape::Edge);
        let scale = if !one_bit {
            scale
        } else if scale < LOCK_SCALE_PASS {
            LOCK_SCALE_BLOCK
        } else {
            LOCK_SCALE_PASS
        };
        let mut undo = LockUndo {
            unlock: scale == LOCK_SCALE_PASS,
            rows: Vec::new(),
            media_order: self.media_order.clone(),
        };
        if class == LOCK_CLS_BTN && id == LOCK_ID_ALL {
            // The blanket replaces every button row, as the box's re-expansion of
            // `LOCK[BTN][ID_ALL]` rewrites each one. It stays unexpanded, so a reconnect widens it
            // to the count CAPS reports.
            self.clear_button_rows(&mut undo);
            self.write_lock_row(class, id, dir, scale, &mut undo);
            return undo;
        }
        if class == LOCK_CLS_BTN && self.locks.contains_key(&(LOCK_CLS_BTN, LOCK_ID_ALL)) {
            self.burst_button_blanket(&mut undo);
        }
        for id in lock_ids(class, id) {
            self.write_lock_row(class, id, dir, scale, &mut undo);
        }
        undo
    }

    // Drops a row with every slot at pass; tracks the media slot order.
    // Writes nothing where the box wouldn't.
    fn write_lock_row(&mut self, class: u8, id: u16, dir: u8, scale: i16, undo: &mut LockUndo) {
        let taken = |s: &LockShape| Direction::from_u8(dir).is_some_and(|d| s.takes(d, scale));
        let Some(shape) = LockShape::of(class, id).filter(taken) else {
            return;
        };
        let key = (class, id);
        undo.rows.push((key, self.locks.get(&key).copied()));
        let row = self.locks.entry(key).or_default();
        row.write(shape, dir, scale);
        if row.is_clear() {
            self.locks.remove(&key);
            if is_media_slot(class, id) {
                self.media_order.retain(|&m| m != id);
            }
        } else if is_media_slot(class, id) && !self.media_order.contains(&id) {
            self.media_order.push(id);
        }
    }

    // A fresh button blanket covers every button row, as the box rewrites each when it re-expands
    // `LOCK[BTN][ID_ALL]`.
    fn clear_button_rows(&mut self, undo: &mut LockUndo) {
        let ids: Vec<u16> = self
            .locks
            .keys()
            .filter(|(class, id)| *class == LOCK_CLS_BTN && *id != LOCK_ID_ALL)
            .map(|&(_, id)| id)
            .collect();
        for id in ids {
            let key = (LOCK_CLS_BTN, id);
            undo.rows.push((key, self.locks.get(&key).copied()));
            self.locks.remove(&key);
        }
    }

    // Expands the held button blanket onto the declared buttons and drops the blanket row, so a
    // single button written next (usually a release) leaves the rest of the group held.
    fn burst_button_blanket(&mut self, undo: &mut LockUndo) {
        let key = (LOCK_CLS_BTN, LOCK_ID_ALL);
        let Some(blanket) = self.locks.get(&key).copied() else {
            return;
        };
        for b in 0..self.button_count() {
            let row = (LOCK_CLS_BTN, b);
            if let Entry::Vacant(slot) = self.locks.entry(row) {
                undo.rows.push((row, None));
                slot.insert(blanket);
            }
        }
        undo.rows.push((key, Some(blanket)));
        self.locks.remove(&key);
    }

    /// Caches the declared button count from `RESP(CAPS)`, capped at the box's ceiling. A button
    /// blanket expands onto this many rows at reassert, so a reconnect re-asserts a lock on a button
    /// past the five named ones.
    pub(crate) fn note_declared_buttons(&mut self, n_buttons: u8) {
        self.declared_buttons = Some(n_buttons.min(MAX_BUTTONS));
    }

    // Declared count once CAPS is read, else the five named buttons.
    fn button_count(&self) -> u16 {
        self.declared_buttons.unwrap_or(BTN_COUNT) as u16
    }

    /// Restores what an `apply_lock` wrote, for a frame that never reached the transport. Undone
    /// newest first, so a step touching a row more than once (a blanket burst, then a single-button
    /// write over it) rewinds to the exact starting row. An unlock stands, so a reconnect doesn't
    /// put the lock back.
    pub(crate) fn restore_lock(&mut self, undo: LockUndo) {
        if undo.unlock {
            return;
        }
        for (key, row) in undo.rows.into_iter().rev() {
            match row {
                Some(row) => self.locks.insert(key, row),
                None => self.locks.remove(&key),
            };
        }
        self.media_order = undo.media_order;
    }

    /// Records a rewrite rule (add or overwrite) for replay, returning the prior state for rollback
    /// if the frame was never sent (as [`apply_lock`]). An overwrite that changes the rule moves it
    /// to the end, as the box re-adds it. Re-sending the same rule keeps its place.
    pub(crate) fn apply_rewrite(&mut self, rule: StoredRewrite) -> RewriteUndo {
        let key = rule.key();
        let at = self.rewrites.iter().position(|r| r.key() == key);
        if let Some(i) = at
            && self.rewrites[i] == rule
        {
            return RewriteUndo {
                key,
                prior: Some((i, rule)),
            };
        }
        let prior = at.map(|i| (i, self.rewrites.remove(i)));
        self.rewrites.push(rule);
        RewriteUndo { key, prior }
    }

    /// Records a rewrite-rule removal. It stands even if its frame is never sent, so a reconnect
    /// doesn't put the rule back.
    pub(crate) fn remove_rewrite(&mut self, key: RewriteWireKey) {
        self.rewrites.retain(|r| r.key() != key);
    }

    /// Restores what an `apply_rewrite` changed, for a frame never sent: the rule returns to its
    /// place, or leaves if it had none.
    pub(crate) fn restore_rewrite(&mut self, undo: RewriteUndo) {
        self.rewrites.retain(|r| r.key() != undo.key);
        if let Some((i, rule)) = undo.prior {
            let at = i.min(self.rewrites.len());
            self.rewrites.insert(at, rule);
        }
    }

    /// Drops every held rewrite rule (the whole-table clear).
    pub(crate) fn clear_rewrites(&mut self) {
        self.rewrites.clear();
    }

    /// Every held rewrite rule, for reconnect and keepalive re-asserts.
    pub(crate) fn held_rewrites(&self) -> Vec<StoredRewrite> {
        self.rewrites.clone()
    }

    /// Whether this key is held, making a set an overwrite.
    pub(crate) fn holds_rewrite(&self, key: &RewriteWireKey) -> bool {
        self.rewrites.iter().any(|r| r.key() == *key)
    }

    /// Held rule count, against the box's ceiling.
    pub(crate) fn rewrite_count(&self) -> usize {
        self.rewrites.len()
    }

    /// Pool bytes the held rules take, less the rule under `key`: what the box counts before costing
    /// an add or overwrite of that key.
    pub(crate) fn rewrite_pool_used_except(&self, key: &RewriteWireKey) -> usize {
        self.rewrites
            .iter()
            .filter(|r| r.key() != *key)
            .map(|r| r.payload.len())
            .sum()
    }

    /// Records a transform (add or overwrite) for replay, returning what it overwrote. `payload` is
    /// `TRANSFORM`'s.
    pub(crate) fn apply_transform(
        &mut self,
        key: TransformWireKey,
        payload: Vec<u8>,
    ) -> Option<Vec<u8>> {
        self.transforms.insert(key, payload)
    }

    /// Records a transform removal, of both sides of 0 where the key has no sign. It stands even if its
    /// frame is never sent, as a rule's does.
    pub(crate) fn remove_transform(&mut self, (source, dest, side): TransformWireKey) {
        self.transforms
            .retain(|&(s, d, held), _| (s, d) != (source, dest) || (side != 0 && held != side));
    }

    /// Restores what an `apply_transform` overwrote, for a frame never sent.
    pub(crate) fn restore_transform(&mut self, key: TransformWireKey, prior: Option<Vec<u8>>) {
        restore_kept(&mut self.transforms, key, prior);
    }

    /// Drops every held transform (the whole-table clear).
    pub(crate) fn clear_transforms(&mut self) {
        self.transforms.clear();
    }

    /// Whether this key is held, making a set an overwrite.
    pub(crate) fn holds_transform(&self, key: TransformWireKey) -> bool {
        self.transforms.contains_key(&key)
    }

    /// Held transform count, against the box's ceiling.
    pub(crate) fn transform_count(&self) -> usize {
        self.transforms.len()
    }

    /// Every held transform, for reconnect and keepalive re-asserts.
    pub(crate) fn held_transforms(&self) -> Vec<Vec<u8>> {
        self.transforms.values().cloned().collect()
    }

    pub(crate) fn clear(&mut self) {
        // Link::catch_disconnect_all_locked tears catch down (drops the EventStream senders); the
        // firmware clears its catch table along with injection.
        self.overrides.clear();
        self.moves.clear();
        self.outputs.clear();
        self.locks.clear();
        self.media_order.clear();
        // `RESET` clears the box's rewrite table too (§3.14); keeping the copy would have the keepalive
        // re-assert the removed rules. Patches are configuration and stay.
        self.rewrites.clear();
        // Likewise the transform table (§3.15).
        self.transforms.clear();
        self.clip = ClipHeld::default();
        self.let_gos.clear();
    }

    pub(crate) fn let_go(&mut self, ty: FrameType, payload: &[u8]) {
        if !self.let_gos.iter().any(|(t, p)| *t == ty && p == payload) {
            self.let_gos.push_back((ty, payload.to_vec()));
        }
    }

    pub(crate) fn owes_let_gos(&self) -> bool {
        !self.let_gos.is_empty()
    }

    /// Catch table the box should hold (re-asserted on reconnect).
    pub(crate) fn set_catch(&mut self, filters: FilterSet) {
        self.catch = filters;
    }

    pub(crate) fn catch(&self) -> FilterSet {
        self.catch.clone()
    }

    /// Idle = nothing for the keepalive to keep; a catch subscription, rewrite rule or transform
    /// counts.
    pub(crate) fn is_idle(&self) -> bool {
        self.catch.is_empty()
            && self.overrides.is_empty()
            && self.moves.is_empty()
            && self.outputs.is_empty()
            && self.locks.is_empty()
            && self.rewrites.is_empty()
            && self.transforms.is_empty()
            && !self.clip.loaded
            && self.clip.settings == [0; 4]
            && self.clip.triggers.is_empty()
            && self.clip.packet_triggers.is_empty()
    }

    /// Every held momentary override as `(Usage, Action)`, for the reconnect reapply.
    pub(crate) fn held(&self) -> impl Iterator<Item = (Usage, Action)> + '_ {
        self.overrides.iter().filter_map(|(&(cls, id), ov)| {
            let action = ov.as_action()?;
            let class = Class::from_u8(cls)?;
            Some((Usage::new(class, id), action))
        })
    }

    // `(key, scale)` commands rebuilding every held row, for the reconnect reapply.
    pub(crate) fn held_locks(&self) -> Vec<(LockKey, i16)> {
        let button_count = self.button_count();
        let mut rows: Vec<(&(u8, u16), &Slots)> = self.locks.iter().collect();
        rows.sort_by_key(|((class, id), _)| (*class, self.media_rank(*class, *id), *id));
        rows.into_iter()
            .flat_map(|(&(class, id), row)| {
                let commands = row.commands();
                let ids: Vec<u16> = if class == LOCK_CLS_BTN && id == LOCK_ID_ALL {
                    (0..button_count).collect()
                } else {
                    vec![id]
                };
                ids.into_iter().flat_map(move |id| {
                    commands
                        .clone()
                        .into_iter()
                        .map(move |(dir, scale)| ((class, id, dir), scale))
                })
            })
            .collect()
    }

    // Rank of a media row's slot. The media blanket holds no slot and goes last; other classes all
    // rank 0 and sort by id.
    fn media_rank(&self, class: u8, id: u16) -> usize {
        if class != LOCK_CLS_MEDIA {
            return 0;
        }
        self.media_order
            .iter()
            .position(|&m| m == id)
            .unwrap_or(usize::MAX)
    }
}

// A granular media lock, the only class the box holds in a slot array. Its blanket is a separate flag.
fn is_media_slot(class: u8, id: u16) -> bool {
    class == LOCK_CLS_MEDIA && id != LOCK_ID_ALL
}
