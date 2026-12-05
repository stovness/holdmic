//! Pure push-to-talk policy.
//!
//! Which microphones are live is a function of the enabled switch, the set of
//! held shortcuts and each shortcut's microphone selection. Release delays are
//! tracked per source, so letting go of one shortcut does not cut a microphone
//! that another held shortcut still needs.

use std::collections::{HashMap, HashSet};

use crate::config::Bind;

/// Default hold-off after the key is released, in milliseconds.
pub const DEFAULT_RELEASE_DELAY_MS: u32 = 150;
/// Upper bound for the release delay.
pub const MAX_RELEASE_DELAY_MS: u32 = 1000;

/// True when the source should be live right now.
///
/// A source is live while push-to-talk is off, or while any held shortcut
/// covers it.
pub fn source_is_live(
    enabled: bool,
    held: &HashSet<String>,
    binds: &[Bind],
    source: &str,
) -> bool {
    if !enabled {
        return true;
    }
    binds
        .iter()
        .any(|bind| held.contains(&bind.id) && bind.mics.covers(source))
}

/// Per-source release deadlines.
#[derive(Debug, Default, Clone)]
pub struct ReleaseTimers {
    deadlines: HashMap<String, u64>,
}

impl ReleaseTimers {
    pub fn new() -> Self {
        Self::default()
    }

    /// Mute this source at `at_ms` unless something holds it again first.
    pub fn schedule(&mut self, source: &str, at_ms: u64) {
        self.deadlines.insert(source.to_string(), at_ms);
    }

    pub fn cancel(&mut self, source: &str) {
        self.deadlines.remove(source);
    }

    pub fn has(&self, source: &str) -> bool {
        self.deadlines.contains_key(source)
    }

    /// Earliest pending deadline, for the engine's timer.
    pub fn next_deadline(&self) -> Option<u64> {
        self.deadlines.values().copied().min()
    }

    /// Sources whose deadline has passed; they are removed from the timer.
    pub fn due(&mut self, now_ms: u64) -> Vec<String> {
        let due: Vec<String> = self
            .deadlines
            .iter()
            .filter(|(_, at)| **at <= now_ms)
            .map(|(source, _)| source.clone())
            .collect();
        for source in &due {
            self.deadlines.remove(source);
        }
        due
    }

    /// Forget sources that are gone from the server.
    pub fn retain(&mut self, keep: &HashSet<String>) {
        self.deadlines.retain(|source, _| keep.contains(source));
    }
}
