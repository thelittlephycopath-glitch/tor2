//! Bounded in-memory diagnostic event journal mirrored from the Kotlin layer.
//!
//! It deliberately does not persist events or accept free-form payloads. Persistence requires a
//! reviewed encrypted-storage design and an explicit retention policy.

use std::collections::VecDeque;

/// Where an autonomy event came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AutonomyEventSource {
    VpnService,
    NetworkMonitor,
    LeakChecker,
    ResourceMonitor,
    PolicyEngine,
    Test,
}

/// Coarse privacy-minimised event kinds. No hostname, IP, SSID, package name, destination,
/// query, app content, account, or free-form detail is representable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AutonomyEventType {
    ServiceCreated,
    TunnelStartRequested,
    TunnelBootstrapping,
    TunnelReady,
    TunnelFailed,
    TunnelStopped,
    ConnectionFailed,
    BridgeAttemptSucceeded,
    BridgeAttemptFailed,
    DnsConfigurationConflict,
    DnsConfigurationCleared,
    NetworkConnectivityLost,
    NetworkConnectivityRestored,
    NetworkMonitorUnavailable,
    DnsHijackSuspected,
    DnsHijackCleared,
    TlsInterceptionSuspected,
    TlsInterceptionCleared,
    CaptivePortalDetected,
    CaptivePortalCleared,
    LeakCheckStarted,
    LeakCheckPassed,
    LeakCheckFailed,
    LowBattery,
    LowDataBudget,
    ResourceMonitorUnavailable,
    ServiceStopped,
}

/// Privacy-minimised event record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AutonomyEvent {
    pub event_type: AutonomyEventType,
    pub source: AutonomyEventSource,
    pub elapsed_realtime_millis: u64,
    pub sequence: u64,
}

impl AutonomyEvent {
    pub fn new(
        event_type: AutonomyEventType,
        source: AutonomyEventSource,
        elapsed_realtime_millis: u64,
    ) -> Self {
        Self {
            event_type,
            source,
            elapsed_realtime_millis,
            sequence: 0,
        }
    }
}

/// Bounded in-memory journal with monotonic sequence numbers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AutonomyEventJournal {
    events: VecDeque<AutonomyEvent>,
    capacity: usize,
    next_sequence: u64,
}

/// Error returned when a journal capacity is outside the allowed range.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JournalCapacityError {
    OutOfRange,
}

impl AutonomyEventJournal {
    pub const MIN_CAPACITY: usize = 1;
    pub const MAX_CAPACITY: usize = 4096;

    /// Returns an error unless `capacity` is in `1..=4096`, matching the Kotlin constructor.
    pub fn new(capacity: usize) -> Result<Self, JournalCapacityError> {
        if !(Self::MIN_CAPACITY..=Self::MAX_CAPACITY).contains(&capacity) {
            return Err(JournalCapacityError::OutOfRange);
        }
        Ok(Self {
            events: VecDeque::with_capacity(capacity),
            capacity,
            next_sequence: 1,
        })
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// Records an event, assigning the next monotonic sequence number and evicting the oldest
    /// event when the journal is full. Returns the sequenced event.
    pub fn record(&mut self, event: AutonomyEvent) -> AutonomyEvent {
        let sequenced = AutonomyEvent {
            sequence: self.next_sequence,
            ..event
        };
        self.next_sequence = self.next_sequence.saturating_add(1);
        if self.events.len() >= self.capacity {
            self.events.pop_front();
        }
        self.events.push_back(sequenced);
        sequenced
    }

    pub fn snapshot(&self) -> Vec<AutonomyEvent> {
        self.events.iter().copied().collect()
    }

    pub fn clear(&mut self) {
        self.events.clear();
    }

    pub fn size(&self) -> usize {
        self.events.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(event_type: AutonomyEventType, elapsed_realtime_millis: u64) -> AutonomyEvent {
        AutonomyEvent::new(
            event_type,
            AutonomyEventSource::VpnService,
            elapsed_realtime_millis,
        )
    }

    #[test]
    fn journal_remains_bounded_and_keeps_sequence_monotonic_after_eviction() {
        let mut journal = AutonomyEventJournal::new(2).expect("valid capacity");
        let first = journal.record(event(AutonomyEventType::ServiceCreated, 1));
        let second = journal.record(event(AutonomyEventType::TunnelStartRequested, 2));
        let third = journal.record(event(AutonomyEventType::TunnelReady, 3));

        assert_eq!(first.sequence, 1);
        assert_eq!(second.sequence, 2);
        assert_eq!(third.sequence, 3);
        assert_eq!(journal.size(), 2);
        assert_eq!(journal.capacity(), 2);
        let snapshot = journal.snapshot();
        assert_eq!(snapshot.len(), 2);
        assert_eq!(
            snapshot[0].event_type,
            AutonomyEventType::TunnelStartRequested
        );
        assert_eq!(snapshot[0].sequence, 2);
        assert_eq!(snapshot[1].event_type, AutonomyEventType::TunnelReady);
        assert_eq!(snapshot[1].sequence, 3);
    }

    #[test]
    fn journal_ignores_caller_supplied_sequence_and_assigns_its_own() {
        let mut journal = AutonomyEventJournal::new(4).expect("valid capacity");
        let mut supplied = event(AutonomyEventType::TunnelFailed, 5);
        supplied.sequence = 99;
        let recorded = journal.record(supplied);
        assert_eq!(recorded.sequence, 1);
        assert_eq!(journal.snapshot()[0].sequence, 1);
    }

    #[test]
    fn clear_empties_events_but_not_the_sequence_counter() {
        let mut journal = AutonomyEventJournal::new(3).expect("valid capacity");
        journal.record(event(AutonomyEventType::ServiceCreated, 1));
        journal.record(event(AutonomyEventType::ServiceStopped, 2));
        journal.clear();
        assert_eq!(journal.size(), 0);
        assert!(journal.snapshot().is_empty());
        let next = journal.record(event(AutonomyEventType::ServiceCreated, 3));
        assert_eq!(next.sequence, 3);
    }

    #[test]
    fn rejects_capacities_outside_the_allowed_range() {
        assert_eq!(
            AutonomyEventJournal::new(0),
            Err(JournalCapacityError::OutOfRange)
        );
        assert_eq!(
            AutonomyEventJournal::new(4097),
            Err(JournalCapacityError::OutOfRange)
        );
        assert!(AutonomyEventJournal::new(1).is_ok());
        assert!(AutonomyEventJournal::new(4096).is_ok());
    }

    #[test]
    fn pinned_to_kotlin_event_journal_vectors() {
        // Pinned cross-language vectors: AutonomyEventJournalTest uses the same inputs and
        // expected outcomes.
        let mut journal = AutonomyEventJournal::new(2).expect("valid capacity");
        journal.record(event(AutonomyEventType::ServiceCreated, 1));
        journal.record(event(AutonomyEventType::TunnelStartRequested, 2));
        journal.record(event(AutonomyEventType::TunnelReady, 3));
        let snapshot = journal.snapshot();
        assert_eq!(snapshot.len(), 2);
        assert_eq!(
            snapshot[0].event_type,
            AutonomyEventType::TunnelStartRequested
        );
        assert_eq!(snapshot[1].event_type, AutonomyEventType::TunnelReady);
        assert_eq!(snapshot[0].sequence, 2);
        assert_eq!(snapshot[1].sequence, 3);
    }
}
