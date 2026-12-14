use std::collections::BTreeMap;
use std::fmt;

use serde_json::{Map, Value, json};

pub mod code {
    pub const VALIDATION_ERROR: &str = "VALIDATION_ERROR";
    pub const UNAUTHENTICATED: &str = "UNAUTHENTICATED";
    pub const FORBIDDEN: &str = "FORBIDDEN";
    pub const NOT_FOUND: &str = "NOT_FOUND";
    pub const CONFLICT: &str = "CONFLICT";
    pub const CALENDAR_CONFLICT: &str = "CALENDAR_CONFLICT";
    pub const BUSINESS_RULE: &str = "BUSINESS_RULE";
    pub const UPSTREAM_ERROR: &str = "UPSTREAM_ERROR";
    pub const INTERNAL_ERROR: &str = "INTERNAL_ERROR";
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiError {
    pub status: u16,
    pub code: &'static str,
    pub message: String,
    pub details: Option<Value>,
}

impl ApiError {
    pub fn new(status: u16, code: &'static str, message: impl Into<String>) -> Self {
        Self {
            status,
            code,
            message: message.into(),
            details: None,
        }
    }

    pub fn with_details(mut self, details: Value) -> Self {
        self.details = Some(details);
        self
    }

    pub fn validation(message: impl Into<String>) -> Self {
        Self::new(400, code::VALIDATION_ERROR, message)
    }

    pub fn fields(fields: FieldErrors) -> Self {
        Self::new(400, code::VALIDATION_ERROR, "Some fields are invalid.")
            .with_details(json!({ "fields": fields.into_value() }))
    }

    pub fn unauthenticated() -> Self {
        Self::new(401, code::UNAUTHENTICATED, "Sign in to continue.")
    }

    pub fn forbidden() -> Self {
        Self::new(403, code::FORBIDDEN, "Your role cannot do this.")
    }

    pub fn not_found() -> Self {
        Self::new(404, code::NOT_FOUND, "Not found.")
    }

    pub fn conflict(message: impl Into<String>) -> Self {
        Self::new(409, code::CONFLICT, message)
    }

    pub fn calendar_conflict(conflicts: Value) -> Self {
        Self::new(
            409,
            code::CALENDAR_CONFLICT,
            "These dates overlap an existing reservation.",
        )
        .with_details(json!({ "conflicts": conflicts }))
    }

    pub fn business_rule(rule: &'static str, message: impl Into<String>) -> Self {
        Self::new(422, code::BUSINESS_RULE, message).with_details(json!({ "rule": rule }))
    }

    pub fn upstream(message: impl Into<String>) -> Self {
        Self::new(502, code::UPSTREAM_ERROR, message)
    }

    pub fn internal() -> Self {
        Self::new(500, code::INTERNAL_ERROR, "Something went wrong.")
    }

    pub fn envelope(&self) -> Value {
        let mut inner = Map::new();
        inner.insert("code".into(), json!(self.code));
        inner.insert("message".into(), json!(self.message));
        if let Some(details) = &self.details {
            let empty = details.as_object().is_some_and(Map::is_empty);
            if !empty {
                inner.insert("details".into(), details.clone());
            }
        }
        json!({ "error": Value::Object(inner) })
    }
}

impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for ApiError {}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct FieldErrors(BTreeMap<String, String>);

impl FieldErrors {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add(&mut self, field: &str, reason: impl Into<String>) {
        self.0
            .entry(field.to_owned())
            .or_insert_with(|| reason.into());
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn into_result(self) -> Result<(), ApiError> {
        if self.is_empty() {
            Ok(())
        } else {
            Err(ApiError::fields(self))
        }
    }

    fn into_value(self) -> Value {
        json!(self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn envelope_omits_empty_details() {
        let body = ApiError::forbidden().envelope();
        assert_eq!(body["error"]["code"], "FORBIDDEN");
        assert!(body["error"].get("details").is_none());
    }

    #[test]
    fn field_errors_render_under_details_fields() {
        let mut fields = FieldErrors::new();
        fields.add("checkIn", "invalid date");
        let body = ApiError::fields(fields).envelope();
        assert_eq!(body["error"]["code"], "VALIDATION_ERROR");
        assert_eq!(
            body["error"]["details"]["fields"]["checkIn"],
            "invalid date"
        );
    }

    #[test]
    fn business_rule_carries_rule_name() {
        let err = ApiError::business_rule("last_owner", "An organization needs an owner.");
        assert_eq!(err.status, 422);
        assert_eq!(err.details.unwrap()["rule"], "last_owner");
    }

    #[test]
    fn into_result_is_ok_when_empty() {
        assert!(FieldErrors::new().into_result().is_ok());
    }
}
