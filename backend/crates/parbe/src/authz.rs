use parbe_domain::ApiError;

use crate::auth::Actor;
use crate::enums::MemberRole;
use crate::error::AppError;

// Route and service checks go through here. Each feature lists the roles it allows.
pub fn require_role(actor: &Actor, allowed: &[MemberRole]) -> Result<(), AppError> {
    if allowed.contains(&actor.role) {
        Ok(())
    } else {
        Err(ApiError::forbidden().into())
    }
}
