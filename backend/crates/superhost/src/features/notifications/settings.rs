use serde::Serialize;
use serde_json::{Map, Value};
use sqlx::{PgConnection, PgPool};
use superhost_domain::{ApiError, FieldErrors};
use time::OffsetDateTime;
use uuid::Uuid;

use super::recipient::{mask_email, mask_phone};
use super::routing::{self, Blocked, Liveness, Plan, Purpose, RouteKind, RouteStatus, Settings};
use super::sent::Via;
use super::{repo, service};
use crate::audit::{self, Change};
use crate::auth::Actor;
use crate::authz::require_role;
use crate::enums::{MemberRole, NotificationStatus, Provider};
use crate::error::AppError;
use crate::features::integrations::ProviderRegistry;
use crate::features::integrations::registry::{Resolved, label};

pub const READERS: &[MemberRole] = &[MemberRole::Owner, MemberRole::Admin, MemberRole::Manager];
pub const WRITERS: &[MemberRole] = &[MemberRole::Owner];

const ACTION_UPDATE: &str = "notification_settings.update";
const ENTITY_TYPE: &str = "notification_settings";
const PUSH_TEST_LABEL: &str = "admin push subscription";
const MAX_ATTEMPT_ERROR_CHARS: usize = 200;
const MAX_RECIPIENT_CHARS: usize = 320;
const DAILY_CAP_MAX: i64 = 2000;
const PREFIXES_MAX: usize = 100;
const RCS_NOTE: &str = "OneSignal sends RCS when your sender has an approved RCS resource for this country, and SMS otherwise.";
const LOG_NOTE: &str = "No provider is live, so this message would be logged and not sent.";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TestChannel {
    Email,
    Sms,
    Push,
}

pub struct OneSignalTestRecord<'a> {
    pub channel: TestChannel,
    pub to: &'a str,
    pub status: NotificationStatus,
    pub provider_message_id: Option<&'a str>,
    pub error: Option<&'a str>,
    pub error_code: Option<&'a str>,
}

#[derive(Debug, Clone)]
pub struct Stored {
    pub settings: Settings,
    pub updated_at: OffsetDateTime,
    pub updated_by: Option<UpdatedBy>,
}

pub struct Snapshot {
    pub stored: Option<Stored>,
    pub settings: Settings,
    pub live: Liveness,
    pub web_app_id: Option<String>,
    pub sms_from: Option<String>,
    pub sms_from_otp: Option<String>,
    pub sent_today: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdatedBy {
    pub user_id: Uuid,
    pub name: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsView {
    pub email_provider: &'static str,
    pub ghana_sms_provider: &'static str,
    pub fallback_enabled: bool,
    pub international_sms: InternationalView,
    pub otp: OtpView,
    pub push_enabled: bool,
    pub routes: Vec<RouteView>,
    #[serde(serialize_with = "superhost_domain::dates::ser::instant_opt::serialize")]
    pub updated_at: Option<OffsetDateTime>,
    pub updated_by: Option<UpdatedBy>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InternationalView {
    pub enabled: bool,
    pub daily_cap: i32,
    pub sent_today: i64,
    pub country_prefixes: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OtpView {
    pub via_onesignal: bool,
    pub international_enabled: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RouteView {
    pub route: &'static str,
    pub primary: Option<&'static str>,
    pub fallback: Option<&'static str>,
    pub effective: &'static str,
    pub problems: Vec<&'static str>,
}

impl From<RouteStatus> for RouteView {
    fn from(row: RouteStatus) -> Self {
        Self {
            route: row.route,
            primary: row.primary.map(label),
            fallback: row.fallback.map(label),
            effective: row.effective,
            problems: row.problems,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct PreviewView {
    pub route: &'static str,
    pub attempts: Vec<AttemptView>,
    pub blocked: Option<&'static str>,
    pub note: Option<&'static str>,
}

#[derive(Debug, Serialize)]
pub struct AttemptView {
    pub provider: &'static str,
    pub sender: Option<String>,
}

pub async fn snapshot(
    db: &PgPool,
    registry: &ProviderRegistry,
    org_id: Uuid,
) -> Result<Snapshot, AppError> {
    let stored = sql::find(db, org_id).await?;
    let settings = stored
        .as_ref()
        .map_or_else(Settings::defaults, |row| row.settings.clone());
    let plunk = registry
        .resolve(db, org_id, Provider::Plunk)
        .await?
        .is_live();
    let appstract_sms = registry
        .resolve(db, org_id, Provider::AppstractSms)
        .await?
        .is_live();
    let mut snap = Snapshot {
        stored,
        settings,
        live: Liveness {
            plunk,
            appstract_sms,
            ..Liveness::default()
        },
        web_app_id: None,
        sms_from: None,
        sms_from_otp: None,
        sent_today: sql::international_sent_today(db, org_id).await?,
    };
    if let Resolved::Live(onesignal) = registry.resolve(db, org_id, Provider::Onesignal).await? {
        let text = |field: &str| {
            onesignal
                .config_str(field)
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_owned)
        };
        let sms_from = text("smsFrom");
        let sms_from_otp = text("smsFromOtp");
        snap.live = Liveness {
            onesignal: true,
            onesignal_email_sender: text("emailFromAddress").is_some(),
            onesignal_sms_sender: sms_from.is_some(),
            onesignal_otp_sms_sender: sms_from_otp.is_some() || sms_from.is_some(),
            admin_push_app: text("adminAppId").is_some()
                && onesignal.secret("adminApiKey").is_some(),
            ..snap.live
        };
        snap.web_app_id = text("appId");
        snap.sms_from = sms_from;
        snap.sms_from_otp = sms_from_otp;
    }
    Ok(snap)
}

pub async fn get(
    db: &PgPool,
    registry: &ProviderRegistry,
    actor: &Actor,
) -> Result<SettingsView, AppError> {
    require_role(actor, READERS)?;
    let snap = snapshot(db, registry, actor.org_id).await?;
    Ok(view(&snap))
}

pub async fn put(
    db: &PgPool,
    registry: &ProviderRegistry,
    actor: &Actor,
    body: &[u8],
) -> Result<SettingsView, AppError> {
    require_role(actor, WRITERS)?;
    let next = parse_settings(body)?;
    if next.international_otp_enabled && !(next.international_sms_enabled && next.otp_via_onesignal)
    {
        return Err(ApiError::business_rule(
            "international_otp_requires_switches",
            "International codes need the international SMS switch and codes through OneSignal.",
        )
        .into());
    }
    let org = actor.org_id;

    let mut tx = db.begin().await?;
    let before = sql::find_for_update(&mut tx, org)
        .await?
        .map_or_else(Settings::defaults, |row| row.settings);
    sql::upsert(&mut tx, org, &next, actor.user_id).await?;
    let (before_changed, after_changed) = changed_fields(&before, &next);
    audit::write(
        &mut tx,
        org,
        Some(actor.user_id),
        Change {
            action: ACTION_UPDATE,
            entity_type: ENTITY_TYPE,
            entity_id: Some(org),
            before: Some(Value::Object(before_changed)),
            after: Some(Value::Object(after_changed)),
        },
    )
    .await?;
    tx.commit().await?;

    let snap = snapshot(db, registry, org).await?;
    Ok(view(&snap))
}

pub async fn preview(
    db: &PgPool,
    registry: &ProviderRegistry,
    actor: &Actor,
    body: &[u8],
) -> Result<PreviewView, AppError> {
    require_role(actor, WRITERS)?;
    let (to, purpose) = parse_preview(body)?;
    let snap = snapshot(db, registry, actor.org_id).await?;
    let plan = routing::plan(&snap.settings, &snap.live, &to, purpose, snap.sent_today);
    Ok(preview_view(&snap, purpose, &plan))
}

pub async fn record_onesignal_test(
    conn: &mut PgConnection,
    org_id: Uuid,
    pepper: &str,
    record: &OneSignalTestRecord<'_>,
) -> Result<Uuid, AppError> {
    let (channel, masked) = match record.channel {
        TestChannel::Email => (
            crate::enums::NotificationChannel::Email,
            mask_email(record.to),
        ),
        TestChannel::Sms => (
            crate::enums::NotificationChannel::Sms,
            mask_phone(record.to),
        ),
        TestChannel::Push => (
            crate::enums::NotificationChannel::Push,
            PUSH_TEST_LABEL.to_owned(),
        ),
    };
    let hash = repo::recipient_hash(&mut *conn, pepper, record.to).await?;
    let id = repo::insert(
        &mut *conn,
        &repo::NewLog {
            org_id,
            channel,
            provider: Via::Provider(Provider::Onesignal).label(),
            template: service::TEMPLATE_INTEGRATION_TEST,
            recipient_masked: &masked,
            recipient_hash: &hash,
            reservation_id: None,
            status: record.status,
            test: true,
        },
        record.provider_message_id,
        record.error,
    )
    .await?;
    // A test is one attempt and never falls back (`providers.md` §13.3). The error is cut to the column's 200.
    let error: Option<String> = record
        .error
        .map(|text| text.chars().take(MAX_ATTEMPT_ERROR_CHARS).collect());
    sql::insert_test_attempt(
        conn,
        org_id,
        id,
        &sql::TestAttempt {
            status: record.status,
            provider_message_id: record.provider_message_id,
            error_code: record.error_code,
            error: error.as_deref(),
        },
    )
    .await?;
    Ok(id)
}

fn view(snap: &Snapshot) -> SettingsView {
    let settings = &snap.settings;
    SettingsView {
        email_provider: label(settings.email_provider),
        ghana_sms_provider: label(settings.ghana_sms_provider),
        fallback_enabled: settings.fallback_enabled,
        international_sms: InternationalView {
            enabled: settings.international_sms_enabled,
            daily_cap: settings.international_daily_cap,
            sent_today: snap.sent_today,
            country_prefixes: settings.sms_country_prefixes.clone(),
        },
        otp: OtpView {
            via_onesignal: settings.otp_via_onesignal,
            international_enabled: settings.international_otp_enabled,
        },
        push_enabled: settings.push_enabled,
        routes: routing::route_table(settings, &snap.live)
            .into_iter()
            .map(RouteView::from)
            .collect(),
        updated_at: snap.stored.as_ref().map(|row| row.updated_at),
        updated_by: snap.stored.as_ref().and_then(|row| row.updated_by.clone()),
    }
}

fn preview_view(snap: &Snapshot, purpose: Purpose, plan: &Plan) -> PreviewView {
    let attempts: Vec<AttemptView> = plan
        .attempts
        .iter()
        .map(|provider| AttemptView {
            provider: label(*provider),
            sender: sms_sender(snap, plan.route, purpose, *provider),
        })
        .collect();
    let note = if plan.route == RouteKind::InternationalSms && !attempts.is_empty() {
        Some(RCS_NOTE)
    } else if plan.blocked.is_none() && attempts.is_empty() {
        Some(LOG_NOTE)
    } else {
        None
    };
    PreviewView {
        route: plan.route.as_str(),
        attempts,
        blocked: plan.blocked.map(Blocked::as_str),
        note,
    }
}

fn sms_sender(
    snap: &Snapshot,
    route: RouteKind,
    purpose: Purpose,
    provider: Provider,
) -> Option<String> {
    if provider != Provider::Onesignal || route == RouteKind::Email {
        return None;
    }
    match purpose {
        Purpose::Otp => snap.sms_from_otp.clone().or_else(|| snap.sms_from.clone()),
        Purpose::Message => snap.sms_from.clone(),
    }
}

fn changed_fields(before: &Settings, after: &Settings) -> (Map<String, Value>, Map<String, Value>) {
    let mut before_out = Map::new();
    let mut after_out = Map::new();
    for ((name, old), (_, new)) in flat(before).into_iter().zip(flat(after)) {
        if old != new {
            before_out.insert(name.to_owned(), old);
            after_out.insert(name.to_owned(), new);
        }
    }
    (before_out, after_out)
}

fn flat(settings: &Settings) -> Vec<(&'static str, Value)> {
    vec![
        ("emailProvider", Value::from(label(settings.email_provider))),
        (
            "ghanaSmsProvider",
            Value::from(label(settings.ghana_sms_provider)),
        ),
        ("fallbackEnabled", Value::from(settings.fallback_enabled)),
        (
            "internationalSms.enabled",
            Value::from(settings.international_sms_enabled),
        ),
        (
            "internationalSms.dailyCap",
            Value::from(settings.international_daily_cap),
        ),
        (
            "internationalSms.countryPrefixes",
            Value::from(settings.sms_country_prefixes.clone()),
        ),
        ("otp.viaOnesignal", Value::from(settings.otp_via_onesignal)),
        (
            "otp.internationalEnabled",
            Value::from(settings.international_otp_enabled),
        ),
        ("pushEnabled", Value::from(settings.push_enabled)),
    ]
}

fn parse_settings(body: &[u8]) -> Result<Settings, AppError> {
    let object = object_body(body)?;
    let mut fields = FieldErrors::new();
    reject_unknown(
        &object,
        &[
            "emailProvider",
            "ghanaSmsProvider",
            "fallbackEnabled",
            "internationalSms",
            "otp",
            "pushEnabled",
        ],
        &mut fields,
        "body",
    );
    let email_provider = choice(
        &object,
        "emailProvider",
        &["plunk", "onesignal"],
        &mut fields,
    );
    let ghana_sms_provider = choice(
        &object,
        "ghanaSmsProvider",
        &["appstract_sms", "onesignal"],
        &mut fields,
    );
    let fallback_enabled = flag(&object, "fallbackEnabled", &mut fields);
    let push_enabled = flag(&object, "pushEnabled", &mut fields);

    let mut international = Settings::defaults();
    if let Some(Value::Object(section)) = object.get("internationalSms") {
        reject_unknown(
            section,
            &["enabled", "dailyCap", "countryPrefixes"],
            &mut fields,
            "internationalSms",
        );
        international.international_sms_enabled =
            flag_in(section, "enabled", "internationalSms", &mut fields);
        international.international_daily_cap = daily_cap(section, &mut fields);
        international.sms_country_prefixes = prefixes(section, &mut fields);
    } else {
        fields.add("internationalSms", "must be an object");
    }

    let mut otp = (false, false);
    if let Some(Value::Object(section)) = object.get("otp") {
        reject_unknown(
            section,
            &["viaOnesignal", "internationalEnabled"],
            &mut fields,
            "otp",
        );
        otp = (
            flag_in(section, "viaOnesignal", "otp", &mut fields),
            flag_in(section, "internationalEnabled", "otp", &mut fields),
        );
    } else {
        fields.add("otp", "must be an object");
    }

    fields.into_result()?;
    let (Some(email_provider), Some(ghana_sms_provider)) = (email_provider, ghana_sms_provider)
    else {
        return Err(ApiError::validation("the settings are not usable").into());
    };
    Ok(Settings {
        email_provider: if email_provider == "onesignal" {
            Provider::Onesignal
        } else {
            Provider::Plunk
        },
        ghana_sms_provider: if ghana_sms_provider == "onesignal" {
            Provider::Onesignal
        } else {
            Provider::AppstractSms
        },
        fallback_enabled,
        otp_via_onesignal: otp.0,
        international_otp_enabled: otp.1,
        push_enabled,
        ..international
    })
}

fn parse_preview(body: &[u8]) -> Result<(String, Purpose), AppError> {
    let object = object_body(body)?;
    let mut fields = FieldErrors::new();
    reject_unknown(&object, &["to", "purpose"], &mut fields, "body");
    let to = match object.get("to") {
        Some(Value::String(to))
            if !to.trim().is_empty() && to.trim().chars().count() <= MAX_RECIPIENT_CHARS =>
        {
            Some(to.trim().to_owned())
        }
        _ => {
            fields.add("to", "must be an email address or an E.164 number");
            None
        }
    };
    let purpose = match object.get("purpose") {
        Some(Value::String(purpose)) if purpose == "message" => Some(Purpose::Message),
        Some(Value::String(purpose)) if purpose == "otp" => Some(Purpose::Otp),
        _ => {
            fields.add("purpose", "must be message or otp");
            None
        }
    };
    fields.into_result()?;
    match (to, purpose) {
        (Some(to), Some(purpose)) => Ok((to, purpose)),
        _ => Err(ApiError::validation("the preview body is not usable").into()),
    }
}

fn object_body(body: &[u8]) -> Result<Map<String, Value>, AppError> {
    match serde_json::from_slice::<Value>(body) {
        Ok(Value::Object(object)) => Ok(object),
        _ => {
            let mut fields = FieldErrors::new();
            fields.add("body", "must be a JSON object");
            Err(ApiError::fields(fields).into())
        }
    }
}

fn reject_unknown(
    object: &Map<String, Value>,
    allowed: &[&str],
    fields: &mut FieldErrors,
    field: &str,
) {
    if object.keys().any(|key| !allowed.contains(&key.as_str())) {
        fields.add(field, "contains an unknown field");
    }
}

fn choice(
    object: &Map<String, Value>,
    key: &str,
    allowed: &[&'static str],
    fields: &mut FieldErrors,
) -> Option<&'static str> {
    match object.get(key) {
        Some(Value::String(value)) => {
            match allowed.iter().find(|known| **known == value.as_str()) {
                Some(known) => Some(*known),
                None => {
                    fields.add(key, format!("must be one of {}", allowed.join(", ")));
                    None
                }
            }
        }
        _ => {
            fields.add(key, "is required");
            None
        }
    }
}

fn flag(object: &Map<String, Value>, key: &str, fields: &mut FieldErrors) -> bool {
    flag_in(object, key, "", fields)
}

fn flag_in(
    object: &Map<String, Value>,
    key: &str,
    section: &str,
    fields: &mut FieldErrors,
) -> bool {
    let name = if section.is_empty() {
        key.to_owned()
    } else {
        format!("{section}.{key}")
    };
    match object.get(key) {
        Some(Value::Bool(value)) => *value,
        _ => {
            fields.add(&name, "must be true or false");
            false
        }
    }
}

fn daily_cap(section: &Map<String, Value>, fields: &mut FieldErrors) -> i32 {
    match section.get("dailyCap").and_then(Value::as_i64) {
        Some(cap) if (0..=DAILY_CAP_MAX).contains(&cap) => i32::try_from(cap).unwrap_or(0),
        _ => {
            fields.add(
                "internationalSms.dailyCap",
                "must be a whole number from 0 to 2000",
            );
            0
        }
    }
}

fn prefixes(section: &Map<String, Value>, fields: &mut FieldErrors) -> Vec<String> {
    let Some(Value::Array(items)) = section.get("countryPrefixes") else {
        fields.add("internationalSms.countryPrefixes", "must be a list");
        return Vec::new();
    };
    if items.len() > PREFIXES_MAX {
        fields.add(
            "internationalSms.countryPrefixes",
            "must have at most 100 prefixes",
        );
        return Vec::new();
    }
    let mut out: Vec<String> = Vec::with_capacity(items.len());
    for item in items {
        match item {
            Value::String(prefix)
                if valid_prefix(prefix) && prefix != "+233" && !out.contains(prefix) =>
            {
                out.push(prefix.clone());
            }
            _ => {
                fields.add(
                    "internationalSms.countryPrefixes",
                    "must be unique country prefixes like +44, never +233",
                );
                return Vec::new();
            }
        }
    }
    out
}

fn valid_prefix(raw: &str) -> bool {
    let Some(digits) = raw.strip_prefix('+') else {
        return false;
    };
    let bytes = digits.as_bytes();
    (1..=4).contains(&bytes.len())
        && (b'1'..=b'9').contains(&bytes[0])
        && bytes.iter().all(u8::is_ascii_digit)
}

mod sql {
    use sqlx::{PgConnection, PgExecutor, PgPool};
    use uuid::Uuid;

    use super::{Settings, Stored, UpdatedBy};
    use crate::enums::{NotificationStatus, Provider};

    #[derive(sqlx::FromRow)]
    struct Row {
        email_provider: Provider,
        ghana_sms_provider: Provider,
        fallback_enabled: bool,
        international_sms_enabled: bool,
        international_daily_cap: i32,
        sms_country_prefixes: Vec<String>,
        otp_via_onesignal: bool,
        international_otp_enabled: bool,
        push_enabled: bool,
        updated_at: time::OffsetDateTime,
        updated_by_id: Option<Uuid>,
        updated_by_name: Option<String>,
    }

    const SELECT: &str = "SELECT s.email_provider, s.ghana_sms_provider, s.fallback_enabled,
                s.international_sms_enabled, s.international_daily_cap, s.sms_country_prefixes,
                s.otp_via_onesignal, s.international_otp_enabled, s.push_enabled, s.updated_at,
                u.id AS updated_by_id, u.name AS updated_by_name
           FROM app.notification_settings s
           LEFT JOIN app.users u ON u.id = s.updated_by
          WHERE s.org_id = $1";

    impl From<Row> for Stored {
        fn from(row: Row) -> Self {
            Self {
                settings: Settings {
                    email_provider: row.email_provider,
                    ghana_sms_provider: row.ghana_sms_provider,
                    fallback_enabled: row.fallback_enabled,
                    international_sms_enabled: row.international_sms_enabled,
                    international_daily_cap: row.international_daily_cap,
                    sms_country_prefixes: row.sms_country_prefixes,
                    otp_via_onesignal: row.otp_via_onesignal,
                    international_otp_enabled: row.international_otp_enabled,
                    push_enabled: row.push_enabled,
                },
                updated_at: row.updated_at,
                updated_by: row.updated_by_id.map(|user_id| UpdatedBy {
                    user_id,
                    name: row.updated_by_name.unwrap_or_default(),
                }),
            }
        }
    }

    pub async fn find(db: &PgPool, org_id: Uuid) -> sqlx::Result<Option<Stored>> {
        let row: Option<Row> = sqlx::query_as(SELECT)
            .bind(org_id)
            .fetch_optional(db)
            .await?;
        Ok(row.map(Stored::from))
    }

    pub async fn find_for_update(
        conn: &mut PgConnection,
        org_id: Uuid,
    ) -> sqlx::Result<Option<Stored>> {
        let row: Option<Row> = sqlx::query_as(
            "SELECT s.email_provider, s.ghana_sms_provider, s.fallback_enabled,
                s.international_sms_enabled, s.international_daily_cap, s.sms_country_prefixes,
                s.otp_via_onesignal, s.international_otp_enabled, s.push_enabled, s.updated_at,
                u.id AS updated_by_id, u.name AS updated_by_name
           FROM app.notification_settings s
           LEFT JOIN app.users u ON u.id = s.updated_by
          WHERE s.org_id = $1
          FOR UPDATE OF s",
        )
        .bind(org_id)
        .fetch_optional(&mut *conn)
        .await?;
        Ok(row.map(Stored::from))
    }

    pub struct TestAttempt<'a> {
        pub status: NotificationStatus,
        pub provider_message_id: Option<&'a str>,
        pub error_code: Option<&'a str>,
        pub error: Option<&'a str>,
    }

    pub async fn insert_test_attempt(
        conn: &mut PgConnection,
        org_id: Uuid,
        log_id: Uuid,
        attempt: &TestAttempt<'_>,
    ) -> sqlx::Result<()> {
        sqlx::query(
            "INSERT INTO app.notification_attempts
                (org_id, log_id, seq, provider, status, provider_message_id, error_code, error, test)
             VALUES ($1, $2, 1, 'onesignal', $3, $4, $5, $6, true)",
        )
        .bind(org_id)
        .bind(log_id)
        .bind(attempt.status)
        .bind(attempt.provider_message_id)
        .bind(attempt.error_code)
        .bind(attempt.error)
        .execute(&mut *conn)
        .await?;
        Ok(())
    }

    pub async fn upsert(
        conn: &mut PgConnection,
        org_id: Uuid,
        settings: &Settings,
        actor: Uuid,
    ) -> sqlx::Result<()> {
        sqlx::query(
            "INSERT INTO app.notification_settings (
                org_id, email_provider, ghana_sms_provider, fallback_enabled,
                international_sms_enabled, international_daily_cap, sms_country_prefixes,
                otp_via_onesignal, international_otp_enabled, push_enabled, updated_by)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
             ON CONFLICT (org_id) DO UPDATE SET
                email_provider = EXCLUDED.email_provider,
                ghana_sms_provider = EXCLUDED.ghana_sms_provider,
                fallback_enabled = EXCLUDED.fallback_enabled,
                international_sms_enabled = EXCLUDED.international_sms_enabled,
                international_daily_cap = EXCLUDED.international_daily_cap,
                sms_country_prefixes = EXCLUDED.sms_country_prefixes,
                otp_via_onesignal = EXCLUDED.otp_via_onesignal,
                international_otp_enabled = EXCLUDED.international_otp_enabled,
                push_enabled = EXCLUDED.push_enabled,
                updated_by = EXCLUDED.updated_by",
        )
        .bind(org_id)
        .bind(settings.email_provider)
        .bind(settings.ghana_sms_provider)
        .bind(settings.fallback_enabled)
        .bind(settings.international_sms_enabled)
        .bind(settings.international_daily_cap)
        .bind(&settings.sms_country_prefixes)
        .bind(settings.otp_via_onesignal)
        .bind(settings.international_otp_enabled)
        .bind(settings.push_enabled)
        .bind(actor)
        .execute(conn)
        .await?;
        Ok(())
    }

    pub async fn international_sent_today<'e>(
        ex: impl PgExecutor<'e>,
        org_id: Uuid,
    ) -> sqlx::Result<i64> {
        sqlx::query_scalar(
            "SELECT count(*) FROM app.notification_log
              WHERE org_id = $1
                AND route = 'international_sms'
                AND status <> 'skipped'
                AND created_at >= (date_trunc('day', now() AT TIME ZONE 'Africa/Accra') AT TIME ZONE 'Africa/Accra')",
        )
        .bind(org_id)
        .fetch_one(ex)
        .await
    }
}
