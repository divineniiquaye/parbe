use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::auth::{AuthUser, GuestUser};
use crate::enums::MemberRole;
use crate::features::notifications::recipient::is_placeholder;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UserView {
    pub id: Uuid,
    pub auth_user_id: String,
    pub email: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MembershipView {
    pub org_id: Uuid,
    pub org_name: String,
    pub role: MemberRole,
    pub is_personal: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MeView {
    pub user: UserView,
    pub memberships: Vec<MembershipView>,
    pub pending_invitations: i64,
    pub is_staff: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OnboardingView {
    #[serde(flatten)]
    pub me: MeView,
    pub created_org_id: Option<Uuid>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OnboardingInput {
    #[serde(rename = "orgName")]
    _org_name: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GuestMeView {
    pub user_id: Uuid,
    pub name: String,
    pub email: Option<String>,
    pub email_verified: bool,
    pub phone: Option<String>,
    pub phone_verified: bool,
    pub open_requests: i64,
}

pub fn user_view(user: &AuthUser) -> UserView {
    UserView {
        id: user.user_id,
        auth_user_id: user.auth_user_id.clone(),
        email: user.email.clone(),
        name: user.name.clone(),
    }
}

pub fn guest_me_view(guest: &GuestUser, open_requests: i64) -> GuestMeView {
    let email = (!is_placeholder(&guest.email)).then(|| guest.email.clone());
    GuestMeView {
        user_id: guest.user_id,
        name: guest.name.clone(),
        // An address that is not reported cannot be reported as verified.
        email_verified: email.is_some() && guest.email_verified,
        email,
        phone: guest.phone.clone(),
        phone_verified: guest.phone_verified,
        open_requests,
    }
}
