use std::time::Duration;

use serde::Deserialize;
use sqlx::postgres::PgListener;
use tokio::sync::{broadcast, watch};
use tokio::task::JoinHandle;
use uuid::Uuid;

pub const CHANNEL: &str = "chat_events";
const RETRY_MIN: Duration = Duration::from_secs(1);
const RETRY_MAX: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChatEvent {
    Message {
        org: Uuid,
        conversation: Uuid,
        seq: i32,
    },
    Conversation {
        org: Uuid,
        conversation: Uuid,
    },
}

#[derive(Deserialize)]
struct Payload {
    o: Uuid,
    c: Uuid,
    #[serde(default)]
    s: Option<i32>,
    k: String,
}

fn parse(payload: &str) -> Option<ChatEvent> {
    let value: Payload = serde_json::from_str(payload).ok()?;
    match value.k.as_str() {
        "message" => Some(ChatEvent::Message {
            org: value.o,
            conversation: value.c,
            seq: value.s?,
        }),
        "conversation" => Some(ChatEvent::Conversation {
            org: value.o,
            conversation: value.c,
        }),
        _ => None,
    }
}

pub fn spawn(
    url: String,
    events: broadcast::Sender<ChatEvent>,
    ready: watch::Sender<bool>,
) -> JoinHandle<()> {
    tokio::spawn(run(url, events, ready))
}

async fn run(url: String, events: broadcast::Sender<ChatEvent>, ready: watch::Sender<bool>) {
    let mut backoff = RETRY_MIN;
    loop {
        match PgListener::connect(&url).await {
            Ok(mut listener) => match listener.listen(CHANNEL).await {
                Ok(()) => {
                    backoff = RETRY_MIN;
                    ready.send_replace(true);
                    loop {
                        match listener.recv().await {
                            Ok(notification) => {
                                if let Some(event) = parse(notification.payload()) {
                                    // No receivers is normal: the listener outlives its sockets by
                                    // the idle grace period.
                                    let _ = events.send(event);
                                }
                            }
                            Err(err) => {
                                tracing::warn!(
                                    error = %err,
                                    "chat listener lost its connection; reconnecting"
                                );
                                break;
                            }
                        }
                    }
                }
                Err(err) => {
                    tracing::warn!(error = %err, "chat listener could not subscribe; retrying");
                }
            },
            Err(err) => {
                tracing::warn!(error = %err, "chat listener could not connect; retrying");
            }
        }
        tokio::time::sleep(backoff).await;
        backoff = (backoff * 2).min(RETRY_MAX);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_ids_are_read_from_a_payload() {
        let org = Uuid::new_v4();
        let conversation = Uuid::new_v4();
        let message = format!(r#"{{"o":"{org}","c":"{conversation}","s":7,"k":"message"}}"#);
        assert_eq!(
            parse(&message),
            Some(ChatEvent::Message {
                org,
                conversation,
                seq: 7
            })
        );
        let changed = format!(r#"{{"o":"{org}","c":"{conversation}","k":"conversation"}}"#);
        assert_eq!(
            parse(&changed),
            Some(ChatEvent::Conversation { org, conversation })
        );
        // A message without a sequence, an unknown kind, malformed JSON and extra fields used to
        // smuggle content are all dropped.
        assert_eq!(
            parse(&format!(
                r#"{{"o":"{org}","c":"{conversation}","k":"message"}}"#
            )),
            None
        );
        assert_eq!(
            parse(&format!(
                r#"{{"o":"{org}","c":"{conversation}","k":"nope"}}"#
            )),
            None
        );
        assert_eq!(parse("not json"), None);
        assert_eq!(parse(r#"{"o":"nope"}"#), None);
    }
}
