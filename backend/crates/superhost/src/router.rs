use axum::Router;

use crate::features;
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .merge(features::identity::router())
        .merge(features::orgs::router())
        .merge(features::payments::router())
        .merge(features::properties::router())
        .merge(features::listings::router())
        .merge(features::reservations::router())
        .merge(features::bookings::router())
        .merge(features::blocks::router())
        .merge(features::availability::router())
        .merge(features::ical::router())
        .merge(features::cleaning::router())
        .merge(features::contact::router())
        .merge(features::maintenance::router())
        .merge(features::uploads::router())
        .merge(features::dashboard::router())
        .merge(features::audit_log::router())
        .merge(features::analytics::router())
        .merge(features::integrations::router())
        .merge(features::notifications::router())
        .merge(features::website::router())
        .merge(features::public::router())
        .merge(features::reviews::router())
        .merge(features::guests::router())
        .merge(features::experiences::router())
        .merge(features::chat::router())
        .merge(features::expenses::router())
}
