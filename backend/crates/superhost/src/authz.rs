use sqlx::PgExecutor;
use superhost_domain::ApiError;
use uuid::Uuid;

use crate::auth::{Actor, repo};
use crate::enums::MemberRole;
use crate::error::AppError;

pub fn require_role(actor: &Actor, allowed: &[MemberRole]) -> Result<(), AppError> {
    if allowed.contains(&actor.role) {
        Ok(())
    } else {
        Err(ApiError::forbidden().into())
    }
}

pub fn is_owner_or_manager(role: MemberRole) -> bool {
    matches!(
        role,
        MemberRole::Owner | MemberRole::Admin | MemberRole::Manager
    )
}

pub async fn can_view_property_secrets(
    ex: impl PgExecutor<'_>,
    actor: &Actor,
    property_id: Uuid,
) -> Result<bool, AppError> {
    match actor.role {
        MemberRole::Owner | MemberRole::Admin | MemberRole::Manager => Ok(true),
        MemberRole::Support | MemberRole::Maintenance => Ok(false),
        MemberRole::Cleaner => {
            Ok(repo::has_open_cleaning_task(ex, actor.org_id, actor.user_id, property_id).await?)
        }
    }
}
