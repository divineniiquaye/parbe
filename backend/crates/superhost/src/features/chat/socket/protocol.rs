use serde::Serialize;
use serde_json::Value;
use uuid::Uuid;

use super::super::dto::ChatMessage;

pub const CLOSE_RECONNECT: u16 = 4000;
pub const CLOSE_BAD_FRAME: u16 = 4400;
pub const CLOSE_TICKET_INVALID: u16 = 4401;
pub const CLOSE_NOT_ALLOWED: u16 = 4403;
pub const CLOSE_AUTH_TIMEOUT: u16 = 4408;
pub const CLOSE_RATE_LIMITED: u16 = 4429;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClientFrame {
    Resume {
        after_seq: i64,
    },
    Watch {
        conversation_id: Uuid,
        after_seq: i64,
    },
    Unwatch,
    Ping,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct ResumeInput {
    #[serde(rename = "type")]
    _kind: String,
    after_seq: i64,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct WatchInput {
    #[serde(rename = "type")]
    _kind: String,
    conversation_id: Uuid,
    after_seq: i64,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TypeOnly {
    #[serde(rename = "type")]
    _kind: String,
}

pub fn parse_client_frame(text: &str) -> Result<ClientFrame, ()> {
    let value: Value = serde_json::from_str(text).map_err(|_| ())?;
    let kind = value
        .get("type")
        .and_then(Value::as_str)
        .ok_or(())?
        .to_owned();
    match kind.as_str() {
        "resume" => {
            let input: ResumeInput = serde_json::from_value(value).map_err(|_| ())?;
            Ok(ClientFrame::Resume {
                after_seq: input.after_seq,
            })
        }
        "watch" => {
            let input: WatchInput = serde_json::from_value(value).map_err(|_| ())?;
            Ok(ClientFrame::Watch {
                conversation_id: input.conversation_id,
                after_seq: input.after_seq,
            })
        }
        "unwatch" => {
            let _: TypeOnly = serde_json::from_value(value).map_err(|_| ())?;
            Ok(ClientFrame::Unwatch)
        }
        "ping" => {
            let _: TypeOnly = serde_json::from_value(value).map_err(|_| ())?;
            Ok(ClientFrame::Ping)
        }
        _ => Err(()),
    }
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct AuthInput {
    #[serde(rename = "type")]
    _kind: String,
    ticket: String,
}

pub fn parse_auth_frame(text: &str) -> Option<String> {
    let value: Value = serde_json::from_str(text).ok()?;
    if value.get("type").and_then(Value::as_str) != Some("auth") {
        return None;
    }
    let input: AuthInput = serde_json::from_value(value).ok()?;
    Some(input.ticket)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VisitorConversationEvent {
    pub id: Uuid,
    pub status: String,
    pub contact: Option<super::super::dto::VisitorContact>,
    pub waiting: bool,
    pub last_seq: i32,
}

#[derive(Debug, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ServerFrame {
    #[serde(rename_all = "camelCase")]
    Ready {
        role: &'static str,
        heartbeat_seconds: u64,
        max_lifetime_seconds: u64,
    },
    #[serde(rename_all = "camelCase")]
    Message {
        conversation_id: Uuid,
        message: ChatMessage,
    },
    Conversation {
        conversation: Value,
    },
    Summary {
        waiting: i64,
        open: i64,
    },
    Pong,
    Error {
        code: &'static str,
        message: &'static str,
    },
}

impl ServerFrame {
    pub fn text(&self) -> String {
        serde_json::to_string(self).unwrap_or_else(|_| "{}".to_owned())
    }
}

pub fn error_frame(code: &'static str, message: &'static str) -> ServerFrame {
    ServerFrame::Error { code, message }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_each_client_frame_and_rejects_extras() {
        assert_eq!(
            parse_client_frame(r#"{"type":"resume","afterSeq":12}"#).unwrap(),
            ClientFrame::Resume { after_seq: 12 }
        );
        let id = Uuid::new_v4();
        assert_eq!(
            parse_client_frame(&format!(
                r#"{{"type":"watch","conversationId":"{id}","afterSeq":4}}"#
            ))
            .unwrap(),
            ClientFrame::Watch {
                conversation_id: id,
                after_seq: 4
            }
        );
        assert_eq!(
            parse_client_frame(r#"{"type":"unwatch"}"#).unwrap(),
            ClientFrame::Unwatch
        );
        assert_eq!(
            parse_client_frame(r#"{"type":"ping"}"#).unwrap(),
            ClientFrame::Ping
        );
        // Unknown type, unknown key, invalid json, missing field, wrong casing.
        assert!(parse_client_frame(r#"{"type":"nope"}"#).is_err());
        assert!(parse_client_frame(r#"{"type":"ping","extra":1}"#).is_err());
        assert!(parse_client_frame("not json").is_err());
        assert!(parse_client_frame(r#"{"type":"resume"}"#).is_err());
        assert!(parse_client_frame(r#"{"type":"resume","after_seq":1}"#).is_err());
    }

    #[test]
    fn the_auth_frame_is_taken_only_as_the_first_frame() {
        assert_eq!(
            parse_auth_frame(r#"{"type":"auth","ticket":"abc"}"#).as_deref(),
            Some("abc")
        );
        assert_eq!(parse_auth_frame(r#"{"type":"ping"}"#), None);
        assert_eq!(parse_auth_frame(r#"{"type":"auth"}"#), None);
        assert_eq!(
            parse_auth_frame(r#"{"type":"auth","ticket":"abc","x":1}"#),
            None
        );
        assert_eq!(parse_auth_frame("not json"), None);
    }

    #[test]
    fn server_frames_use_the_contract_field_names() {
        let ready = ServerFrame::Ready {
            role: "visitor",
            heartbeat_seconds: 25,
            max_lifetime_seconds: 270,
        }
        .text();
        assert_eq!(
            ready,
            r#"{"type":"ready","role":"visitor","heartbeatSeconds":25,"maxLifetimeSeconds":270}"#
        );
        assert_eq!(
            ServerFrame::Summary {
                waiting: 3,
                open: 7
            }
            .text(),
            r#"{"type":"summary","waiting":3,"open":7}"#
        );
        assert_eq!(ServerFrame::Pong.text(), r#"{"type":"pong"}"#);
        assert_eq!(
            error_frame("bad_frame", "…").text(),
            r#"{"type":"error","code":"bad_frame","message":"…"}"#
        );
    }
}
