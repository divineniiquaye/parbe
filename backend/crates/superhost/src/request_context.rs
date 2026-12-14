//! The request id and the per-request record the API's logging middleware attaches (OP-01; `api.md` §0).
//!
//! The middleware creates a [`RequestContext`] with the request id and passes it on as a request extension.
//! Only the `Actor` extractor records an organization, and only after its membership check passes, so an access
//! log line never names an organization the caller does not belong to.

use std::fmt;
use std::sync::{Arc, OnceLock};

use uuid::{Uuid, Version};

/// The id of one request: a UUID version 4, echoed in `X-Request-Id` and in error details.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RequestId(Uuid);

impl RequestId {
    #[must_use]
    pub fn generate() -> Self {
        Self(Uuid::new_v4())
    }

    /// The caller's id, when it is a UUID version 4. Anything else is replaced by a generated id.
    #[must_use]
    pub fn from_header(raw: &str) -> Option<Self> {
        let id = Uuid::parse_str(raw.trim()).ok()?;
        (id.get_version() == Some(Version::Random)).then_some(Self(id))
    }
}

impl fmt::Display for RequestId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

/// The request's id and, once known, its organization.
#[derive(Debug, Clone)]
pub struct RequestContext {
    id: RequestId,
    org: Arc<OnceLock<Uuid>>,
}

impl RequestContext {
    #[must_use]
    pub fn new(id: RequestId) -> Self {
        Self {
            id,
            org: Arc::new(OnceLock::new()),
        }
    }

    #[must_use]
    pub fn id(&self) -> RequestId {
        self.id
    }

    /// Keeps the first organization recorded for this request.
    pub fn record_org(&self, org: Uuid) {
        let _ = self.org.set(org);
    }

    #[must_use]
    pub fn org(&self) -> Option<Uuid> {
        self.org.get().copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_a_caller_id_only_when_it_is_a_uuid_v4() {
        let v4 = "3f0e7c52-9a1b-4c8e-8f2a-6b7d9e1c4a50";
        assert_eq!(
            RequestId::from_header(v4).map(|id| id.to_string()),
            Some(v4.to_owned())
        );
        assert_eq!(
            RequestId::from_header(&format!("  {v4}  ")).map(|id| id.to_string()),
            Some(v4.to_owned())
        );
        // A version 1 UUID, a non-UUID and an empty value are all replaced.
        assert!(RequestId::from_header("c232ab00-9414-11ec-b3c8-9e6bdeced846").is_none());
        assert!(RequestId::from_header("abc123").is_none());
        assert!(RequestId::from_header("").is_none());
    }

    #[test]
    fn generated_ids_are_uuid_v4() {
        let id = RequestId::generate().to_string();
        assert!(RequestId::from_header(&id).is_some(), "{id}");
    }

    #[test]
    fn keeps_the_first_org_recorded() {
        let ctx = RequestContext::new(RequestId::generate());
        assert_eq!(ctx.org(), None);
        let first = Uuid::new_v4();
        ctx.record_org(first);
        ctx.record_org(Uuid::new_v4());
        assert_eq!(ctx.org(), Some(first));
    }
}
