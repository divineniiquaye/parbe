use axum::Json;
use axum::Router;
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::http::StatusCode;
use axum::http::header::AUTHORIZATION;
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post};
use serde_json::{Value, json};
use superhost_domain::pagination::Page;
use uuid::Uuid;

use super::dto::{
    LogDetailView, LogQuery, LogView, OtpRequest, OtpResponse, StatsQuery, StatsView,
};
use super::inbox::{self, FeedQuery, FeedView, ReadInput, ReadView};
use super::preferences::{self, PreferencesView, UpdateInput};
use super::push_subscriptions::{self, PushListView, PushSubscriptionView, SubscribeInput};
use super::{error, log_view, otp, service, settings, webhooks};
use crate::auth::{Actor, GuestUser};
use crate::enums::NotificationStatus;
use crate::error::AppError;
use crate::extract::{ApiJson, ApiQuery};
use crate::internal;
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/notifications/log", get(list_log))
        .route("/notifications/log/{id}", get(log_detail))
        .route("/notifications/stats", get(stats))
        .route("/public/webhooks/appstract-sms", post(appstract_webhook))
        .route("/public/webhooks/onesignal", post(onesignal_webhook))
        .route(
            "/notifications/settings",
            get(get_settings).put(put_settings),
        )
        .route("/notifications/settings/preview", post(preview_settings))
        .route("/guest/notifications", get(guest_feed))
        .route("/guest/notifications/read", post(guest_read))
        .route("/notifications/inbox", get(staff_feed))
        .route("/notifications/inbox/read", post(staff_read))
        .route(
            "/guest/notification-preferences",
            get(guest_preferences).put(put_guest_preferences),
        )
        .route(
            "/notifications/preferences",
            get(staff_preferences).put(put_staff_preferences),
        )
        .route("/guest/push", get(guest_push))
        .route("/guest/push-subscriptions", post(guest_subscribe))
        .route(
            "/guest/push-subscriptions/{subscriptionId}",
            delete(guest_unsubscribe),
        )
        .route("/notifications/push", get(staff_push))
        .route("/notifications/push-subscriptions", post(staff_subscribe))
        .route(
            "/notifications/push-subscriptions/{subscriptionId}",
            delete(staff_unsubscribe),
        )
}

async fn get_settings(
    State(state): State<AppState>,
    actor: Actor,
) -> Result<Json<settings::SettingsView>, AppError> {
    let view = settings::get(state.pool()?, &state.providers, &actor).await?;
    Ok(Json(view))
}

async fn put_settings(
    State(state): State<AppState>,
    actor: Actor,
    body: Bytes,
) -> Result<Json<settings::SettingsView>, AppError> {
    let view = settings::put(state.pool()?, &state.providers, &actor, &body).await?;
    Ok(Json(view))
}

async fn preview_settings(
    State(state): State<AppState>,
    actor: Actor,
    body: Bytes,
) -> Result<Json<settings::PreviewView>, AppError> {
    let view = settings::preview(state.pool()?, &state.providers, &actor, &body).await?;
    Ok(Json(view))
}

async fn list_log(
    State(state): State<AppState>,
    actor: Actor,
    ApiQuery(query): ApiQuery<LogQuery>,
) -> Result<Json<Page<LogView>>, AppError> {
    let page = log_view::list(state.pool()?, &actor, query).await?;
    Ok(Json(page))
}

async fn log_detail(
    State(state): State<AppState>,
    actor: Actor,
    Path(id): Path<Uuid>,
) -> Result<Json<LogDetailView>, AppError> {
    let detail = log_view::detail(state.pool()?, &actor, id).await?;
    Ok(Json(detail))
}

async fn stats(
    State(state): State<AppState>,
    actor: Actor,
    ApiQuery(query): ApiQuery<StatsQuery>,
) -> Result<Json<StatsView>, AppError> {
    let view = log_view::stats(state.pool()?, &actor, query).await?;
    Ok(Json(view))
}

async fn appstract_webhook(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Json<Value>, AppError> {
    let signature = headers
        .get("x-signature")
        .and_then(|value| value.to_str().ok());
    let ctx = service::Context::from_state(&state)?;
    webhooks::appstract(&ctx, &body, signature).await?;
    Ok(Json(json!({})))
}

async fn onesignal_webhook(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Json<Value>, AppError> {
    let authorization = headers
        .get(AUTHORIZATION)
        .and_then(|value| value.to_str().ok());
    webhooks::onesignal(state.pool()?, &state.providers, &body, authorization).await?;
    Ok(Json(json!({})))
}

pub async fn otp(State(state): State<AppState>, headers: HeaderMap, body: Bytes) -> Response {
    match deliver_otp(&state, &headers, &body).await {
        Ok(status) => Json(OtpResponse { status }).into_response(),
        Err(err) => error::respond(err),
    }
}

async fn deliver_otp(
    state: &AppState,
    headers: &HeaderMap,
    body: &[u8],
) -> Result<NotificationStatus, AppError> {
    internal::authorise(state, headers)?;
    let request = OtpRequest::parse(body)?;
    let ctx = service::Context::from_state(state)?;
    otp::deliver(&ctx, &request).await
}

async fn guest_feed(
    State(state): State<AppState>,
    guest: GuestUser,
    ApiQuery(query): ApiQuery<FeedQuery>,
) -> Result<Json<FeedView>, AppError> {
    Ok(Json(inbox::guest_feed(state.pool()?, &guest, query).await?))
}

async fn guest_read(
    State(state): State<AppState>,
    guest: GuestUser,
    ApiJson(input): ApiJson<ReadInput>,
) -> Result<Json<ReadView>, AppError> {
    Ok(Json(inbox::guest_read(state.pool()?, &guest, input).await?))
}

async fn staff_feed(
    State(state): State<AppState>,
    actor: Actor,
    ApiQuery(query): ApiQuery<FeedQuery>,
) -> Result<Json<FeedView>, AppError> {
    Ok(Json(inbox::staff_feed(state.pool()?, &actor, query).await?))
}

async fn staff_read(
    State(state): State<AppState>,
    actor: Actor,
    ApiJson(input): ApiJson<ReadInput>,
) -> Result<Json<ReadView>, AppError> {
    Ok(Json(inbox::staff_read(state.pool()?, &actor, input).await?))
}

async fn guest_preferences(
    State(state): State<AppState>,
    guest: GuestUser,
) -> Result<Json<PreferencesView>, AppError> {
    Ok(Json(preferences::guest_get(state.pool()?, &guest).await?))
}

async fn put_guest_preferences(
    State(state): State<AppState>,
    guest: GuestUser,
    ApiJson(input): ApiJson<UpdateInput>,
) -> Result<Json<PreferencesView>, AppError> {
    Ok(Json(
        preferences::guest_put(state.pool()?, &guest, input).await?,
    ))
}

async fn staff_preferences(
    State(state): State<AppState>,
    actor: Actor,
) -> Result<Json<PreferencesView>, AppError> {
    Ok(Json(preferences::staff_get(state.pool()?, &actor).await?))
}

async fn put_staff_preferences(
    State(state): State<AppState>,
    actor: Actor,
    ApiJson(input): ApiJson<UpdateInput>,
) -> Result<Json<PreferencesView>, AppError> {
    Ok(Json(
        preferences::staff_put(state.pool()?, &actor, input).await?,
    ))
}

async fn guest_push(
    State(state): State<AppState>,
    guest: GuestUser,
) -> Result<Json<PushListView>, AppError> {
    Ok(Json(
        push_subscriptions::guest_list(state.pool()?, &state.providers, &guest).await?,
    ))
}

async fn guest_subscribe(
    State(state): State<AppState>,
    guest: GuestUser,
    ApiJson(input): ApiJson<SubscribeInput>,
) -> Result<(StatusCode, Json<PushSubscriptionView>), AppError> {
    let created =
        push_subscriptions::guest_subscribe(state.pool()?, &state.providers, &guest, input).await?;
    Ok((StatusCode::CREATED, Json(created)))
}

async fn guest_unsubscribe(
    State(state): State<AppState>,
    guest: GuestUser,
    Path(subscription): Path<String>,
) -> Result<StatusCode, AppError> {
    push_subscriptions::guest_remove(state.pool()?, &guest, &subscription).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn staff_push(
    State(state): State<AppState>,
    actor: Actor,
) -> Result<Json<PushListView>, AppError> {
    Ok(Json(
        push_subscriptions::staff_list(state.pool()?, &state.providers, &actor).await?,
    ))
}

async fn staff_subscribe(
    State(state): State<AppState>,
    actor: Actor,
    ApiJson(input): ApiJson<SubscribeInput>,
) -> Result<(StatusCode, Json<PushSubscriptionView>), AppError> {
    let created =
        push_subscriptions::staff_subscribe(state.pool()?, &state.providers, &actor, input).await?;
    Ok((StatusCode::CREATED, Json(created)))
}

async fn staff_unsubscribe(
    State(state): State<AppState>,
    actor: Actor,
    Path(subscription): Path<String>,
) -> Result<StatusCode, AppError> {
    push_subscriptions::staff_remove(state.pool()?, &actor, &subscription).await?;
    Ok(StatusCode::NO_CONTENT)
}
