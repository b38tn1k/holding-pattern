//! Schedule adapter events on the receiver's audio frame clock.
const SOURCES: usize = 16;
pub const CAPACITY: usize = 256;

struct Clock<S> {
    source: S,
    origin: u64,
    local: u64,
    latest: u64,
    applied: Option<u64>,
    last_seen: u64,
}

struct Event<E> {
    clock: Option<usize>,
    source_frame: u64,
    due: u64,
    value: E,
}

/// Fixed storage allocated before playback. Poll at the start of each DSP block.
pub struct InputTimeline<S, E> {
    clocks: Vec<Clock<S>>,
    events: Vec<Event<E>>,
}

impl<S: Eq, E> Default for InputTimeline<S, E> {
    fn default() -> Self {
        Self {
            clocks: Vec::with_capacity(SOURCES),
            events: Vec::with_capacity(CAPACITY),
        }
    }
}

impl<S: Eq, E> InputTimeline<S, E> {
    /// A sender's first frame anchors its timeline at the current receiver frame.
    /// A new frame zero cancels queued events from that sender's previous run.
    pub fn schedule(
        &mut self,
        source: S,
        frame: u64,
        now: u64,
        value: E,
        mut cancel: impl FnMut(E),
    ) -> Result<(), E> {
        let new_clock = Clock {
            source,
            origin: frame,
            local: now,
            latest: frame,
            applied: None,
            last_seen: now,
        };
        let index = if let Some(i) = self
            .clocks
            .iter()
            .position(|c| c.source == new_clock.source)
        {
            if frame == 0 && self.clocks[i].latest > 0 {
                // Preserve ordering of all other senders. Return canceled handles to the caller.
                for event in self.events.extract_if(.., |e| e.clock == Some(i)) {
                    cancel(event.value);
                }
                self.clocks[i] = new_clock;
            }
            i
        } else if self.events.len() == CAPACITY {
            return Err(value);
        } else if self.clocks.len() < SOURCES {
            self.clocks.push(new_clock);
            self.clocks.len() - 1
        } else {
            let idle = self
                .clocks
                .iter()
                .enumerate()
                .filter(|(i, _)| !self.events.iter().any(|e| e.clock == Some(*i)))
                .min_by_key(|(_, c)| c.last_seen);
            let Some((i, _)) = idle else {
                return Err(value);
            };
            self.clocks[i] = new_clock;
            i
        };
        let clock = &mut self.clocks[index];
        if self.events.len() == CAPACITY
            || frame < clock.origin
            || clock.applied.is_some_and(|last| frame < last)
        {
            return Err(value);
        }
        clock.last_seen = now;
        clock.latest = clock.latest.max(frame);
        let due = clock
            .local
            .saturating_add(frame.saturating_sub(clock.origin));
        self.insert(Some(index), frame, due, value);
        Ok(())
    }

    pub fn immediate(&mut self, now: u64, value: E) -> Result<(), E> {
        if self.events.len() == CAPACITY {
            return Err(value);
        }
        self.insert(None, 0, now, value);
        Ok(())
    }

    fn insert(&mut self, clock: Option<usize>, frame: u64, due: u64, value: E) {
        // Earliest deadline at the end. Ties retain arrival order.
        let at = self.events.partition_point(|e| e.due > due);
        self.events.insert(
            at,
            Event {
                clock,
                source_frame: frame,
                due,
                value,
            },
        );
    }

    pub fn pop_due(&mut self, now: u64) -> Option<E> {
        if self.events.last()?.due > now {
            return None;
        }
        let event = self.events.pop()?;
        if let Some(i) = event.clock {
            self.clocks[i].applied = Some(event.source_frame);
        }
        Some(event.value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interleaved_clocks_keep_frame_spacing_and_stable_simultaneous_events() {
        let mut timeline = InputTimeline::default();
        for (source, frame, now, value) in [
            (1, 48000, 24, 1),
            (2, 1000, 72, 2),
            (1, 48120, 72, 3),
            (1, 48060, 72, 4),
            (2, 1072, 96, 5),
        ] {
            timeline
                .schedule(source, frame, now, value, |_| unreachable!())
                .unwrap();
        }
        for (now, value) in [(24, 1), (72, 2), (96, 4), (144, 3), (144, 5)] {
            assert_eq!(timeline.pop_due(now), Some(value));
        }
        assert_eq!(
            timeline.schedule(1, 48110, 168, 6, |_| unreachable!()),
            Err(6)
        );
    }

    #[test]
    fn restart_releases_only_that_senders_pending_events_even_at_capacity() {
        let mut timeline = InputTimeline::default();
        timeline.schedule(1, 42, 0, 1, |_| unreachable!()).unwrap();
        for n in 1..CAPACITY {
            timeline
                .schedule(2, n as u64, 24, 2, |_| unreachable!())
                .unwrap();
        }
        assert_eq!(timeline.schedule(2, 256, 48, 3, |_| unreachable!()), Err(3));
        let mut canceled = 0;
        timeline
            .schedule(2, 0, 48, 4, |v| {
                assert_eq!(v, 2);
                canceled += 1;
            })
            .unwrap();
        assert_eq!(canceled, CAPACITY - 1);
        assert_eq!(timeline.pop_due(24), Some(1));
        assert_eq!(timeline.pop_due(47), None);
        assert_eq!(timeline.pop_due(48), Some(4));
        assert_eq!(timeline.pop_due(48000), None);
    }
}
