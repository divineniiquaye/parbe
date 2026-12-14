use serde::{Deserialize, Serialize};
use sqlx::{PgExecutor, PgPool};
use superhost_domain::{ApiError, FieldErrors};
use uuid::Uuid;

use super::inbox::{self, Audience, Scope};
use crate::auth::{Actor, GuestUser};
use crate::enums::{MemberRole, NotificationChannel};
use crate::error::AppError;

pub const MAX_CHANGES: usize = 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Topic {
    Bookings,
    Payments,
    Reviews,
    Chat,
    Account,
}

impl Topic {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Bookings => "bookings",
            Self::Payments => "payments",
            Self::Reviews => "reviews",
            Self::Chat => "chat",
            Self::Account => "account",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Caller {
    Guest,
    Staff(MemberRole),
}

type Listing = (Topic, &'static [NotificationChannel]);

const GUEST_TOPICS: &[Listing] = &[
    (
        Topic::Bookings,
        &[
            NotificationChannel::Email,
            NotificationChannel::Sms,
            NotificationChannel::Push,
        ],
    ),
    (Topic::Payments, &[NotificationChannel::Push]),
    (
        Topic::Reviews,
        &[
            NotificationChannel::Email,
            NotificationChannel::Sms,
            NotificationChannel::Push,
        ],
    ),
    (Topic::Chat, &[NotificationChannel::Push]),
];

const OWNER_TOPICS: &[Listing] = &[
    (
        Topic::Bookings,
        &[NotificationChannel::Email, NotificationChannel::Push],
    ),
    (Topic::Payments, &[NotificationChannel::Push]),
    (Topic::Reviews, &[NotificationChannel::Push]),
    (
        Topic::Chat,
        &[
            NotificationChannel::Email,
            NotificationChannel::Sms,
            NotificationChannel::Push,
        ],
    ),
    (Topic::Account, &[NotificationChannel::Push]),
];

const MANAGER_TOPICS: &[Listing] = &[
    (
        Topic::Bookings,
        &[NotificationChannel::Email, NotificationChannel::Push],
    ),
    (Topic::Payments, &[NotificationChannel::Push]),
    (Topic::Reviews, &[NotificationChannel::Push]),
    (
        Topic::Chat,
        &[
            NotificationChannel::Email,
            NotificationChannel::Sms,
            NotificationChannel::Push,
        ],
    ),
];

const SUPPORT_TOPICS: &[Listing] = &[
    (
        Topic::Bookings,
        &[NotificationChannel::Email, NotificationChannel::Push],
    ),
    (Topic::Reviews, &[NotificationChannel::Push]),
    (
        Topic::Chat,
        &[
            NotificationChannel::Email,
            NotificationChannel::Sms,
            NotificationChannel::Push,
        ],
    ),
];

const NO_TOPICS: &[Listing] = &[];

#[must_use]
pub fn listings(caller: Caller) -> &'static [Listing] {
    match caller {
        Caller::Guest => GUEST_TOPICS,
        Caller::Staff(MemberRole::Owner) => OWNER_TOPICS,
        Caller::Staff(MemberRole::Admin | MemberRole::Manager) => MANAGER_TOPICS,
        Caller::Staff(MemberRole::Support) => SUPPORT_TOPICS,
        Caller::Staff(MemberRole::Cleaner | MemberRole::Maintenance) => NO_TOPICS,
    }
}

#[must_use]
pub fn is_locked(caller: Caller, topic: Topic, channel: NotificationChannel) -> bool {
    caller == Caller::Guest && topic == Topic::Bookings && channel == NotificationChannel::Email
}

fn is_listed(caller: Caller, topic: Topic, channel: NotificationChannel) -> bool {
    listings(caller)
        .iter()
        .any(|(listed, channels)| *listed == topic && channels.contains(&channel))
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreferencesView {
    pub audience: &'static str,
    pub topics: Vec<TopicView>,
}

#[derive(Debug, Serialize)]
pub struct TopicView {
    pub topic: &'static str,
    pub channels: ChannelsView,
}

#[derive(Debug, Default, Serialize)]
pub struct ChannelsView {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub email: Option<ChannelState>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sms: Option<ChannelState>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub push: Option<ChannelState>,
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct ChannelState {
    pub enabled: bool,
    pub locked: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UpdateInput {
    pub changes: Vec<ChangeInput>,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChangeInput {
    pub topic: Topic,
    pub channel: NotificationChannel,
    pub enabled: bool,
}

pub async fn guest_get(db: &PgPool, guest: &GuestUser) -> Result<PreferencesView, AppError> {
    let org_id = inbox::storefront(db).await?;
    view(
        db,
        scope(org_id, guest.user_id, Audience::Guest),
        Caller::Guest,
    )
    .await
}

pub async fn guest_put(
    db: &PgPool,
    guest: &GuestUser,
    input: UpdateInput,
) -> Result<PreferencesView, AppError> {
    let org_id = inbox::storefront(db).await?;
    write(
        db,
        scope(org_id, guest.user_id, Audience::Guest),
        Caller::Guest,
        input,
    )
    .await
}

pub async fn staff_get(db: &PgPool, actor: &Actor) -> Result<PreferencesView, AppError> {
    let caller = Caller::Staff(actor.role);
    view(db, staff_scope(actor), caller).await
}

pub async fn staff_put(
    db: &PgPool,
    actor: &Actor,
    input: UpdateInput,
) -> Result<PreferencesView, AppError> {
    write(db, staff_scope(actor), Caller::Staff(actor.role), input).await
}

fn scope(org_id: Uuid, user_id: Uuid, audience: Audience) -> Scope {
    Scope {
        org_id,
        user_id,
        audience,
    }
}

fn staff_scope(actor: &Actor) -> Scope {
    scope(actor.org_id, actor.user_id, Audience::Staff)
}

async fn view(db: &PgPool, scope: Scope, caller: Caller) -> Result<PreferencesView, AppError> {
    let stored = sql::stored(db, scope).await?;
    let topics = listings(caller)
        .iter()
        .map(|(topic, channels)| {
            let mut view = ChannelsView::default();
            for channel in channels.iter().copied() {
                let locked = is_locked(caller, *topic, channel);
                let enabled = locked
                    || stored
                        .iter()
                        .find(|(name, stored_channel, _)| {
                            name == topic.as_str() && *stored_channel == channel
                        })
                        .is_none_or(|(_, _, enabled)| *enabled);
                let state = Some(ChannelState { enabled, locked });
                match channel {
                    NotificationChannel::Email => view.email = state,
                    NotificationChannel::Sms => view.sms = state,
                    NotificationChannel::Push => view.push = state,
                }
            }
            TopicView {
                topic: topic.as_str(),
                channels: view,
            }
        })
        .collect();
    Ok(PreferencesView {
        audience: scope.audience.as_str(),
        topics,
    })
}

async fn write(
    db: &PgPool,
    scope: Scope,
    caller: Caller,
    input: UpdateInput,
) -> Result<PreferencesView, AppError> {
    // Every change is checked before the first write, so one bad change keeps the others out.
    let mut fields = FieldErrors::new();
    if !(1..=MAX_CHANGES).contains(&input.changes.len()) {
        fields.add("changes", "must hold 1 to 30 changes");
    }
    for change in &input.changes {
        if !is_listed(caller, change.topic, change.channel) {
            fields.add(
                "changes",
                "a topic or channel is not available for this account",
            );
        }
    }
    if !fields.is_empty() {
        return Err(ApiError::fields(fields).into());
    }
    if input
        .changes
        .iter()
        .any(|change| is_locked(caller, change.topic, change.channel))
    {
        return Err(ApiError::business_rule(
            "preference_locked",
            "This notice is required and cannot be switched off.",
        )
        .into());
    }

    let mut tx = db.begin().await?;
    for change in &input.changes {
        sql::upsert(
            &mut *tx,
            scope,
            change.topic.as_str(),
            change.channel,
            change.enabled,
        )
        .await?;
    }
    tx.commit().await?;
    view(db, scope, caller).await
}

mod sql {
    use super::{NotificationChannel, PgExecutor, PgPool, Scope};

    pub async fn stored(
        db: &PgPool,
        scope: Scope,
    ) -> sqlx::Result<Vec<(String, NotificationChannel, bool)>> {
        sqlx::query_as::<_, (String, NotificationChannel, bool)>(
            "SELECT topic, channel, enabled FROM app.notification_preferences
              WHERE user_id = $1 AND org_id = $2 AND audience = $3",
        )
        .bind(scope.user_id)
        .bind(scope.org_id)
        .bind(scope.audience.as_str())
        .fetch_all(db)
        .await
    }

    pub async fn upsert<'e>(
        ex: impl PgExecutor<'e>,
        scope: Scope,
        topic: &str,
        channel: NotificationChannel,
        enabled: bool,
    ) -> sqlx::Result<()> {
        sqlx::query(
            "INSERT INTO app.notification_preferences (user_id, org_id, audience, topic, channel, enabled)
             VALUES ($1, $2, $3, $4, $5, $6)
             ON CONFLICT (user_id, org_id, audience, topic, channel)
             DO UPDATE SET enabled = EXCLUDED.enabled, updated_at = now()",
        )
        .bind(scope.user_id)
        .bind(scope.org_id)
        .bind(scope.audience.as_str())
        .bind(topic)
        .bind(channel)
        .bind(enabled)
        .execute(ex)
        .await
        .map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_guest_booking_email_is_the_only_locked_pair() {
        assert!(is_locked(
            Caller::Guest,
            Topic::Bookings,
            NotificationChannel::Email
        ));
        assert!(!is_locked(
            Caller::Guest,
            Topic::Bookings,
            NotificationChannel::Sms
        ));
        assert!(!is_locked(
            Caller::Guest,
            Topic::Reviews,
            NotificationChannel::Email
        ));
        assert!(!is_locked(
            Caller::Staff(MemberRole::Owner),
            Topic::Bookings,
            NotificationChannel::Email
        ));
    }

    #[test]
    fn each_role_lists_the_topics_of_the_contract() {
        let names = |caller: Caller| -> Vec<&'static str> {
            listings(caller)
                .iter()
                .map(|(topic, _)| topic.as_str())
                .collect()
        };
        assert_eq!(
            names(Caller::Staff(MemberRole::Owner)),
            ["bookings", "payments", "reviews", "chat", "account"]
        );
        assert_eq!(
            names(Caller::Staff(MemberRole::Admin)),
            ["bookings", "payments", "reviews", "chat"]
        );
        assert_eq!(
            names(Caller::Staff(MemberRole::Manager)),
            ["bookings", "payments", "reviews", "chat"]
        );
        assert_eq!(
            names(Caller::Staff(MemberRole::Support)),
            ["bookings", "reviews", "chat"]
        );
        assert!(names(Caller::Staff(MemberRole::Cleaner)).is_empty());
        assert!(names(Caller::Staff(MemberRole::Maintenance)).is_empty());
        assert_eq!(
            names(Caller::Guest),
            ["bookings", "payments", "reviews", "chat"]
        );
    }

    #[test]
    fn channels_serialise_in_the_contract_order_and_unlisted_ones_are_absent() {
        let state = ChannelState {
            enabled: true,
            locked: false,
        };
        let all = ChannelsView {
            email: Some(state),
            sms: Some(state),
            push: Some(state),
        };
        let text = serde_json::to_string(&all).expect("json");
        let email = text.find("\"email\"").expect("email");
        let sms = text.find("\"sms\"").expect("sms");
        let push = text.find("\"push\"").expect("push");
        assert!(email < sms && sms < push, "email, sms, push: {text}");

        let push_only = ChannelsView {
            push: Some(state),
            ..ChannelsView::default()
        };
        assert_eq!(
            serde_json::to_string(&push_only).expect("json"),
            r#"{"push":{"enabled":true,"locked":false}}"#
        );
    }

    #[test]
    fn a_listed_channel_must_belong_to_its_topic() {
        assert!(is_listed(
            Caller::Guest,
            Topic::Payments,
            NotificationChannel::Push
        ));
        assert!(!is_listed(
            Caller::Guest,
            Topic::Payments,
            NotificationChannel::Email
        ));
        assert!(!is_listed(
            Caller::Guest,
            Topic::Account,
            NotificationChannel::Push
        ));
        assert!(!is_listed(
            Caller::Staff(MemberRole::Support),
            Topic::Bookings,
            NotificationChannel::Sms
        ));
        assert!(is_listed(
            Caller::Staff(MemberRole::Support),
            Topic::Chat,
            NotificationChannel::Sms
        ));
    }
}
