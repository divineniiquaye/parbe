use sqlx::PgPool;

use super::dto::{GuestMeView, MeView, MembershipView, OnboardingView, guest_me_view, user_view};
use super::repo;
use crate::auth::{AuthUser, GuestUser};
use crate::error::AppError;
use crate::features::orgs;

pub async fn me(db: &PgPool, user: &AuthUser) -> Result<MeView, AppError> {
    let memberships = repo::storefront_memberships(db, user.user_id).await?;
    // Invitations are only visible to a verified email or phone, so an unverified caller sees none.
    let pending_invitations = if user.email_verified || user.phone_verified {
        repo::pending_invitation_count(
            db,
            &user.email,
            user.email_verified,
            user.phone.as_deref(),
            user.phone_verified,
        )
        .await?
    } else {
        0
    };
    Ok(MeView {
        user: user_view(user),
        is_staff: !memberships.is_empty(),
        memberships: memberships
            .into_iter()
            .map(|m| MembershipView {
                org_id: m.org_id,
                org_name: m.org_name,
                role: m.role,
                is_personal: m.is_personal,
            })
            .collect(),
        pending_invitations,
    })
}

pub async fn onboard(db: &PgPool, user: &AuthUser) -> Result<OnboardingView, AppError> {
    if user.email_verified || user.phone_verified {
        let mut tx = db.begin().await?;
        orgs::service::accept_pending_invitations(
            &mut tx,
            user.user_id,
            &user.email,
            user.email_verified,
            user.phone.as_deref(),
            user.phone_verified,
        )
        .await?;
        tx.commit().await?;
    }

    let me = me(db, user).await?;
    Ok(OnboardingView {
        me,
        created_org_id: None,
    })
}

pub async fn guest_me(db: &PgPool, guest: &GuestUser) -> Result<GuestMeView, AppError> {
    let open_requests = match orgs::service::storefront_org_id(db).await? {
        Some(org_id) => repo::open_request_count(db, org_id, guest.user_id).await?,
        None => 0,
    };
    Ok(guest_me_view(guest, open_requests))
}
