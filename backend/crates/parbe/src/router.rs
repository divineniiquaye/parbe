use axum::Router;

use crate::features;
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .merge(features::identity::router())
        .merge(features::orgs::router())
        .merge(features::audit_log::router())
}
