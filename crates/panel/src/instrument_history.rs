//! Bounded, per-instrument undo histories on the UI thread. Projects retain the references.
use music::Performance;
use std::collections::{BTreeMap, VecDeque};

pub(super) use music::project::InstrumentState;

struct Edits {
    current: InstrumentState,
    previous: VecDeque<InstrumentState>,
    next: Vec<InstrumentState>,
}

impl Edits {
    fn new(current: InstrumentState) -> Self {
        Self {
            current,
            previous: VecDeque::new(),
            next: Vec::new(),
        }
    }
}

pub(super) struct History {
    pub(super) references: BTreeMap<u8, InstrumentState>,
    edits: BTreeMap<usize, Edits>,
    voice: usize,
}

impl History {
    pub fn new(voice: usize) -> Self {
        Self {
            references: Default::default(),
            edits: Default::default(),
            voice,
        }
    }

    pub fn begin(&mut self, sound: &Performance, voice: usize) {
        self.voice = voice;
        // A preset or another operation may have replaced the phrase outside the editor.
        if self
            .edits
            .get(&voice)
            .is_some_and(|e| e.current != InstrumentState::capture(sound, voice))
        {
            self.edits.remove(&voice);
        }
    }

    pub fn commit(&mut self, sound: &Performance) {
        self.references.insert(
            self.voice as u8 + 1,
            InstrumentState::capture(sound, self.voice),
        );
        self.edits.remove(&self.voice);
    }

    pub fn record(&mut self, before: InstrumentState, sound: &Performance) {
        self.record_for(self.voice, before, sound);
    }

    pub fn record_for(&mut self, voice: usize, before: InstrumentState, sound: &Performance) {
        let current = InstrumentState::capture(sound, voice);
        if before == current {
            return;
        }
        self.references.entry(voice as u8 + 1).or_insert(before);
        let edits = self
            .edits
            .entry(voice)
            .or_insert_with(|| Edits::new(before));
        if edits.current != before {
            edits.previous.clear();
        }
        if edits.previous.len() == 64 {
            edits.previous.pop_front();
        }
        edits.previous.push_back(before);
        edits.next.clear();
        edits.current = current;
    }

    pub fn undo(&mut self, sound: &mut Performance) -> &'static str {
        self.begin(sound, self.voice);
        if let Some(edits) = self.edits.get_mut(&self.voice)
            && let Some(last) = edits.previous.pop_back()
        {
            edits.next.push(edits.current);
            edits.current = last;
            last.restore(sound, self.voice);
            "Undone"
        } else {
            "Nothing to undo"
        }
    }

    pub fn redo(&mut self, sound: &mut Performance) -> &'static str {
        self.begin(sound, self.voice);
        if let Some(edits) = self.edits.get_mut(&self.voice)
            && let Some(next) = edits.next.pop()
        {
            edits.previous.push_back(edits.current);
            edits.current = next;
            next.restore(sound, self.voice);
            "Redone"
        } else {
            "Nothing to redo"
        }
    }

    pub fn revert(&mut self, sound: &mut Performance) {
        if let Some(reference) = self.references.get(&(self.voice as u8 + 1)) {
            let before = InstrumentState::capture(sound, self.voice);
            reference.restore(sound, self.voice);
            self.record(before, sound);
        }
    }
}
