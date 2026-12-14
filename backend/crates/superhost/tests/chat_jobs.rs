// Integration tests: an unwrap or expect failure is the test failure. clippy.toml exempts
// #[test] items only, so helpers in this test crate need the allow as well.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::io;
use std::sync::{Arc, Mutex, OnceLock};

use axum::http::{Method, StatusCode};
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;
use superhost::crypto::EncryptionKey;
use superhost::features::chat::jobs::{
    ESCALATE_JOB, EscalateJob, FOLLOWUP_JOB, PURGE_JOB, PurgeJob, VisitorFollowupJob,
    followup_quotes,
};
use superhost::features::integrations::ProviderEndpoints;
use superhost::features::notifications::email::RecordingEmail;
use superhost::features::notifications::service::{
    self as notifications, ChatQuote, ChatReplyMessage, Context,
};
use superhost::features::notifications::sms::RecordingSms;
use superhost::jobs::{Cadence, Job, JobContext};
use superhost::state::AppState;
use time::macros::datetime;
use time::{Duration, OffsetDateTime};
use tokio::net::TcpListener;
use tokio::task::JoinHandle;
use tokio::time::Instant;
use uuid::Uuid;

const ADMIN_URL: &str = "https://app.ebaar.test";
const WEB_URL: &str = "https://web.ebaar.test";

// ---------------------------------------------------------------------------------------------
// The world: the storefront org with an owner who has a verified email and a verified +233 phone.
// ---------------------------------------------------------------------------------------------

struct World {
    keys: TestKeys,
    pool: PgPool,
    org: Uuid,
    owner: Uuid,
}

const OWNER_EMAIL: &str = "owen.owner@chatjobs.test";
const OWNER_PHONE: &str = "+233241000001";

async fn env(pool: PgPool) -> World {
    let keys = TestKeys::new();
    let owner = insert_user(&pool, "sub-owner", OWNER_EMAIL, "Owen Owner").await;
    verify_email(&pool, owner).await;
    let org = insert_org(&pool, owner, "Ebaar Homes").await;
    set_phone(&pool, owner, OWNER_PHONE).await;
    World {
        keys,
        pool,
        org,
        owner,
    }
}

impl World {
    fn state(&self) -> AppState {
        let mut state = state_with_db(self.pool.clone(), &self.keys)
            .with_app_env("development")
            .with_admin_url(Some(ADMIN_URL));
        // `WEB_URL` has no builder; the senders read the field.
        state.web_url = Some(WEB_URL.to_owned());
        state
    }
}

async fn member(pool: &PgPool, org: Uuid, role: &str, email: &str, name: &str) -> Uuid {
    let user = insert_user(pool, &format!("sub-{email}"), email, name).await;
    verify_email(pool, user).await;
    add_member(pool, org, user, role).await;
    user
}

async fn set_phone(pool: &PgPool, user: Uuid, phone: &str) {
    sqlx::query("UPDATE app.users SET phone = $2, phone_verified = true WHERE id = $1")
        .bind(user)
        .bind(phone)
        .execute(pool)
        .await
        .expect("set phone");
}

// ---------------------------------------------------------------------------------------------
// Fixtures: visitors, conversations and messages.
// ---------------------------------------------------------------------------------------------

async fn visitor(pool: &PgPool, org: Uuid, last_seen: OffsetDateTime) -> Uuid {
    let token = format!("{}{}", Uuid::new_v4(), Uuid::new_v4());
    sqlx::query_scalar(
        "INSERT INTO app.chat_visitors (org_id, token_hash, last_seen_at, created_at)
         VALUES ($1, encode(sha256(convert_to($2, 'UTF8')), 'hex'), $3, $3)
         RETURNING id",
    )
    .bind(org)
    .bind(&token)
    .bind(last_seen)
    .fetch_one(pool)
    .await
    .expect("insert visitor")
}

struct Conv<'a> {
    guest: Option<Uuid>,
    awaiting: Option<OffsetDateTime>,
    contact_name: Option<&'a str>,
    contact_email: Option<&'a str>,
    contact_phone: Option<&'a str>,
    client_hash: Option<&'a str>,
    created_at: Option<OffsetDateTime>,
    last_message_at: Option<OffsetDateTime>,
    last_seq: i32,
    read_seq: i32,
    notified_seq: i32,
    notified_at: Option<OffsetDateTime>,
}

impl Default for Conv<'_> {
    fn default() -> Self {
        Self {
            guest: None,
            awaiting: None,
            contact_name: None,
            contact_email: None,
            contact_phone: None,
            client_hash: None,
            created_at: None,
            last_message_at: None,
            last_seq: 1,
            read_seq: 0,
            notified_seq: 0,
            notified_at: None,
        }
    }
}

async fn insert_conv(pool: &PgPool, org: Uuid, visitor: Uuid, spec: &Conv<'_>) -> Uuid {
    let now = OffsetDateTime::now_utc();
    sqlx::query_scalar(
        "INSERT INTO app.chat_conversations
           (org_id, visitor_id, guest_user_id, client_hash, contact_name, contact_email,
            contact_phone, awaiting_since, last_seq, visitor_read_seq, visitor_notified_seq,
            visitor_notified_at, last_message_at, created_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)
         RETURNING id",
    )
    .bind(org)
    .bind(visitor)
    .bind(spec.guest)
    .bind(spec.client_hash)
    .bind(spec.contact_name)
    .bind(spec.contact_email)
    .bind(spec.contact_phone)
    .bind(spec.awaiting)
    .bind(spec.last_seq)
    .bind(spec.read_seq)
    .bind(spec.notified_seq)
    .bind(spec.notified_at)
    .bind(spec.last_message_at.unwrap_or(now))
    .bind(spec.created_at.unwrap_or(now))
    .fetch_one(pool)
    .await
    .expect("insert conversation")
}

async fn waiting_conversation(pool: &PgPool, org: Uuid, awaiting: OffsetDateTime) -> Uuid {
    let visitor = visitor(pool, org, OffsetDateTime::now_utc()).await;
    insert_conv(
        pool,
        org,
        visitor,
        &Conv {
            awaiting: Some(awaiting),
            ..Conv::default()
        },
    )
    .await
}

#[allow(clippy::too_many_arguments)] // one argument per column keeps the fixture call sites readable
async fn insert_message(
    pool: &PgPool,
    org: Uuid,
    conversation: Uuid,
    seq: i32,
    author_kind: &str,
    author: Option<Uuid>,
    body: &str,
    created_at: OffsetDateTime,
) {
    sqlx::query(
        "INSERT INTO app.chat_messages
           (org_id, conversation_id, seq, author_kind, author_user_id, body, created_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
    )
    .bind(org)
    .bind(conversation)
    .bind(seq)
    .bind(author_kind)
    .bind(author)
    .bind(body)
    .bind(created_at)
    .execute(pool)
    .await
    .expect("insert message");
}

// ---------------------------------------------------------------------------------------------
// Running the jobs and reading their rows.
// ---------------------------------------------------------------------------------------------

async fn run_with<J: Job>(job: &J, state: &AppState, pool: &PgPool, at: OffsetDateTime) -> u32 {
    let deadline = Instant::now() + std::time::Duration::from_secs(30);
    job.run(
        JobContext {
            state,
            pool,
            started_at: at,
        },
        deadline,
    )
    .await
    .expect("the job succeeds")
}

async fn run<J: Job>(job: &J, w: &World, at: OffsetDateTime) -> u32 {
    let state = w.state();
    run_with(job, &state, &w.pool, at).await
}

async fn run_escalate(w: &World, at: OffsetDateTime) -> u32 {
    run(&EscalateJob, w, at).await
}

async fn run_followup(w: &World, at: OffsetDateTime) -> u32 {
    run(&VisitorFollowupJob, w, at).await
}

async fn run_purge(w: &World, at: OffsetDateTime) -> u32 {
    run(&PurgeJob, w, at).await
}

#[derive(Debug, sqlx::FromRow)]
struct EscalationRow {
    conversation_count: i32,
    sms_sent: bool,
    email_recipients: i32,
    sms_recipients: i32,
}

async fn escalations(pool: &PgPool, org: Uuid) -> Vec<EscalationRow> {
    sqlx::query_as(
        "SELECT conversation_count, sms_sent, email_recipients, sms_recipients
           FROM app.chat_escalations WHERE org_id = $1 ORDER BY created_at, id",
    )
    .bind(org)
    .fetch_all(pool)
    .await
    .expect("read escalations")
}

async fn backdate_escalations(pool: &PgPool, org: Uuid, at: OffsetDateTime) {
    sqlx::query("UPDATE app.chat_escalations SET created_at = $2 WHERE org_id = $1")
        .bind(org)
        .bind(at)
        .execute(pool)
        .await
        .expect("backdate escalations");
}

async fn escalated_for(pool: &PgPool, conversation: Uuid) -> Option<OffsetDateTime> {
    sqlx::query_scalar("SELECT escalated_for FROM app.chat_conversations WHERE id = $1")
        .bind(conversation)
        .fetch_one(pool)
        .await
        .expect("read escalated_for")
}

async fn episode(
    pool: &PgPool,
    conversation: Uuid,
) -> (Option<OffsetDateTime>, Option<OffsetDateTime>) {
    sqlx::query_as("SELECT awaiting_since, escalated_for FROM app.chat_conversations WHERE id = $1")
        .bind(conversation)
        .fetch_one(pool)
        .await
        .expect("read awaiting_since and escalated_for")
}

async fn notified(pool: &PgPool, conversation: Uuid) -> (i32, Option<OffsetDateTime>) {
    sqlx::query_as(
        "SELECT visitor_notified_seq, visitor_notified_at
           FROM app.chat_conversations WHERE id = $1",
    )
    .bind(conversation)
    .fetch_one(pool)
    .await
    .expect("read visitor_notified")
}

async fn template_count(pool: &PgPool, template: &str) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM app.notification_log WHERE template = $1")
        .bind(template)
        .fetch_one(pool)
        .await
        .expect("count notification log")
}

async fn notification_rows(pool: &PgPool) -> Vec<(String, String, String)> {
    sqlx::query_as(
        "SELECT channel::text, template, recipient_masked
           FROM app.notification_log ORDER BY created_at, id",
    )
    .fetch_all(pool)
    .await
    .expect("read notification log")
}

async fn set_awaiting(pool: &PgPool, conversation: Uuid, at: OffsetDateTime) {
    sqlx::query("UPDATE app.chat_conversations SET awaiting_since = $2 WHERE id = $1")
        .bind(conversation)
        .bind(at)
        .execute(pool)
        .await
        .expect("set awaiting_since");
}

// ---------------------------------------------------------------------------------------------
// Tracing capture: one global subscriber per test binary, every line kept.
// ---------------------------------------------------------------------------------------------

struct Sink(Arc<Mutex<Vec<u8>>>);

impl io::Write for Sink {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(data);
        Ok(data.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn captured() -> Arc<Mutex<Vec<u8>>> {
    static BUFFER: OnceLock<Arc<Mutex<Vec<u8>>>> = OnceLock::new();
    BUFFER
        .get_or_init(|| {
            let buffer = Arc::new(Mutex::new(Vec::new()));
            let writer = Arc::clone(&buffer);
            let subscriber = tracing_subscriber::fmt()
                .with_ansi(false)
                .with_max_level(tracing::Level::TRACE)
                .with_writer(move || Sink(Arc::clone(&writer)))
                .finish();
            let _ = tracing::subscriber::set_global_default(subscriber);
            buffer
        })
        .clone()
}

fn log_lines() -> Vec<String> {
    String::from_utf8_lossy(&captured().lock().unwrap())
        .lines()
        .map(str::to_owned)
        .collect()
}

// =============================================================================================
// chat.escalate — negative first.
// =============================================================================================

#[sqlx::test]
async fn a_conversation_waiting_fifty_nine_minutes_is_not_escalated(pool: PgPool) {
    let w = env(pool).await;
    let now = OffsetDateTime::now_utc();
    let conversation = waiting_conversation(&w.pool, w.org, now - Duration::minutes(59)).await;

    assert_eq!(run_escalate(&w, now).await, 0);

    assert!(escalations(&w.pool, w.org).await.is_empty());
    assert_eq!(escalated_for(&w.pool, conversation).await, None);
    assert_eq!(template_count(&w.pool, "chat_waiting_staff").await, 0);
}

#[sqlx::test]
async fn an_escalated_episode_is_not_repeated_and_a_new_episode_escalates(pool: PgPool) {
    let w = env(pool).await;
    let now = OffsetDateTime::now_utc();
    let awaiting = now - Duration::minutes(90);
    let conversation = waiting_conversation(&w.pool, w.org, awaiting).await;

    assert_eq!(run_escalate(&w, now).await, 1);
    assert_eq!(escalations(&w.pool, w.org).await.len(), 1);
    let (waiting, marked) = episode(&w.pool, conversation).await;
    assert_eq!(
        marked, waiting,
        "the digest covered exactly this awaiting_since"
    );
    assert!(waiting.is_some());
    assert_eq!(template_count(&w.pool, "chat_waiting_staff").await, 1);

    // Open the hourly gate without waiting an hour, then run again: the episode is still covered.
    backdate_escalations(&w.pool, w.org, now - Duration::hours(2)).await;
    assert_eq!(run_escalate(&w, now + Duration::minutes(5)).await, 0);
    assert_eq!(escalations(&w.pool, w.org).await.len(), 1);
    assert_eq!(template_count(&w.pool, "chat_waiting_staff").await, 1);

    // A staff reply cleared the episode and the visitor wrote again: a new instant escalates again.
    let next_episode = now + Duration::minutes(6);
    set_awaiting(&w.pool, conversation, next_episode).await;
    assert_eq!(run_escalate(&w, now + Duration::minutes(120)).await, 1);
    assert_eq!(escalations(&w.pool, w.org).await.len(), 2);
    let (waiting, marked) = episode(&w.pool, conversation).await;
    assert_eq!(
        marked, waiting,
        "the new episode is marked, not the old one"
    );
    assert_eq!(template_count(&w.pool, "chat_waiting_staff").await, 2);
}

#[sqlx::test]
async fn two_overlapping_runs_send_one_digest(pool: PgPool) {
    let w = env(pool).await;
    let now = OffsetDateTime::now_utc();
    let _conversation = waiting_conversation(&w.pool, w.org, now - Duration::minutes(90)).await;

    let state = w.state();
    let deadline = Instant::now() + std::time::Duration::from_secs(30);
    let ctx = JobContext {
        state: &state,
        pool: &w.pool,
        started_at: now,
    };
    let (left, right) = tokio::join!(
        EscalateJob.run(ctx, deadline),
        EscalateJob.run(ctx, deadline)
    );
    assert_eq!(
        left.expect("left run") + right.expect("right run"),
        1,
        "the advisory lock and the hourly gate let one run claim"
    );

    assert_eq!(escalations(&w.pool, w.org).await.len(), 1, "one digest row");
    assert_eq!(
        template_count(&w.pool, "chat_waiting_staff").await,
        1,
        "one digest email per recipient"
    );
    assert_eq!(template_count(&w.pool, "chat_waiting_staff_sms").await, 1);
}

#[sqlx::test]
async fn only_verified_real_owners_admins_managers_and_support_receive_the_digest(pool: PgPool) {
    let w = env(pool).await;
    let now = OffsetDateTime::now_utc();
    let _admin = member(
        &w.pool,
        w.org,
        "admin",
        "ada.admin@chatjobs.test",
        "Ada Admin",
    )
    .await;
    let _manager = member(
        &w.pool,
        w.org,
        "manager",
        "rita.manager@chatjobs.test",
        "Rita Manager",
    )
    .await;
    let _support = member(
        &w.pool,
        w.org,
        "support",
        "sam.support@chatjobs.test",
        "Sam Support",
    )
    .await;
    // Cleaners and maintenance never see chat (`data-model.md` §10.8), even with usable contacts.
    let cleaner = member(
        &w.pool,
        w.org,
        "cleaner",
        "cara.cleaner@chatjobs.test",
        "Cara Cleaner",
    )
    .await;
    set_phone(&w.pool, cleaner, "+233241000021").await;
    let _maintenance = member(
        &w.pool,
        w.org,
        "maintenance",
        "moe.maint@chatjobs.test",
        "Moe Maint",
    )
    .await;

    // An admin whose email and phone were never verified.
    let unverified = insert_user(
        &w.pool,
        "sub-uma",
        "uma.unverified@chatjobs.test",
        "Uma Unverified",
    )
    .await;
    add_member(&w.pool, w.org, unverified, "admin").await;
    sqlx::query("UPDATE app.users SET phone = '+233241000022' WHERE id = $1")
        .bind(unverified)
        .execute(&w.pool)
        .await
        .unwrap();

    // An admin with a verified placeholder email: a phone-only account has no mailbox.
    let placeholder = insert_user(
        &w.pool,
        "sub-placeholder",
        "phone-abc@phone.ebaar.invalid",
        "Phone Only",
    )
    .await;
    verify_email(&w.pool, placeholder).await;
    add_member(&w.pool, w.org, placeholder, "admin").await;

    let _conversation = waiting_conversation(&w.pool, w.org, now - Duration::minutes(90)).await;
    assert_eq!(run_escalate(&w, now).await, 1);

    let rows = notification_rows(&w.pool).await;
    let recipients: Vec<&str> = rows.iter().map(|(_, _, masked)| masked.as_str()).collect();
    assert_eq!(
        template_count(&w.pool, "chat_waiting_staff").await,
        4,
        "owner, admin, manager and support: {recipients:?}"
    );
    assert_eq!(
        template_count(&w.pool, "chat_waiting_staff_sms").await,
        1,
        "only the owner has a verified +233 phone: {recipients:?}"
    );
    for expected in [
        "o***@chatjobs.test",
        "a***@chatjobs.test",
        "r***@chatjobs.test",
        "s***@chatjobs.test",
    ] {
        assert!(
            recipients.contains(&expected),
            "missing {expected}: {recipients:?}"
        );
    }
    for forbidden in [
        "c***@chatjobs.test",
        "m***@chatjobs.test",
        "u***@chatjobs.test",
    ] {
        assert!(
            !recipients.contains(&forbidden),
            "unexpected {forbidden}: {recipients:?}"
        );
    }
    assert!(
        !recipients
            .iter()
            .any(|masked| masked.contains("phone.ebaar.invalid")),
        "a placeholder address was mailed: {recipients:?}"
    );
}

#[sqlx::test]
async fn a_phone_outside_ghana_gets_no_digest_sms(pool: PgPool) {
    let w = env(pool).await;
    let now = OffsetDateTime::now_utc();
    let _admin = member(
        &w.pool,
        w.org,
        "admin",
        "ada.admin@chatjobs.test",
        "Ada Admin",
    )
    .await;
    set_phone(&w.pool, _admin, "+254801234567").await;
    let _conversation = waiting_conversation(&w.pool, w.org, now - Duration::minutes(90)).await;

    assert_eq!(run_escalate(&w, now).await, 1);

    assert_eq!(
        template_count(&w.pool, "chat_waiting_staff").await,
        2,
        "both staff still get the digest email"
    );
    let sms = sqlx::query_as::<_, (String, String)>(
        "SELECT to_char(created_at, 'YYYY-MM-DD'), recipient_masked
           FROM app.notification_log WHERE template = 'chat_waiting_staff_sms'",
    )
    .fetch_all(&w.pool)
    .await
    .unwrap();
    assert_eq!(sms.len(), 1, "only the +233 owner gets an SMS");
    assert_eq!(sms[0].1, "+23324*****01");
    assert!(
        notification_rows(&w.pool)
            .await
            .iter()
            .all(|(_, _, masked)| !masked.contains("+25480")),
        "the +254 number was texted"
    );
}

#[sqlx::test]
async fn the_digest_names_no_visitor_contact_or_message_text(pool: PgPool) {
    let w = env(pool).await;
    let now = OffsetDateTime::now_utc();
    let visitor = visitor(&w.pool, w.org, now).await;
    let conversation = insert_conv(
        &w.pool,
        w.org,
        visitor,
        &Conv {
            awaiting: Some(now - Duration::minutes(130)),
            contact_name: Some("Kwame Secret"),
            contact_email: Some("secret.visitor@example.com"),
            contact_phone: Some("+233244444444"),
            ..Conv::default()
        },
    )
    .await;
    insert_message(
        &w.pool,
        w.org,
        conversation,
        1,
        "visitor",
        None,
        "MY PRIVATE MESSAGE",
        now - Duration::minutes(130),
    )
    .await;

    let state = w.state();
    let ctx = Context::from_state(&state).unwrap();
    let email = RecordingEmail::new();
    let sms = RecordingSms::new();
    let sent = notifications::send_chat_waiting_digest_with(
        &ctx,
        w.org,
        1,
        Duration::minutes(130),
        true,
        &email,
        &sms,
    )
    .await;
    assert_eq!((sent.emails, sent.sms), (1, 1));

    let kept = email.sent();
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].to, OWNER_EMAIL);
    assert_eq!(kept[0].subject, "1 chat message waiting for a reply");
    assert!(
        kept[0]
            .text
            .contains("The oldest has waited 2 hours 10 minutes."),
        "{}",
        kept[0].text
    );
    assert!(
        kept[0]
            .text
            .contains(&format!("Open the chat inbox: {ADMIN_URL}/chat")),
        "{}",
        kept[0].text
    );
    assert!(
        kept[0]
            .text
            .contains("You get this because you can reply to website chats."),
        "{}",
        kept[0].text
    );
    for pii in [
        "Kwame",
        "Secret",
        "secret.visitor@example.com",
        "+233244444444",
        "MY PRIVATE MESSAGE",
        "@",
    ] {
        assert!(!kept[0].text.contains(pii), "the digest carries {pii}");
        assert!(!kept[0].html.contains(pii), "the digest carries {pii}");
        assert!(!kept[0].subject.contains(pii), "the digest carries {pii}");
    }
    assert_eq!(
        sms.sent()[0].text,
        format!("Ebaar Homes: 1 website chat waiting over an hour. Reply at {ADMIN_URL}/chat")
    );

    // The plural form is the other half of the contract copy.
    let plural = notifications::send_chat_waiting_digest_with(
        &ctx,
        w.org,
        3,
        Duration::minutes(130),
        false,
        &email,
        &sms,
    )
    .await;
    assert_eq!((plural.emails, plural.sms), (1, 0));
    let kept = email.sent();
    assert_eq!(kept.len(), 2);
    assert_eq!(kept[1].subject, "3 chat messages waiting for a reply");
    assert!(
        kept[1]
            .text
            .starts_with("3 conversations on the Ebaar Homes website chat have waited"),
        "{}",
        kept[1].text
    );
}

// =============================================================================================
// chat.escalate — the hourly gate, the SMS cap and the 24-hour worst case.
// =============================================================================================

#[sqlx::test]
async fn the_hourly_gate_claims_nothing_and_the_next_digest_includes_the_waiting_conversation(
    pool: PgPool,
) {
    let w = env(pool).await;
    let now = OffsetDateTime::now_utc();
    let awaiting = now - Duration::minutes(90);
    let conversation = waiting_conversation(&w.pool, w.org, awaiting).await;
    // A digest of this org went out 59 minutes ago.
    sqlx::query(
        "INSERT INTO app.chat_escalations (org_id, conversation_count, sms_sent, created_at)
         VALUES ($1, 1, false, $2 - interval '59 minutes')",
    )
    .bind(w.org)
    .bind(now)
    .execute(&w.pool)
    .await
    .unwrap();

    assert_eq!(run_escalate(&w, now).await, 0, "the gate stops the run");
    assert_eq!(escalations(&w.pool, w.org).await.len(), 1);
    assert_eq!(
        escalated_for(&w.pool, conversation).await,
        None,
        "a gated conversation is not claimed"
    );
    assert_eq!(template_count(&w.pool, "chat_waiting_staff").await, 0);

    // One minute later the hour is over: the conversation joins the next digest and only then is
    // marked notified.
    sqlx::query(
        "UPDATE app.chat_escalations SET created_at = $2 - interval '61 minutes' WHERE org_id = $1",
    )
    .bind(w.org)
    .bind(now)
    .execute(&w.pool)
    .await
    .unwrap();
    assert_eq!(run_escalate(&w, now + Duration::seconds(1)).await, 1);
    let rows = escalations(&w.pool, w.org).await;
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[1].conversation_count, 1);
    let (waiting, marked) = episode(&w.pool, conversation).await;
    assert_eq!(marked, waiting);
    assert!(waiting.is_some());
    assert_eq!(template_count(&w.pool, "chat_waiting_staff").await, 1);
}

#[sqlx::test]
async fn the_thirteenth_digest_of_the_day_goes_by_email_only_and_logs_one_error(pool: PgPool) {
    let w = env(pool).await;
    let now = OffsetDateTime::now_utc();
    // Twelve digests carried the SMS part in the last 24 hours; all are older than the hourly gate.
    for hours in 2..14 {
        sqlx::query(
            "INSERT INTO app.chat_escalations (org_id, conversation_count, sms_sent, created_at)
             VALUES ($1, 1, true, $2 - make_interval(hours => $3))",
        )
        .bind(w.org)
        .bind(now)
        .bind(hours)
        .execute(&w.pool)
        .await
        .unwrap();
    }
    let _conversation = waiting_conversation(&w.pool, w.org, now - Duration::minutes(90)).await;
    let _ = captured();

    assert_eq!(run_escalate(&w, now).await, 1);

    let rows = escalations(&w.pool, w.org).await;
    assert_eq!(rows.len(), 13);
    let digest = rows
        .iter()
        .find(|row| !row.sms_sent)
        .expect("the 13th digest");
    assert_eq!(digest.email_recipients, 1);
    assert_eq!(digest.sms_recipients, 0, "the cap withholds the SMS part");
    assert_eq!(template_count(&w.pool, "chat_waiting_staff").await, 1);
    assert_eq!(
        template_count(&w.pool, "chat_waiting_staff_sms").await,
        0,
        "no SMS row for the 13th digest"
    );

    let org = w.org.to_string();
    let lines: Vec<String> = log_lines()
        .into_iter()
        .filter(|line| {
            line.contains("chat escalation SMS daily cap reached") && line.contains(&org)
        })
        .collect();
    assert_eq!(lines.len(), 1, "one error line for this digest: {lines:?}");
    let line = &lines[0];
    assert!(line.contains("ERROR"), "{line}");
    assert!(!line.contains('@'), "the line carries an address: {line}");
    assert!(
        !line.contains("+233"),
        "the line carries a phone number: {line}"
    );
    assert!(!line.contains(OWNER_PHONE), "{line}");
    assert!(!line.contains("chatjobs.test"), "{line}");
}

#[sqlx::test]
async fn twenty_four_hours_of_anonymous_visitors_produce_at_most_24_digests_and_12_sms(
    pool: PgPool,
) {
    let w = env(pool).await;
    // A simulated clock: the tick reports the virtual instant and the job's SQL reads it, so a
    // visitor starting a conversation every five minutes for a day can be replayed without waiting.
    let start = datetime!(2026-12-02 00:00 UTC);
    let state = w.state();
    for step in 0..288_i64 {
        let at = start + Duration::minutes(step * 5);
        let _conversation = waiting_conversation(&w.pool, w.org, at - Duration::minutes(61)).await;
        run_with(&EscalateJob, &state, &w.pool, at).await;
    }

    let rows = escalations(&w.pool, w.org).await;
    assert_eq!(rows.len(), 24, "one digest per hour at most");
    assert!(rows.iter().all(|row| row.conversation_count > 0));

    let emails: i32 = rows.iter().map(|row| row.email_recipients).sum();
    let sms: i32 = rows.iter().map(|row| row.sms_recipients).sum();
    assert_eq!(emails, 24, "one digest email per staff member per hour");
    assert_eq!(sms, 12, "twelve SMS digests in any 24 hours");
    assert_eq!(
        template_count(&w.pool, "chat_waiting_staff").await,
        24,
        "one notification row per digest email"
    );
    assert_eq!(
        template_count(&w.pool, "chat_waiting_staff_sms").await,
        12,
        "one notification row per SMS digest"
    );
}

// =============================================================================================
// chat.visitor_followup — negative first (`data-model.md` §10.5.11, `providers.md` §8.1–§8.3).
// The rule (GE-25, owner 2026-12-02): the newest staff reply is unread, at least thirty minutes old,
// has no visitor message after it, and at most one follow-up episode goes out per six hours. Each
// episode sends an email when an address is reachable and a Ghana-mobile SMS when one is, both when
// both are; each channel at most once, and a claimed episode is never retried.
// =============================================================================================

const GHANA_MOBILE: &str = "+233241234567";
const NON_GHANA_MOBILE: &str = "+14155550123";

async fn conversation_with_reply(
    w: &World,
    staff: Uuid,
    now: OffsetDateTime,
    reply_age: Duration,
    spec: Conv<'_>,
) -> Uuid {
    let visitor = visitor(&w.pool, w.org, now).await;
    let conversation = insert_conv(&w.pool, w.org, visitor, &spec).await;
    insert_message(
        &w.pool,
        w.org,
        conversation,
        1,
        "visitor",
        None,
        "Can I check in early?",
        now - Duration::hours(2),
    )
    .await;
    insert_message(
        &w.pool,
        w.org,
        conversation,
        2,
        "staff",
        Some(staff),
        "Yes, from 1pm.",
        now - reply_age,
    )
    .await;
    conversation
}

async fn support_staff(w: &World) -> Uuid {
    member(
        &w.pool,
        w.org,
        "support",
        "sam.support@chatjobs.test",
        "Sam Support",
    )
    .await
}

async fn set_last_seq(pool: &PgPool, conversation: Uuid, seq: i32) {
    sqlx::query("UPDATE app.chat_conversations SET last_seq = $2 WHERE id = $1")
        .bind(conversation)
        .bind(seq)
        .execute(pool)
        .await
        .expect("set last_seq");
}

async fn follow_up_sms_rows(pool: &PgPool) -> Vec<(String, Option<String>)> {
    sqlx::query_as(
        "SELECT status::text, error FROM app.notification_log
          WHERE template = 'chat_reply_visitor_sms' ORDER BY created_at, id",
    )
    .fetch_all(pool)
    .await
    .expect("read the follow-up SMS rows")
}

async fn log_statuses(pool: &PgPool) -> Vec<(String, String, String, Option<String>)> {
    sqlx::query_as(
        "SELECT channel::text, template, status::text, error FROM app.notification_log
          ORDER BY created_at, id",
    )
    .fetch_all(pool)
    .await
    .expect("read the notification log statuses")
}

fn refused_provider_endpoints() -> ProviderEndpoints {
    ProviderEndpoints {
        plunk: "http://127.0.0.1:9".to_owned(),
        appstract_sms: "http://127.0.0.1:9".to_owned(),
        onesignal: "http://127.0.0.1:9".to_owned(),
        paystack: "http://127.0.0.1:9".to_owned(),
    }
}

struct SilentProvider {
    base_url: String,
    task: JoinHandle<()>,
}

impl SilentProvider {
    async fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind the silent provider");
        let addr = listener.local_addr().expect("silent provider address");
        let task = tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                tokio::spawn(async move {
                    let _held = stream;
                    tokio::time::sleep(std::time::Duration::from_secs(60)).await;
                });
            }
        });
        Self {
            base_url: format!("http://{addr}"),
            task,
        }
    }
}

impl Drop for SilentProvider {
    fn drop(&mut self) {
        self.task.abort();
    }
}

async fn live_state(
    w: &World,
    endpoints: ProviderEndpoints,
    providers: &[(&str, Value, &str)],
) -> AppState {
    let state = w
        .state()
        .with_encryption_key(Some(EncryptionKey::from_bytes([0x5a; 32])))
        .with_provider_endpoints(endpoints);
    let app = superhost::router().with_state(state.clone());
    let owner = token_for(&w.keys, "sub-owner", OWNER_EMAIL, "Owen Owner");
    for (provider, config, api_key) in providers {
        let (status, body) = send(
            &app,
            Method::PUT,
            &format!("/integrations/{provider}"),
            Some(owner.as_str()),
            Some(w.org),
            Some(json!({ "config": config, "secrets": { "apiKey": api_key }, "enabled": true })),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
    }
    state
}

fn plunk_config() -> Value {
    json!({ "fromEmail": "bookings@ebaarhomes.com", "fromName": "Ebaar Homes", "replyTo": null })
}

fn appstract_config() -> Value {
    json!({ "senderId": "EbaarHomes" })
}

async fn run_followup_within(
    state: &AppState,
    pool: &PgPool,
    at: OffsetDateTime,
    budget: std::time::Duration,
) -> u32 {
    let job = VisitorFollowupJob;
    let deadline = Instant::now() + budget;
    job.run(
        JobContext {
            state,
            pool,
            started_at: at,
        },
        deadline,
    )
    .await
    .expect("the job succeeds")
}

#[sqlx::test]
async fn a_reply_younger_than_thirty_minutes_is_not_followed_up(pool: PgPool) {
    let now = OffsetDateTime::now_utc();
    let w = env(pool).await;
    let staff = support_staff(&w).await;
    let conversation = conversation_with_reply(
        &w,
        staff,
        now,
        Duration::minutes(29),
        Conv {
            contact_name: Some("Ama Visitor"),
            contact_email: Some("ama.visitor@example.com"),
            last_seq: 2,
            read_seq: 1,
            ..Conv::default()
        },
    )
    .await;

    // Twenty-nine minutes old and unread: not due yet.
    assert_eq!(run_followup(&w, now).await, 0);
    assert_eq!(template_count(&w.pool, "chat_reply_visitor").await, 0);
    assert_eq!(notified(&w.pool, conversation).await, (0, None));

    // Thirty minutes old: exactly one email.
    assert_eq!(run_followup(&w, now + Duration::minutes(1)).await, 1);
    assert_eq!(template_count(&w.pool, "chat_reply_visitor").await, 1);
    assert_eq!(notified(&w.pool, conversation).await.0, 2);
}

#[sqlx::test]
async fn two_ticks_on_the_same_due_conversation_claim_and_send_once(pool: PgPool) {
    let now = OffsetDateTime::now_utc();
    let w = env(pool).await;
    let staff = support_staff(&w).await;
    conversation_with_reply(
        &w,
        staff,
        now,
        Duration::minutes(31),
        Conv {
            contact_email: Some("ama.visitor@example.com"),
            last_seq: 2,
            read_seq: 1,
            ..Conv::default()
        },
    )
    .await;

    assert_eq!(run_followup(&w, now).await, 1);
    assert_eq!(run_followup(&w, now).await, 0, "the claim already moved");
    assert_eq!(
        run_followup(&w, now + Duration::seconds(5)).await,
        0,
        "still inside six hours"
    );
    assert_eq!(notification_rows(&w.pool).await.len(), 1);
    assert_eq!(template_count(&w.pool, "chat_reply_visitor").await, 1);
}

#[sqlx::test]
async fn a_visitor_message_after_the_reply_stops_the_follow_up_even_when_it_was_never_read(
    pool: PgPool,
) {
    let now = OffsetDateTime::now_utc();
    let w = env(pool).await;
    let staff = support_staff(&w).await;
    let conversation = conversation_with_reply(
        &w,
        staff,
        now,
        Duration::minutes(40),
        Conv {
            contact_email: Some("ama.visitor@example.com"),
            last_seq: 3,
            read_seq: 0,
            ..Conv::default()
        },
    )
    .await;
    // The visitor wrote after the staff reply (seq 3 > 2). Their read sequence never moved.
    insert_message(
        &w.pool,
        w.org,
        conversation,
        3,
        "visitor",
        None,
        "Thanks, see you then.",
        now - Duration::minutes(35),
    )
    .await;

    assert_eq!(run_followup(&w, now).await, 0);
    assert_eq!(template_count(&w.pool, "chat_reply_visitor").await, 0);
    assert_eq!(notified(&w.pool, conversation).await, (0, None));
}

#[sqlx::test]
async fn a_read_reply_is_not_followed_up_over_the_read_sequence(pool: PgPool) {
    let now = OffsetDateTime::now_utc();
    let w = env(pool).await;
    let staff = support_staff(&w).await;
    let conversation = conversation_with_reply(
        &w,
        staff,
        now,
        Duration::minutes(40),
        Conv {
            contact_email: Some("ama.visitor@example.com"),
            last_seq: 2,
            read_seq: 2,
            ..Conv::default()
        },
    )
    .await;

    assert_eq!(run_followup(&w, now).await, 0);
    assert_eq!(template_count(&w.pool, "chat_reply_visitor").await, 0);
    assert_eq!(notified(&w.pool, conversation).await, (0, None));
}

#[sqlx::test]
async fn a_second_reply_in_the_same_episode_waits_six_hours_for_one_more_follow_up(pool: PgPool) {
    let t0 = OffsetDateTime::now_utc();
    let w = env(pool).await;
    let staff = support_staff(&w).await;
    let conversation = conversation_with_reply(
        &w,
        staff,
        t0,
        Duration::minutes(31),
        Conv {
            contact_email: Some("ama.visitor@example.com"),
            last_seq: 2,
            read_seq: 1,
            ..Conv::default()
        },
    )
    .await;
    assert_eq!(run_followup(&w, t0).await, 1, "the first reply");

    // A second staff reply ten minutes after the first, still unread: thirty-one minutes old at
    // t0 + 10 minutes, so only the six-hour floor holds it back.
    insert_message(
        &w.pool,
        w.org,
        conversation,
        3,
        "staff",
        Some(staff),
        "One more detail.",
        t0 - Duration::minutes(21),
    )
    .await;
    set_last_seq(&w.pool, conversation, 3).await;
    assert_eq!(run_followup(&w, t0 + Duration::minutes(10)).await, 0);
    assert_eq!(template_count(&w.pool, "chat_reply_visitor").await, 1);

    // Six hours later the visitor has written again, and staff reply after that message.
    let later = t0 + Duration::hours(6) + Duration::minutes(1);
    insert_message(
        &w.pool,
        w.org,
        conversation,
        4,
        "visitor",
        None,
        "Still there?",
        t0 + Duration::hours(2),
    )
    .await;
    set_last_seq(&w.pool, conversation, 4).await;
    insert_message(
        &w.pool,
        w.org,
        conversation,
        5,
        "staff",
        Some(staff),
        "Yes, we are here.",
        later - Duration::minutes(31),
    )
    .await;
    set_last_seq(&w.pool, conversation, 5).await;
    assert_eq!(run_followup(&w, later).await, 1);
    assert_eq!(template_count(&w.pool, "chat_reply_visitor").await, 2);
    assert_eq!(notified(&w.pool, conversation).await.0, 5);
}

#[sqlx::test]
async fn an_email_and_a_ghana_phone_send_one_email_and_one_sms_once_each(pool: PgPool) {
    let now = OffsetDateTime::now_utc();
    let w = env(pool).await;
    let staff = support_staff(&w).await;
    let conversation = conversation_with_reply(
        &w,
        staff,
        now,
        Duration::minutes(31),
        Conv {
            contact_email: Some("ama.visitor@example.com"),
            contact_phone: Some(GHANA_MOBILE),
            last_seq: 2,
            read_seq: 1,
            ..Conv::default()
        },
    )
    .await;

    assert_eq!(run_followup(&w, now).await, 1);
    let rows = log_statuses(&w.pool).await;
    assert_eq!(rows.len(), 2, "one email and one SMS: {rows:?}");
    assert_eq!(rows[0].0, "email");
    assert_eq!(rows[0].1, "chat_reply_visitor");
    assert_eq!(rows[1].0, "sms");
    assert_eq!(rows[1].1, "chat_reply_visitor_sms");
    assert_ne!(rows[1].2, "skipped", "{rows:?}");
    assert_ne!(rows[1].2, "failed", "{rows:?}");
    assert_eq!(notified(&w.pool, conversation).await.0, 2);

    // The episode is claimed: a later tick sends neither channel again.
    assert_eq!(run_followup(&w, now + Duration::minutes(1)).await, 0);
    assert_eq!(log_statuses(&w.pool).await.len(), 2);
}

#[sqlx::test]
async fn a_ghana_phone_without_an_email_gets_one_sms_through_the_sms_path(pool: PgPool) {
    let now = OffsetDateTime::now_utc();
    let w = env(pool).await;
    let staff = support_staff(&w).await;
    let conversation = conversation_with_reply(
        &w,
        staff,
        now,
        Duration::minutes(31),
        Conv {
            contact_name: Some("Ama Visitor"),
            contact_phone: Some(GHANA_MOBILE),
            last_seq: 2,
            read_seq: 1,
            ..Conv::default()
        },
    )
    .await;

    assert_eq!(run_followup(&w, now).await, 1);
    let rows = notification_rows(&w.pool).await;
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0].0, "sms");
    assert_eq!(rows[0].1, "chat_reply_visitor_sms");
    assert!(
        !rows[0].2.contains("241234567"),
        "the number is masked: {}",
        rows[0].2
    );
    let sms = follow_up_sms_rows(&w.pool).await;
    assert_eq!(sms.len(), 1);
    assert_ne!(sms[0].0, "skipped", "a Ghana mobile is sent: {sms:?}");
    assert_ne!(sms[0].0, "failed", "{sms:?}");
    assert_eq!(notified(&w.pool, conversation).await.0, 2);
}

#[sqlx::test]
async fn a_phone_outside_ghana_without_an_email_is_claimed_and_logged_skipped(pool: PgPool) {
    let now = OffsetDateTime::now_utc();
    let w = env(pool).await;
    let staff = support_staff(&w).await;
    let conversation = conversation_with_reply(
        &w,
        staff,
        now,
        Duration::minutes(31),
        Conv {
            contact_phone: Some(NON_GHANA_MOBILE),
            last_seq: 2,
            read_seq: 1,
            ..Conv::default()
        },
    )
    .await;

    assert_eq!(run_followup(&w, now).await, 1, "claimed");
    assert_eq!(notified(&w.pool, conversation).await.0, 2);
    let sms = follow_up_sms_rows(&w.pool).await;
    assert_eq!(sms.len(), 1, "one skipped row, no SMS: {sms:?}");
    assert_eq!(sms[0].0, "skipped");
    assert_eq!(sms[0].1.as_deref(), Some("sms.country"));
    assert_eq!(template_count(&w.pool, "chat_reply_visitor").await, 0);

    // The claim is kept: the next tick finds nothing.
    assert_eq!(run_followup(&w, now + Duration::minutes(1)).await, 0);
    assert_eq!(follow_up_sms_rows(&w.pool).await.len(), 1);
}

#[sqlx::test]
async fn a_conversation_with_no_reachable_contact_is_not_claimed_and_logs_nothing(pool: PgPool) {
    let now = OffsetDateTime::now_utc();
    let w = env(pool).await;
    let staff = support_staff(&w).await;
    let conversation = conversation_with_reply(
        &w,
        staff,
        now,
        Duration::minutes(31),
        Conv {
            contact_name: Some("Ama Visitor"),
            last_seq: 2,
            read_seq: 1,
            ..Conv::default()
        },
    )
    .await;

    assert_eq!(run_followup(&w, now).await, 0, "no email and no phone");
    assert_eq!(
        notified(&w.pool, conversation).await,
        (0, None),
        "not claimed"
    );
    assert!(
        notification_rows(&w.pool).await.is_empty(),
        "nothing logged"
    );

    // A linked guest counts only with a verified email (or a verified phone).
    let guest = insert_user(
        &w.pool,
        "sub-linked",
        "linked.guest@example.com",
        "Linked Guest",
    )
    .await;
    sqlx::query("UPDATE app.chat_conversations SET guest_user_id = $2 WHERE id = $1")
        .bind(conversation)
        .bind(guest)
        .execute(&w.pool)
        .await
        .unwrap();
    assert_eq!(
        run_followup(&w, now).await,
        0,
        "the guest's email is unverified"
    );

    verify_email(&w.pool, guest).await;
    assert_eq!(run_followup(&w, now).await, 1);
    assert_eq!(template_count(&w.pool, "chat_reply_visitor").await, 1);
}

#[sqlx::test]
async fn a_second_sms_to_the_same_number_within_a_day_is_skipped(pool: PgPool) {
    let now = OffsetDateTime::now_utc();
    let w = env(pool).await;
    let staff = support_staff(&w).await;
    let spec = || Conv {
        contact_phone: Some(GHANA_MOBILE),
        last_seq: 2,
        read_seq: 1,
        ..Conv::default()
    };
    let first = conversation_with_reply(&w, staff, now, Duration::minutes(31), spec()).await;
    let second = conversation_with_reply(&w, staff, now, Duration::minutes(31), spec()).await;

    assert_eq!(run_followup(&w, now).await, 2);
    let sms = follow_up_sms_rows(&w.pool).await;
    let skipped = sms.iter().filter(|row| row.0 == "skipped").count();
    let sent = sms.iter().filter(|row| row.0 != "skipped").count();
    assert_eq!(sent, 1, "one SMS to the number in 24 hours: {sms:?}");
    assert_eq!(skipped, 1, "the second is skipped: {sms:?}");
    // Both are claimed, so the skipped one is never retried.
    assert_eq!(notified(&w.pool, first).await.0, 2);
    assert_eq!(notified(&w.pool, second).await.0, 2);
}

#[sqlx::test]
async fn the_31st_sms_of_the_org_in_a_day_is_skipped_and_one_error_line_names_only_the_org(
    pool: PgPool,
) {
    // Install the capture before the run, so every line of it is kept.
    let _ = log_lines();
    let now = OffsetDateTime::now_utc();
    let w = env(pool).await;
    let staff = support_staff(&w).await;
    for step in 0..31_u32 {
        // Thirty-one distinct Ghana mobiles, so only the org cap can stop the thirty-first.
        let phone = format!("+2332{:08}", 41_000_000 + step);
        conversation_with_reply(
            &w,
            staff,
            now,
            Duration::minutes(31),
            Conv {
                contact_phone: Some(&phone),
                last_seq: 2,
                read_seq: 1,
                ..Conv::default()
            },
        )
        .await;
    }

    // The job takes twenty conversations a tick: run until nothing is due.
    let mut processed = 0;
    loop {
        let claimed = run_followup(&w, now).await;
        if claimed == 0 {
            break;
        }
        processed += claimed;
    }
    assert_eq!(processed, 31);

    let sms = follow_up_sms_rows(&w.pool).await;
    assert_eq!(sms.len(), 31, "{sms:?}");
    assert_eq!(sms.iter().filter(|row| row.0 == "skipped").count(), 1);
    assert_eq!(sms.iter().filter(|row| row.0 != "skipped").count(), 30);

    let org = w.org.to_string();
    let error_lines: Vec<String> = log_lines()
        .into_iter()
        .filter(|line| line.contains(&org) && line.contains("ERROR"))
        .collect();
    assert_eq!(error_lines.len(), 1, "one error line: {error_lines:?}");
    assert!(
        !error_lines[0].contains("+2332"),
        "no number in the log: {}",
        error_lines[0]
    );
}

#[sqlx::test]
async fn a_follow_up_run_logs_the_org_and_the_conversation_and_no_contact_or_text(pool: PgPool) {
    // Install the capture before the run, so every line of it is kept.
    let _ = log_lines();
    let now = OffsetDateTime::now_utc();
    let w = env(pool).await;
    let staff = member(
        &w.pool,
        w.org,
        "support",
        "logan.staffer@chatjobs.test",
        "Logan Staffer",
    )
    .await;
    let quoted = "Quoted body line for the log check";
    let email_chat = conversation_with_reply(
        &w,
        staff,
        now,
        Duration::minutes(31),
        Conv {
            contact_name: Some("Lena Visitor"),
            contact_email: Some("lena.visitor@example.com"),
            client_hash: Some("c1ea5e1c1ea5e1c1ea5e1c1ea5e1c1ea"),
            last_seq: 2,
            read_seq: 1,
            ..Conv::default()
        },
    )
    .await;
    sqlx::query("UPDATE app.chat_messages SET body = $2 WHERE conversation_id = $1 AND seq = 2")
        .bind(email_chat)
        .bind(quoted)
        .execute(&w.pool)
        .await
        .unwrap();
    let phone_chat = conversation_with_reply(
        &w,
        staff,
        now,
        Duration::minutes(31),
        Conv {
            contact_name: Some("Kwame Visitor"),
            contact_phone: Some("+233241239999"),
            last_seq: 2,
            read_seq: 1,
            ..Conv::default()
        },
    )
    .await;
    let _ = phone_chat;

    assert_eq!(run_followup(&w, now).await, 2);
    assert_eq!(notification_rows(&w.pool).await.len(), 2);

    let lines = log_lines().join("\n");
    for secret in [
        "lena.visitor@example.com",
        "Lena Visitor",
        "Kwame Visitor",
        "+233241239999",
        quoted,
        "Logan",
        "c1ea5e1c1ea5e1c1ea5e1c1ea5e1c1ea",
    ] {
        assert!(
            !lines.contains(secret),
            "{secret} reached the logs: {lines}"
        );
    }
}

#[sqlx::test]
async fn the_visitor_sms_is_gsm7_within_160_characters_and_names_no_staff(pool: PgPool) {
    let w = env(pool).await;
    let state = w.state();
    let ctx = Context::from_state(&state).unwrap();

    let recorder = RecordingSms::new();
    let status =
        notifications::send_chat_reply_visitor_sms_with(&ctx, w.org, GHANA_MOBILE, &recorder).await;
    assert_eq!(status, superhost::enums::NotificationStatus::Queued);

    let sent = recorder.sent();
    assert_eq!(sent.len(), 1, "{sent:?}");
    let text = &sent[0].text;
    assert_eq!(sent[0].to, GHANA_MOBILE);
    assert!(text.chars().count() <= 160, "{text}");
    assert!(text.is_ascii(), "GSM-7 only: {text}");
    assert!(
        !text.contains(['^', '{', '}', '\\', '[', '~', ']', '|']),
        "extension characters: {text}"
    );
    assert_eq!(
        text,
        "Ebaar Homes replied to your chat message. Open https://web.ebaar.test/?chat=open on the same device to read it."
    );
    assert!(!text.contains("Sam"), "no staff name: {text}");

    // A number outside Ghana never reaches the sender.
    let refused = RecordingSms::new();
    let status =
        notifications::send_chat_reply_visitor_sms_with(&ctx, w.org, NON_GHANA_MOBILE, &refused)
            .await;
    assert_eq!(status, superhost::enums::NotificationStatus::Skipped);
    assert!(refused.sent().is_empty());
}

#[sqlx::test]
async fn the_follow_up_quotes_three_staff_messages_with_first_names_and_never_texts(pool: PgPool) {
    let now = OffsetDateTime::now_utc();
    let w = env(pool).await;
    let kofi = member(
        &w.pool,
        w.org,
        "support",
        "kofi.staff@chatjobs.test",
        "Kofi Mensah",
    )
    .await;
    let esi = member(
        &w.pool,
        w.org,
        "manager",
        "esi.staff@chatjobs.test",
        "Esi Owusu",
    )
    .await;
    let visitor = visitor(&w.pool, w.org, now).await;
    let conversation = insert_conv(
        &w.pool,
        w.org,
        visitor,
        &Conv {
            contact_name: Some("Ama Visitor"),
            contact_email: Some("ama.visitor@example.com"),
            last_seq: 5,
            read_seq: 1,
            ..Conv::default()
        },
    )
    .await;
    insert_message(
        &w.pool,
        w.org,
        conversation,
        1,
        "visitor",
        None,
        "Hello",
        now - Duration::hours(2),
    )
    .await;
    insert_message(
        &w.pool,
        w.org,
        conversation,
        2,
        "staff",
        Some(kofi),
        &"x".repeat(600),
        now - Duration::minutes(31),
    )
    .await;
    insert_message(
        &w.pool,
        w.org,
        conversation,
        3,
        "staff",
        Some(esi),
        "We can do 3pm.",
        now - Duration::minutes(31),
    )
    .await;
    insert_message(
        &w.pool,
        w.org,
        conversation,
        4,
        "staff",
        Some(kofi),
        "Bring the booking reference.",
        now - Duration::minutes(31),
    )
    .await;
    insert_message(
        &w.pool,
        w.org,
        conversation,
        5,
        "staff",
        Some(esi),
        &format!("The longest message: {}", "y".repeat(600)),
        now - Duration::minutes(31),
    )
    .await;

    assert_eq!(run_followup(&w, now).await, 1);

    // The newest three unread staff messages, chronological in the email, the long one cut to 500.
    let quotes = followup_quotes(&w.pool, w.org, conversation, 1)
        .await
        .unwrap();
    assert_eq!(quotes.len(), 3);
    assert_eq!(quotes[0].staff_first_name, "Esi");
    assert_eq!(quotes[0].text, "We can do 3pm.");
    assert_eq!(quotes[1].staff_first_name, "Kofi");
    assert_eq!(quotes[1].text, "Bring the booking reference.");
    assert_eq!(quotes[2].staff_first_name, "Esi");
    assert_eq!(quotes[2].text.chars().count(), 500);
    assert!(quotes[2].text.starts_with("The longest message: y"));

    let rows = notification_rows(&w.pool).await;
    assert_eq!(rows.len(), 1, "email only, never SMS: {rows:?}");
    assert_eq!(rows[0].0, "email");
    assert_eq!(rows[0].1, "chat_reply_visitor");
    assert_eq!(rows[0].2, "a***@example.com");
    assert_eq!(template_count(&w.pool, "chat_reply_visitor").await, 1);
    let (seq, at) = notified(&w.pool, conversation).await;
    assert_eq!(seq, 5);
    assert!(at.is_some());

    // The rendered email is the contract copy, with the quotes and the website link.
    let state = w.state();
    let ctx = Context::from_state(&state).unwrap();
    let email = RecordingEmail::new();
    let borrowed: Vec<ChatQuote<'_>> = quotes
        .iter()
        .map(|quote| ChatQuote {
            staff_first_name: &quote.staff_first_name,
            text: &quote.text,
        })
        .collect();
    let message = ChatReplyMessage {
        org_id: w.org,
        to: "ama.visitor@example.com",
        name: "Ama Visitor",
        quotes: &borrowed,
    };
    let status = notifications::send_chat_reply_visitor_with(&ctx, &message, &email).await;
    assert_eq!(status, superhost::enums::NotificationStatus::Sent);
    let kept = email.sent();
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].subject, "Ebaar Homes replied to your message");
    assert!(
        kept[0].text.starts_with("Hello Ama Visitor,"),
        "{}",
        kept[0].text
    );
    assert!(
        kept[0]
            .text
            .contains("We replied to your message on the Ebaar Homes website:"),
        "{}",
        kept[0].text
    );
    assert!(
        kept[0].text.contains("Esi: We can do 3pm."),
        "{}",
        kept[0].text
    );
    assert!(
        kept[0]
            .text
            .contains(&format!("Continue the conversation: {WEB_URL}/?chat=open")),
        "{}",
        kept[0].text
    );
    assert!(
        kept[0]
            .text
            .contains("If you did not write to us, you can ignore this email."),
        "{}",
        kept[0].text
    );
    assert!(
        !kept[0].text.contains("ama.visitor@example.com"),
        "the follow-up quotes the contact back"
    );
}

#[sqlx::test]
async fn the_sms_cap_skips_the_text_and_the_email_still_goes_out(pool: PgPool) {
    let now = OffsetDateTime::now_utc();
    let w = env(pool).await;
    let staff = support_staff(&w).await;
    // The cap is one text per number in 24 hours: the first episode uses the number up.
    conversation_with_reply(
        &w,
        staff,
        now,
        Duration::minutes(31),
        Conv {
            contact_phone: Some(GHANA_MOBILE),
            last_seq: 2,
            read_seq: 1,
            ..Conv::default()
        },
    )
    .await;
    assert_eq!(run_followup(&w, now).await, 1);
    assert_eq!(follow_up_sms_rows(&w.pool).await.len(), 1);

    let second = conversation_with_reply(
        &w,
        staff,
        now,
        Duration::minutes(31),
        Conv {
            contact_email: Some("second.visitor@example.com"),
            contact_phone: Some(GHANA_MOBILE),
            last_seq: 2,
            read_seq: 1,
            ..Conv::default()
        },
    )
    .await;
    assert_eq!(run_followup(&w, now).await, 1);

    let sms = follow_up_sms_rows(&w.pool).await;
    assert_eq!(sms.len(), 2, "{sms:?}");
    assert_eq!(sms[1].0, "skipped", "{sms:?}");
    assert_eq!(sms[1].1.as_deref(), Some("sms.cap"), "{sms:?}");
    assert_eq!(
        template_count(&w.pool, "chat_reply_visitor").await,
        1,
        "the second episode's email goes out although its text is capped"
    );
    assert_eq!(notified(&w.pool, second).await.0, 2);
}

#[sqlx::test]
async fn a_failed_email_does_not_stop_the_sms_and_neither_channel_is_retried(pool: PgPool) {
    let now = OffsetDateTime::now_utc();
    let w = env(pool).await;
    let staff = support_staff(&w).await;
    let conversation = conversation_with_reply(
        &w,
        staff,
        now,
        Duration::minutes(31),
        Conv {
            contact_email: Some("ama.visitor@example.com"),
            contact_phone: Some(GHANA_MOBILE),
            last_seq: 2,
            read_seq: 1,
            ..Conv::default()
        },
    )
    .await;
    // Plunk is live and refuses every connection; AppStract is not configured, so the log sender
    // takes the text.
    let state = live_state(
        &w,
        refused_provider_endpoints(),
        &[("plunk", plunk_config(), "plunk_key_example_0002")],
    )
    .await;

    assert_eq!(run_with(&VisitorFollowupJob, &state, &w.pool, now).await, 1);
    let rows = log_statuses(&w.pool).await;
    assert_eq!(rows.len(), 2, "{rows:?}");
    assert_eq!(rows[0].0, "email");
    assert_eq!(rows[0].2, "failed", "{rows:?}");
    assert_eq!(rows[1].0, "sms", "the SMS is still attempted: {rows:?}");
    assert_ne!(rows[1].2, "failed", "{rows:?}");
    assert_ne!(rows[1].2, "skipped", "{rows:?}");
    assert_eq!(notified(&w.pool, conversation).await.0, 2);

    // Neither channel is retried on a later tick.
    assert_eq!(
        run_with(
            &VisitorFollowupJob,
            &state,
            &w.pool,
            now + Duration::minutes(1)
        )
        .await,
        0
    );
    assert_eq!(log_statuses(&w.pool).await.len(), 2);
}

#[sqlx::test]
async fn an_email_only_and_a_ghana_phone_only_each_send_exactly_one_message(pool: PgPool) {
    let now = OffsetDateTime::now_utc();
    let w = env(pool).await;
    let staff = support_staff(&w).await;
    let by_email = conversation_with_reply(
        &w,
        staff,
        now,
        Duration::minutes(31),
        Conv {
            contact_email: Some("email.only@example.com"),
            last_seq: 2,
            read_seq: 1,
            ..Conv::default()
        },
    )
    .await;
    let by_phone = conversation_with_reply(
        &w,
        staff,
        now,
        Duration::minutes(31),
        Conv {
            contact_phone: Some("+233551234567"),
            last_seq: 2,
            read_seq: 1,
            ..Conv::default()
        },
    )
    .await;

    assert_eq!(run_followup(&w, now).await, 2);
    let rows = log_statuses(&w.pool).await;
    assert_eq!(rows.len(), 2, "{rows:?}");
    assert_eq!(rows.iter().filter(|row| row.0 == "email").count(), 1);
    assert_eq!(
        rows.iter()
            .filter(|row| row.0 == "sms" && row.2 != "skipped")
            .count(),
        1,
        "{rows:?}"
    );
    assert_eq!(notified(&w.pool, by_email).await.0, 2);
    assert_eq!(notified(&w.pool, by_phone).await.0, 2);
}

#[sqlx::test]
async fn a_phone_outside_ghana_with_an_email_gets_the_email_and_one_skipped_sms(pool: PgPool) {
    let now = OffsetDateTime::now_utc();
    let w = env(pool).await;
    let staff = support_staff(&w).await;
    let conversation = conversation_with_reply(
        &w,
        staff,
        now,
        Duration::minutes(31),
        Conv {
            contact_email: Some("ama.visitor@example.com"),
            contact_phone: Some(NON_GHANA_MOBILE),
            last_seq: 2,
            read_seq: 1,
            ..Conv::default()
        },
    )
    .await;

    assert_eq!(run_followup(&w, now).await, 1);
    let rows = log_statuses(&w.pool).await;
    assert_eq!(rows.len(), 2, "{rows:?}");
    assert_eq!(rows[0].0, "email");
    assert_eq!(rows[0].1, "chat_reply_visitor");
    assert_ne!(rows[0].2, "failed", "{rows:?}");
    assert_eq!(rows[1].0, "sms");
    assert_eq!(rows[1].2, "skipped", "{rows:?}");
    assert_eq!(rows[1].3.as_deref(), Some("sms.country"), "{rows:?}");
    assert_eq!(notified(&w.pool, conversation).await.0, 2);
}

#[sqlx::test]
async fn a_timed_out_sms_is_logged_failed_and_still_counts_toward_the_cap(pool: PgPool) {
    let now = OffsetDateTime::now_utc();
    let w = env(pool).await;
    let staff = support_staff(&w).await;
    let silent = SilentProvider::start().await;
    let state = live_state(
        &w,
        ProviderEndpoints {
            appstract_sms: silent.base_url.clone(),
            onesignal: silent.base_url.clone(),
            ..refused_provider_endpoints()
        },
        &[(
            "appstract_sms",
            appstract_config(),
            "appstract_key_example_1234",
        )],
    )
    .await;
    let spec = || Conv {
        contact_phone: Some(GHANA_MOBILE),
        last_seq: 2,
        read_seq: 1,
        ..Conv::default()
    };

    // A four-second tick: the job claims, then the text gets about three seconds before the budget ends.
    let first = conversation_with_reply(&w, staff, now, Duration::minutes(31), spec()).await;
    assert_eq!(
        run_followup_within(&state, &w.pool, now, std::time::Duration::from_secs(4)).await,
        1
    );
    let sms = follow_up_sms_rows(&w.pool).await;
    assert_eq!(sms.len(), 1, "the timed-out attempt is logged: {sms:?}");
    assert_eq!(sms[0].0, "failed", "{sms:?}");
    assert!(sms[0].1.is_some(), "the failure says why: {sms:?}");
    assert_eq!(
        notified(&w.pool, first).await.0,
        2,
        "claimed, never retried"
    );

    // The same number again within 24 hours: the timed-out attempt counts toward the per-number cap.
    let second = conversation_with_reply(&w, staff, now, Duration::minutes(31), spec()).await;
    assert_eq!(
        run_followup_within(&state, &w.pool, now, std::time::Duration::from_secs(4)).await,
        1
    );
    let sms = follow_up_sms_rows(&w.pool).await;
    assert_eq!(sms.len(), 2, "{sms:?}");
    assert_eq!(sms[1].0, "skipped", "{sms:?}");
    assert_eq!(sms[1].1.as_deref(), Some("sms.cap"), "{sms:?}");
    assert_eq!(notified(&w.pool, second).await.0, 2);
}

#[sqlx::test]
async fn a_timed_out_email_is_logged_failed_and_the_sms_still_goes_out(pool: PgPool) {
    let now = OffsetDateTime::now_utc();
    let w = env(pool).await;
    let staff = support_staff(&w).await;
    let silent = SilentProvider::start().await;
    let state = live_state(
        &w,
        ProviderEndpoints {
            plunk: silent.base_url.clone(),
            ..refused_provider_endpoints()
        },
        &[("plunk", plunk_config(), "plunk_key_example_0002")],
    )
    .await;
    let conversation = conversation_with_reply(
        &w,
        staff,
        now,
        Duration::minutes(31),
        Conv {
            contact_email: Some("ama.visitor@example.com"),
            contact_phone: Some(GHANA_MOBILE),
            last_seq: 2,
            read_seq: 1,
            ..Conv::default()
        },
    )
    .await;

    assert_eq!(
        run_followup_within(&state, &w.pool, now, std::time::Duration::from_secs(4)).await,
        1
    );
    let rows = log_statuses(&w.pool).await;
    assert_eq!(rows.len(), 2, "{rows:?}");
    assert_eq!(rows[0].0, "email");
    assert_eq!(
        rows[0].2, "failed",
        "the timed-out email is logged: {rows:?}"
    );
    assert!(rows[0].3.is_some(), "{rows:?}");
    assert_eq!(rows[1].0, "sms");
    assert_ne!(rows[1].2, "failed", "the SMS still goes out: {rows:?}");
    assert_ne!(rows[1].2, "skipped", "{rows:?}");
    assert_eq!(notified(&w.pool, conversation).await.0, 2);
}

// =============================================================================================
// chat.purge (`data-model.md` §10.7).
// =============================================================================================

#[sqlx::test]
async fn the_daily_purge_follows_the_retention_rules_and_writes_one_audit_row(pool: PgPool) {
    let w = env(pool).await;
    let now = OffsetDateTime::now_utc();

    // A browser that never started a conversation, last seen 31 days ago.
    let stale = visitor(&w.pool, w.org, now - Duration::days(31)).await;
    // A browser whose only conversation has been idle for 25 months.
    let idle_visitor = visitor(&w.pool, w.org, now - Duration::days(40)).await;
    let idle_conversation = insert_conv(
        &w.pool,
        w.org,
        idle_visitor,
        &Conv {
            created_at: Some(now - Duration::days(800)),
            last_message_at: Some(now - Duration::days(760)),
            ..Conv::default()
        },
    )
    .await;
    // A browser with a recent conversation survives.
    let active = visitor(&w.pool, w.org, now - Duration::days(40)).await;
    let active_conversation = insert_conv(
        &w.pool,
        w.org,
        active,
        &Conv {
            created_at: Some(now - Duration::days(40)),
            last_message_at: Some(now - Duration::days(1)),
            ..Conv::default()
        },
    )
    .await;
    // `client_hash` goes two days after the conversation was created.
    let hashed = visitor(&w.pool, w.org, now).await;
    let old_hash_conversation = insert_conv(
        &w.pool,
        w.org,
        hashed,
        &Conv {
            client_hash: Some("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"),
            created_at: Some(now - Duration::days(3)),
            last_message_at: Some(now - Duration::days(1)),
            ..Conv::default()
        },
    )
    .await;
    let fresh = visitor(&w.pool, w.org, now).await;
    let fresh_hash_conversation = insert_conv(
        &w.pool,
        w.org,
        fresh,
        &Conv {
            client_hash: Some("bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"),
            created_at: Some(now - Duration::days(1)),
            last_message_at: Some(now - Duration::days(1)),
            ..Conv::default()
        },
    )
    .await;
    sqlx::query(
        "INSERT INTO app.chat_tickets (token_hash, org_id, kind, user_id, expires_at)
         VALUES (repeat('a', 64), $1, 'staff', $2, $3 - interval '1 minute'),
                (repeat('b', 64), $1, 'staff', $2, $3 + interval '1 hour')",
    )
    .bind(w.org)
    .bind(w.owner)
    .bind(now)
    .execute(&w.pool)
    .await
    .unwrap();

    assert_eq!(
        run_purge(&w, now).await,
        5,
        "1 ticket, 1 conversation, 2 browsers, 1 hash"
    );

    let visitors_left: Vec<Uuid> =
        sqlx::query_scalar("SELECT id FROM app.chat_visitors WHERE org_id = $1 ORDER BY id")
            .bind(w.org)
            .fetch_all(&w.pool)
            .await
            .unwrap();
    assert!(!visitors_left.contains(&stale));
    assert!(!visitors_left.contains(&idle_visitor));
    assert!(visitors_left.contains(&active));
    let conversations_left: Vec<Uuid> =
        sqlx::query_scalar("SELECT id FROM app.chat_conversations WHERE org_id = $1 ORDER BY id")
            .bind(w.org)
            .fetch_all(&w.pool)
            .await
            .unwrap();
    assert!(!conversations_left.contains(&idle_conversation));
    assert!(conversations_left.contains(&active_conversation));
    let old_hash: Option<String> =
        sqlx::query_scalar("SELECT client_hash FROM app.chat_conversations WHERE id = $1")
            .bind(old_hash_conversation)
            .fetch_one(&w.pool)
            .await
            .unwrap();
    let fresh_hash: Option<String> =
        sqlx::query_scalar("SELECT client_hash FROM app.chat_conversations WHERE id = $1")
            .bind(fresh_hash_conversation)
            .fetch_one(&w.pool)
            .await
            .unwrap();
    assert_eq!(old_hash, None, "cleared after two days");
    assert!(fresh_hash.is_some(), "kept while younger than two days");
    let tickets: Vec<String> =
        sqlx::query_scalar("SELECT token_hash FROM app.chat_tickets ORDER BY token_hash")
            .fetch_all(&w.pool)
            .await
            .unwrap();
    assert_eq!(tickets, vec!["b".repeat(64)]);

    let audits: Vec<(String, String, serde_json::Value)> = sqlx::query_as(
        "SELECT action, entity_type, changes FROM app.audit_log WHERE org_id = $1
          ORDER BY id",
    )
    .bind(w.org)
    .fetch_all(&w.pool)
    .await
    .unwrap();
    assert_eq!(audits.len(), 1);
    assert_eq!(audits[0].0, "retention.purge");
    assert_eq!(audits[0].1, "chat");
    assert_eq!(audits[0].2["after"]["tickets"], 1);
    assert_eq!(audits[0].2["after"]["conversations"], 1);
    assert_eq!(audits[0].2["after"]["visitors"], 2);
    assert_eq!(audits[0].2["after"]["clientHashes"], 1);

    // A second run the same day changes nothing new and writes its own one audit row.
    assert_eq!(run_purge(&w, now).await, 0);
    let audits: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM app.audit_log WHERE org_id = $1 AND action = 'retention.purge'",
    )
    .bind(w.org)
    .fetch_one(&w.pool)
    .await
    .unwrap();
    assert_eq!(audits, 2, "one audit row per run");
}

// =============================================================================================
// Registration.
// =============================================================================================

#[test]
fn the_chat_jobs_carry_the_contract_names_and_cadences() {
    assert_eq!(ESCALATE_JOB, "chat.escalate");
    assert_eq!(EscalateJob.name(), ESCALATE_JOB);
    assert_eq!(EscalateJob.cadence(), Cadence::EveryTick);
    assert_eq!(FOLLOWUP_JOB, "chat.visitor_followup");
    assert_eq!(VisitorFollowupJob.name(), FOLLOWUP_JOB);
    assert_eq!(VisitorFollowupJob.cadence(), Cadence::EveryTick);
    assert_eq!(PURGE_JOB, "chat.purge");
    assert_eq!(PurgeJob.name(), PURGE_JOB);
    assert_eq!(PurgeJob.cadence(), Cadence::Daily);
}
