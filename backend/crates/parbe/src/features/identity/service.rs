use sqlx::PgPool;

use super::dto::{MeView, MembershipView, OnboardingView, user_view};
use super::repo;
use crate::auth::AuthUser;
use crate::error::AppError;
use crate::features::orgs;

// Invitations are matched on a verified email only, so an unverified address sees and accepts none.
pub async fn me(db: &PgPool, user: &AuthUser) -> Result<MeView, AppError> {
    let memberships = repo::memberships(db, user.user_id).await?;
    let pending_invitations = if user.email_verified {
        repo::pending_invitation_count(db, &user.email.to_lowercase()).await?
    } else {
        0
    };
    Ok(MeView {
        user: user_view(user),
        memberships: memberships
            .into_iter()
            .map(|m| MembershipView {
                org_id: m.org_id,
                org_name: m.org_name,
                role: m.role,
            })
            .collect(),
        pending_invitations,
    })
}

pub async fn onboard(db: &PgPool, user: &AuthUser) -> Result<OnboardingView, AppError> {
    if user.email_verified {
        let mut tx = db.begin().await?;
        orgs::service::accept_pending_invitations(
            &mut tx,
            user.user_id,
            &user.email.to_lowercase(),
        )
        .await?;
        tx.commit().await?;
    }
    let me = me(db, user).await?;
    Ok(OnboardingView { me })
}
