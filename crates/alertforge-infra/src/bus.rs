//! A broadcast-channel event bus implementing [`EventSink`].
//!
//! Commands publish [`AlertEvent`]s here; the GraphQL subscription resolver
//! subscribes to receive a live stream. Publishing never blocks the command
//! path — lagging subscribers simply miss older events.

use tokio::sync::broadcast;
use tokio_stream::wrappers::BroadcastStream;

use alertforge_core::{AlertEvent, EventSink};

/// Fan-out event bus backed by a Tokio broadcast channel.
#[derive(Clone)]
pub struct BroadcastEventSink {
    tx: broadcast::Sender<AlertEvent>,
}

impl BroadcastEventSink {
    /// Creates a bus with the given channel capacity.
    #[must_use]
    pub fn new(capacity: usize) -> Self {
        let (tx, _rx) = broadcast::channel(capacity);
        Self { tx }
    }

    /// Returns a live stream of subsequent events.
    #[must_use]
    pub fn subscribe(&self) -> BroadcastStream<AlertEvent> {
        BroadcastStream::new(self.tx.subscribe())
    }
}

impl Default for BroadcastEventSink {
    fn default() -> Self {
        Self::new(1024)
    }
}

impl EventSink for BroadcastEventSink {
    fn publish(&self, event: AlertEvent) {
        metrics::counter!("alertforge_events_published_total", "kind" => event.kind()).increment(1);
        // Ignore send errors: no subscribers is a valid state.
        let _ = self.tx.send(event);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alertforge_types::RuleId;
    use tokio_stream::StreamExt;

    #[tokio::test]
    async fn delivers_to_subscriber() {
        let bus = BroadcastEventSink::new(8);
        let mut sub = bus.subscribe();
        bus.publish(AlertEvent::RuleDefined {
            rule_id: RuleId::new(),
            name: "x".into(),
        });
        let got = sub.next().await.unwrap().unwrap();
        assert_eq!(got.kind(), "RULE_DEFINED");
    }

    #[tokio::test]
    async fn publish_without_subscribers_is_ok() {
        let bus = BroadcastEventSink::new(8);
        bus.publish(AlertEvent::IncidentResolved {
            incident_id: alertforge_types::IncidentId::new(),
        });
    }
}
