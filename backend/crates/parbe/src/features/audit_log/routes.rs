use axum::Json;
use axum::Router;
use axum::extract::State;
use axum::routing::get;
use serde_json::{Value, json};

use super::dto::AuditQuery;
use super::service;
use crate::auth::Actor;
use crate::error::AppError;
use crate::extract::ApiQuery;
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new().route("/audit", get(list))
}

async fn list(
    State(state): State<AppState>,
    actor: Actor,
    ApiQuery(query): ApiQuery<AuditQuery>,
) -> Result<Json<Value>, AppError> {
    let page = service::list(state.pool()?, &actor, query).await?;
    Ok(Json(
        json!({ "data": page.data, "nextCursor": page.next_cursor }),
    ))
}
