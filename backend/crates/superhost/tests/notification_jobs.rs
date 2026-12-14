// Integration tests: an unwrap or expect failure is the test failure. clippy.toml exempts
// #[test] items only, so helpers in this test crate need the allow as well.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::Router;
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;
use superhost::crypto::EncryptionKey;
use superhost::features::integrations::ProviderEndpoints;
use superhost::features::notifications::jobs::{PURGE_JOB, PurgeJob, RECONCILE_JOB, ReconcileJob};
use superhost::jobs::{Cadence, Job, JobContext, JobError};
use superhost::state::AppState;
use time::{Duration as TimeDuration, OffsetDateTime};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::task::JoinHandle;
use tokio::time::Instant;
use uuid::Uuid;

const INTERNAL: &str = "internal-token-for-tests-0123456789abcdef";
const WEBHOOK_SECRET: &str = "whsec_testsecret0000000000";
const EVENT_TOKEN: &str = "ev_token_for_tests-0123456789ABCDEFabcdef";

// ---------------------------------------------------------------------------------------------
// A stand-in provider: scripted answers and a record of every request it received.
// ---------------------------------------------------------------------------------------------

#[derive(Default)]
struct Script {
    answers: HashMap<String, (u16, String)>,
    seen: Vec<String>,
}

struct StandIn {
    base: String,
    script: Arc<Mutex<Script>>,
    _task: JoinHandle<()>,
}

impl StandIn {
    async fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let script = Arc::new(Mutex::new(Script::default()));
        let shared = Arc::clone(&script);
        let task = tokio::spawn(async move {
            loop {
                let Ok((mut stream, _)) = listener.accept().await else {
                    break;
                };
                let mut head = Vec::new();
                let mut chunk = [0u8; 1024];
                while !head.windows(4).any(|window| window == b"\r\n\r\n") && head.len() < 16384 {
                    let read = stream.read(&mut chunk).await.unwrap_or(0);
                    if read == 0 {
                        break;
                    }
                    head.extend_from_slice(&chunk[..read]);
                }
                let text = String::from_utf8_lossy(&head).to_string();
                let line = text.lines().next().unwrap_or_default().to_owned();
                let mut parts = line.split_whitespace();
                let method = parts.next().unwrap_or_default().to_owned();
                let path = parts
                    .next()
                    .unwrap_or_default()
                    .split('?')
                    .next()
                    .unwrap_or_default()
                    .to_owned();
                let key = format!("{method} {path}");
                let (status, body) = {
                    let mut script = shared.lock().unwrap();
                    script.seen.push(key.clone());
                    script
                        .answers
                        .get(&key)
                        .cloned()
                        .unwrap_or((404, "{}".to_owned()))
                };
                let reply = format!(
                    "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(reply.as_bytes()).await;
                let _ = stream.shutdown().await;
            }
        });
        Self {
            base,
            script,
            _task: task,
        }
    }

    fn answer(&self, method: &str, path: &str, status: u16, body: &str) {
        self.script
            .lock()
            .unwrap()
            .answers
            .insert(format!("{method} {path}"), (status, body.to_owned()));
    }

    fn seen(&self) -> Vec<String> {
        self.script.lock().unwrap().seen.clone()
    }

    fn endpoints(&self) -> ProviderEndpoints {
        ProviderEndpoints {
            plunk: self.base.clone(),
            appstract_sms: self.base.clone(),
            onesignal: self.base.clone(),
            paystack: self.base.clone(),
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Fixtures
// ---------------------------------------------------------------------------------------------

struct World {
    keys: TestKeys,
    pool: PgPool,
    org: Uuid,
    owner: String,
}

async fn world(pool: PgPool) -> World {
    let keys = TestKeys::new();
    let owner = insert_user(&pool, "sub-owner", "owner@ebaarhomes.test", "Owen").await;
    let org = insert_org(&pool, owner, "Ebaar Homes").await;
    World {
        owner: token_for(&keys, "sub-owner", "owner@ebaarhomes.test", "Owen"),
        keys,
        pool,
        org,
    }
}

fn state_for(world: &World, endpoints: ProviderEndpoints) -> AppState {
    state_with_db(world.pool.clone(), &world.keys)
        .with_app_env("development")
        .with_internal_token(Some(INTERNAL))
        .with_admin_url(Some("https://app.example.test"))
        .with_encryption_key(Some(EncryptionKey::from_bytes([0x5a; 32])))
        .with_provider_endpoints(endpoints)
}

async fn put_provider(app: &Router, world: &World, provider: &str, body: Value) {
    let (status, reply) = send(
        app,
        axum::http::Method::PUT,
        &format!("/integrations/{provider}"),
        Some(world.owner.as_str()),
        Some(world.org),
        Some(body),
    )
    .await;
    assert_eq!(status, axum::http::StatusCode::OK, "{reply}");
}

async fn appstract(app: &Router, world: &World, live: bool) {
    put_provider(
        app,
        world,
        "appstract_sms",
        json!({
            "config": { "senderId": "EbaarHomes" },
            "secrets": { "apiKey": "appstract_test_key_0000000000", "webhookSecret": WEBHOOK_SECRET },
            "enabled": live,
        }),
    )
    .await;
}

async fn onesignal(app: &Router, world: &World, live: bool) {
    put_provider(
        app,
        world,
        "onesignal",
        json!({
            "config": {
                "appId": "0f6b7c2e-9a1d-4c3b-8e5f-2a7d9c1b4e60",
                "emailFromAddress": "bookings@ebaarhomes.test",
                "smsFrom": "+233302123456",
            },
            "secrets": { "apiKey": "os_v2_app_test0000000000000000", "eventStreamToken": EVENT_TOKEN },
            "enabled": live,
        }),
    )
    .await;
}

async fn seed(
    pool: &PgPool,
    org: Uuid,
    provider: &str,
    message: &str,
    channel: &str,
    status: &str,
    created: OffsetDateTime,
) -> Uuid {
    let is_final = matches!(
        status,
        "delivered" | "undelivered" | "failed" | "expired" | "bounced" | "suppressed"
    );
    let log: Uuid = sqlx::query_scalar(
        "INSERT INTO app.notification_log
            (org_id, channel, provider, template, recipient_masked, recipient_hash, status, created_at)
         VALUES ($1, $2::app.notification_channel, $3, 'booking_confirmed_sms', '+23324*****67',
                 'hash-for-tests', $4::app.notification_status, $5)
         RETURNING id",
    )
    .bind(org)
    .bind(channel)
    .bind(provider)
    .bind(status)
    .bind(created)
    .fetch_one(pool)
    .await
    .unwrap();
    sqlx::query_scalar(
        "INSERT INTO app.notification_attempts
            (org_id, log_id, seq, provider, status, provider_message_id, sent_at, final_at,
             created_at, next_check_at)
         VALUES ($1, $2, 1, $3, $4::app.notification_status, $5, $6,
                 CASE WHEN $7 THEN $6 END, $6,
                 CASE WHEN $7 THEN NULL ELSE $6 + interval '10 minutes' END)
         RETURNING id",
    )
    .bind(org)
    .bind(log)
    .bind(provider)
    .bind(status)
    .bind(message)
    .bind(created)
    .bind(is_final)
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn row_of(
    pool: &PgPool,
    attempt: Uuid,
) -> (String, bool, Option<String>, Option<OffsetDateTime>, i16) {
    let (status, final_at, via, next, checks): (
        String,
        Option<OffsetDateTime>,
        Option<String>,
        Option<OffsetDateTime>,
        i16,
    ) = sqlx::query_as(
        "SELECT status::text, final_at, delivered_via, next_check_at, check_count
           FROM app.notification_attempts WHERE id = $1",
    )
    .bind(attempt)
    .fetch_one(pool)
    .await
    .unwrap();
    (status, final_at.is_some(), via, next, checks)
}

async fn events_of(pool: &PgPool, attempt: Uuid) -> Vec<(String, String, bool)> {
    sqlx::query_as(
        "SELECT source, status::text, applied FROM app.notification_status_events
          WHERE attempt_id = $1 ORDER BY recorded_at, id",
    )
    .bind(attempt)
    .fetch_all(pool)
    .await
    .unwrap()
}

async fn run_at(
    job: &dyn Job,
    state: &AppState,
    pool: &PgPool,
    started_at: OffsetDateTime,
) -> Result<u32, JobError> {
    job.run(
        JobContext {
            state,
            pool,
            started_at,
        },
        Instant::now() + Duration::from_secs(8),
    )
    .await
}

const MINUTE: i64 = 60;
const HOUR: i64 = 60 * MINUTE;

fn secs(from: OffsetDateTime, seconds: i64) -> OffsetDateTime {
    from + TimeDuration::seconds(seconds)
}

fn scenario_start() -> OffsetDateTime {
    let now = OffsetDateTime::now_utc();
    // Whole seconds, so the database round trip keeps the instants exact.
    OffsetDateTime::from_unix_timestamp(now.unix_timestamp() - 30 * HOUR).unwrap()
}

// ---------------------------------------------------------------------------------------------
// Reconcile: never sends; bounded; steps; provider errors; expiry.
// ---------------------------------------------------------------------------------------------

#[sqlx::test]
async fn reconcile_never_sends_and_only_reads_the_provider(pool: PgPool) {
    let w = world(pool).await;
    let stand_in = StandIn::start().await;
    stand_in.answer(
        "GET",
        "/v1/messages/msg_r1",
        200,
        r#"{"id":"msg_r1","status":"sent","test":false}"#,
    );
    let state = state_for(&w, stand_in.endpoints());
    // AppStract must be live for a check to run at all.
    enable_appstract_live(&w, &state).await;
    let start = scenario_start();
    let attempt = seed(
        &w.pool,
        w.org,
        "appstract_sms",
        "msg_r1",
        "sms",
        "sent",
        start,
    )
    .await;

    let processed = run_at(&ReconcileJob, &state, &w.pool, secs(start, 10 * MINUTE))
        .await
        .unwrap();
    assert_eq!(processed, 1);
    let seen = stand_in.seen();
    assert_eq!(seen, vec!["GET /v1/messages/msg_r1".to_owned()], "{seen:?}");
    assert!(
        seen.iter().all(|line| line.starts_with("GET ")),
        "a reconcile sent something: {seen:?}"
    );
    assert_eq!(row_of(&w.pool, attempt).await.0, "sent");
}

async fn enable_appstract_live(w: &World, state: &AppState) {
    let app = superhost::router().with_state(state.clone());
    appstract(&app, w, true).await;
}

async fn enable_both_live(w: &World, state: &AppState) {
    let app = superhost::router().with_state(state.clone());
    appstract(&app, w, true).await;
    onesignal(&app, w, true).await;
}

#[sqlx::test]
async fn a_tick_claims_at_most_ten_checks_and_at_most_four_onesignal(pool: PgPool) {
    let w = world(pool).await;
    let stand_in = StandIn::start().await;
    for index in 0..12 {
        stand_in.answer(
            "GET",
            &format!("/v1/messages/msg_a{index}"),
            200,
            r#"{"id":"x","status":"queued","test":false}"#,
        );
    }
    for index in 0..6 {
        stand_in.answer(
            "GET",
            &format!("/notifications/msg-o{index}"),
            200,
            r#"{"platform_delivery_stats":{"sms":{"sms_delivered":0,"rcs_delivered":0}}}"#,
        );
    }
    let state = state_for(&w, stand_in.endpoints());
    enable_both_live(&w, &state).await;
    let start = scenario_start();
    for index in 0..12 {
        seed(
            &w.pool,
            w.org,
            "appstract_sms",
            &format!("msg_a{index}"),
            "sms",
            "queued",
            start,
        )
        .await;
    }
    for index in 0..6 {
        seed(
            &w.pool,
            w.org,
            "onesignal",
            &format!("msg-o{index}"),
            "sms",
            "queued",
            start,
        )
        .await;
    }

    let processed = run_at(&ReconcileJob, &state, &w.pool, secs(start, 10 * MINUTE))
        .await
        .unwrap();
    let seen = stand_in.seen();
    let onesignal_checks = seen
        .iter()
        .filter(|line| line.starts_with("GET /notifications/"))
        .count();
    assert_eq!(processed, 10, "{seen:?}");
    assert_eq!(seen.len(), 10, "{seen:?}");
    assert!(
        onesignal_checks <= 4,
        "{onesignal_checks} OneSignal checks in one tick"
    );
}

#[sqlx::test]
async fn the_steps_are_ten_thirty_minutes_two_six_and_twenty_five_hours_then_expired(pool: PgPool) {
    let w = world(pool).await;
    let stand_in = StandIn::start().await;
    stand_in.answer(
        "GET",
        "/v1/messages/msg_s1",
        200,
        r#"{"id":"msg_s1","status":"sent","test":false}"#,
    );
    let state = state_for(&w, stand_in.endpoints());
    enable_appstract_live(&w, &state).await;
    let start = scenario_start();
    let attempt = seed(
        &w.pool,
        w.org,
        "appstract_sms",
        "msg_s1",
        "sms",
        "sent",
        start,
    )
    .await;

    // Check 1 at +10 minutes, then check 2 at +30, check 3 at +2 h, check 4 at +6 h, check 5 at +25 h.
    let steps = [10 * MINUTE, 30 * MINUTE, 2 * HOUR, 6 * HOUR, 25 * HOUR];
    let next_after = [30 * MINUTE, 2 * HOUR, 6 * HOUR, 25 * HOUR];
    for (index, due) in steps.iter().enumerate() {
        let processed = run_at(&ReconcileJob, &state, &w.pool, secs(start, *due))
            .await
            .unwrap();
        assert_eq!(processed, 1, "check {} ran", index + 1);
        let (status, final_set, _, next, checks) = row_of(&w.pool, attempt).await;
        assert_eq!(
            checks,
            i16::try_from(index + 1).unwrap(),
            "check count after check {}",
            index + 1
        );
        if index < 4 {
            assert_eq!(
                next,
                Some(secs(start, next_after[index])),
                "the next check after check {}",
                index + 1
            );
            assert_eq!(status, "sent");
            assert!(!final_set);
        }
    }
    let (status, final_set, _, next, _) = row_of(&w.pool, attempt).await;
    assert_eq!(
        status, "expired",
        "a still pending attempt expires after the 25 h check"
    );
    assert!(final_set);
    assert_eq!(next, None);
    assert_eq!(
        events_of(&w.pool, attempt).await.last().cloned(),
        Some(("reconcile".to_owned(), "expired".to_owned(), true))
    );
}

#[sqlx::test]
async fn a_provider_error_records_nothing_and_keeps_the_next_step(pool: PgPool) {
    let w = world(pool).await;
    let stand_in = StandIn::start().await;
    stand_in.answer("GET", "/v1/messages/msg_e1", 500, r#"{"error":"busy"}"#);
    let state = state_for(&w, stand_in.endpoints());
    enable_appstract_live(&w, &state).await;
    let start = scenario_start();
    let attempt = seed(
        &w.pool,
        w.org,
        "appstract_sms",
        "msg_e1",
        "sms",
        "sent",
        start,
    )
    .await;

    run_at(&ReconcileJob, &state, &w.pool, secs(start, 10 * MINUTE))
        .await
        .unwrap();
    let (status, final_set, _, next, checks) = row_of(&w.pool, attempt).await;
    assert_eq!((status.as_str(), final_set), ("sent", false));
    assert_eq!(
        next,
        Some(secs(start, 30 * MINUTE)),
        "the step after the error is kept"
    );
    assert_eq!(checks, 1);
    assert!(
        events_of(&w.pool, attempt).await.is_empty(),
        "an error wrote a status event"
    );
}

#[sqlx::test]
async fn a_provider_error_at_the_25_hour_check_still_expires_the_attempt(pool: PgPool) {
    let w = world(pool).await;
    let stand_in = StandIn::start().await;
    stand_in.answer("GET", "/v1/messages/msg_e2", 503, r#"{"error":"down"}"#);
    let state = state_for(&w, stand_in.endpoints());
    enable_appstract_live(&w, &state).await;
    let start = scenario_start();
    let attempt = seed(
        &w.pool,
        w.org,
        "appstract_sms",
        "msg_e2",
        "sms",
        "sent",
        start,
    )
    .await;
    // Four checks already done (the last at +6 h), so the next is the 25 h check.
    sqlx::query(
        "UPDATE app.notification_attempts SET check_count = 4, next_check_at = $2 WHERE id = $1",
    )
    .bind(attempt)
    .bind(secs(start, 25 * HOUR))
    .execute(&w.pool)
    .await
    .unwrap();

    run_at(&ReconcileJob, &state, &w.pool, secs(start, 25 * HOUR))
        .await
        .unwrap();
    assert_eq!(row_of(&w.pool, attempt).await.0, "expired");
}

#[sqlx::test]
async fn a_provider_answer_of_delivered_applies_and_stops_the_checks(pool: PgPool) {
    let w = world(pool).await;
    let stand_in = StandIn::start().await;
    stand_in.answer(
        "GET",
        "/v1/messages/msg_d1",
        200,
        r#"{"id":"msg_d1","status":"delivered","segments":1,"cost":{"amount":"0.04","currency":"GHS"},"errorCode":null,"sentAt":null,"deliveredAt":null,"test":false}"#,
    );
    let state = state_for(&w, stand_in.endpoints());
    enable_appstract_live(&w, &state).await;
    let start = scenario_start();
    let attempt = seed(
        &w.pool,
        w.org,
        "appstract_sms",
        "msg_d1",
        "sms",
        "sent",
        start,
    )
    .await;

    run_at(&ReconcileJob, &state, &w.pool, secs(start, 10 * MINUTE))
        .await
        .unwrap();
    let (status, final_set, via, next, _) = row_of(&w.pool, attempt).await;
    assert_eq!(
        (status.as_str(), final_set, via.as_deref()),
        ("delivered", true, Some("sms"))
    );
    assert_eq!(next, None);
    let cost: (Option<i64>, Option<String>) = sqlx::query_as(
        "SELECT cost_minor, cost_currency FROM app.notification_attempts WHERE id = $1",
    )
    .bind(attempt)
    .fetch_one(&w.pool)
    .await
    .unwrap();
    assert_eq!(cost, (Some(4), Some("GHS".to_owned())));
}

#[sqlx::test]
async fn a_reconcile_with_the_provider_switched_off_records_nothing_and_sends_nothing(
    pool: PgPool,
) {
    let w = world(pool).await;
    let stand_in = StandIn::start().await;
    let state = state_for(&w, stand_in.endpoints());
    let app = superhost::router().with_state(state.clone());
    appstract(&app, &w, false).await;
    let start = scenario_start();
    let attempt = seed(
        &w.pool,
        w.org,
        "appstract_sms",
        "msg_off",
        "sms",
        "sent",
        start,
    )
    .await;

    run_at(&ReconcileJob, &state, &w.pool, secs(start, 10 * MINUTE))
        .await
        .unwrap();
    assert!(
        stand_in.seen().is_empty(),
        "a switched-off provider was called: {:?}",
        stand_in.seen()
    );
    assert!(events_of(&w.pool, attempt).await.is_empty());
    assert_eq!(row_of(&w.pool, attempt).await.0, "sent");
}

#[sqlx::test]
async fn an_sms_delivered_without_a_channel_learns_rcs_or_sms_once(pool: PgPool) {
    let w = world(pool).await;
    let stand_in = StandIn::start().await;
    stand_in.answer(
        "GET",
        "/notifications/msg-rcs",
        200,
        r#"{"platform_delivery_stats":{"sms":{"rcs_delivered":1,"sms_delivered":0}}}"#,
    );
    stand_in.answer(
        "GET",
        "/notifications/msg-sms",
        200,
        r#"{"platform_delivery_stats":{"sms":{"rcs_delivered":0,"sms_delivered":1}}}"#,
    );
    let state = state_for(&w, stand_in.endpoints());
    enable_both_live(&w, &state).await;
    let start = scenario_start();
    let rcs = seed(
        &w.pool,
        w.org,
        "onesignal",
        "msg-rcs",
        "sms",
        "delivered",
        start,
    )
    .await;
    let sms = seed(
        &w.pool,
        w.org,
        "onesignal",
        "msg-sms",
        "sms",
        "delivered",
        start,
    )
    .await;
    // The webhook set the two-minute check; both are due now.
    for attempt in [rcs, sms] {
        sqlx::query("UPDATE app.notification_attempts SET next_check_at = $2 WHERE id = $1")
            .bind(attempt)
            .bind(secs(start, 2 * MINUTE))
            .execute(&w.pool)
            .await
            .unwrap();
    }

    run_at(&ReconcileJob, &state, &w.pool, secs(start, 2 * MINUTE))
        .await
        .unwrap();
    let rcs_row = row_of(&w.pool, rcs).await;
    let sms_row = row_of(&w.pool, sms).await;
    assert_eq!(rcs_row.0, "delivered");
    assert_eq!(rcs_row.2.as_deref(), Some("rcs"));
    assert_eq!(rcs_row.3, None, "the one extra check is used up");
    assert_eq!(sms_row.2.as_deref(), Some("sms"));
    assert_eq!(sms_row.3, None);
}

#[sqlx::test]
async fn an_overlapping_run_at_the_same_instant_claims_nothing_new(pool: PgPool) {
    let w = world(pool).await;
    let stand_in = StandIn::start().await;
    stand_in.answer(
        "GET",
        "/v1/messages/msg_twice",
        200,
        r#"{"id":"x","status":"sent","test":false}"#,
    );
    let state = state_for(&w, stand_in.endpoints());
    enable_appstract_live(&w, &state).await;
    let start = scenario_start();
    let attempt = seed(
        &w.pool,
        w.org,
        "appstract_sms",
        "msg_twice",
        "sms",
        "sent",
        start,
    )
    .await;

    let first = run_at(&ReconcileJob, &state, &w.pool, secs(start, 10 * MINUTE))
        .await
        .unwrap();
    let second = run_at(&ReconcileJob, &state, &w.pool, secs(start, 10 * MINUTE))
        .await
        .unwrap();
    assert_eq!((first, second), (1, 0));
    assert_eq!(stand_in.seen().len(), 1, "the same step was checked twice");
    assert_eq!(row_of(&w.pool, attempt).await.4, 1);
}

#[sqlx::test]
async fn a_tick_that_runs_out_of_budget_gives_its_unchecked_claims_back(pool: PgPool) {
    let w = world(pool).await;
    let stand_in = StandIn::start().await;
    let state = state_for(&w, stand_in.endpoints());
    enable_appstract_live(&w, &state).await;
    let start = scenario_start();
    let mut attempts = Vec::new();
    for index in 0..3 {
        stand_in.answer(
            "GET",
            &format!("/v1/messages/msg_b{index}"),
            200,
            r#"{"id":"x","status":"sent","test":false}"#,
        );
        attempts.push(
            seed(
                &w.pool,
                w.org,
                "appstract_sms",
                &format!("msg_b{index}"),
                "sms",
                "sent",
                start,
            )
            .await,
        );
    }

    // A deadline inside the minimum check budget: nothing is checked and every claim is put back.
    let context = JobContext {
        state: &state,
        pool: &w.pool,
        started_at: secs(start, 10 * MINUTE),
    };
    let error = ReconcileJob
        .run(context, Instant::now() + Duration::from_millis(50))
        .await
        .expect_err("a tick that ran out of budget reports partial");
    assert!(error.partial);
    assert_eq!(error.processed, 0);
    assert!(
        stand_in.seen().is_empty(),
        "a check ran past the budget: {:?}",
        stand_in.seen()
    );
    for attempt in &attempts {
        let (_, _, _, next, checks) = row_of(&w.pool, *attempt).await;
        assert_eq!(checks, 0, "the claim was not given back");
        assert_eq!(
            next,
            Some(secs(start, 10 * MINUTE)),
            "the check is due at the next tick"
        );
    }

    // The next tick runs all three.
    let processed = run_at(&ReconcileJob, &state, &w.pool, secs(start, 10 * MINUTE))
        .await
        .unwrap();
    assert_eq!(processed, 3);
}

// ---------------------------------------------------------------------------------------------
// Purge: retention boundaries, storefront scope, one audit row.
// ---------------------------------------------------------------------------------------------

#[sqlx::test]
async fn the_purge_removes_only_rows_past_their_retention(pool: PgPool) {
    let w = world(pool).await;
    let user = insert_user(&w.pool, "sub-member", "member@ebaarhomes.test", "Mina").await;
    let now = OffsetDateTime::now_utc();
    let days = |n: i64| now - TimeDuration::days(n);
    // (read_at, created_at, expect_kept)
    let inbox = [
        (Some(days(91)), days(100), false), // read more than 90 days ago
        (Some(days(89)), days(100), true),  // read 89 days ago, created 100 days ago
        (None, days(366), false),           // unread, created more than 365 days ago
        (None, days(364), true),            // unread, created 364 days ago
        (Some(days(2)), days(400), false),  // read recently but created more than 365 days ago
    ];
    let mut kept = Vec::new();
    for (index, (read, created, keep)) in inbox.iter().enumerate() {
        let id: Uuid = sqlx::query_scalar(
            "INSERT INTO app.notifications (org_id, user_id, audience, event, title, read_at, created_at)
             VALUES ($1, $2, 'staff', 'booking.requested', $3, $4, $5) RETURNING id",
        )
        .bind(w.org)
        .bind(user)
        .bind(format!("Row {index}"))
        .bind(*read)
        .bind(*created)
        .fetch_one(&w.pool)
        .await
        .unwrap();
        if *keep {
            kept.push(id);
        }
    }
    // Push subscriptions: revoked 31 days ago goes, revoked 29 days ago and live ones stay.
    let revoked_old: Uuid = sqlx::query_scalar(
        "INSERT INTO app.push_subscriptions (org_id, user_id, surface, subscription_id, revoked_at)
         VALUES ($1, $2, 'admin', '11111111-2222-4333-8444-555555555551', $3) RETURNING id",
    )
    .bind(w.org)
    .bind(user)
    .bind(days(31))
    .fetch_one(&w.pool)
    .await
    .unwrap();
    let revoked_recent: Uuid = sqlx::query_scalar(
        "INSERT INTO app.push_subscriptions (org_id, user_id, surface, subscription_id, revoked_at)
         VALUES ($1, $2, 'admin', '11111111-2222-4333-8444-555555555552', $3) RETURNING id",
    )
    .bind(w.org)
    .bind(user)
    .bind(days(29))
    .fetch_one(&w.pool)
    .await
    .unwrap();
    // Provider events: AppStract and OneSignal older than 30 days go; newer ones and other providers stay.
    for (provider, age, id) in [
        ("appstract_sms", 31, "evt-old-appstract"),
        ("appstract_sms", 29, "evt-new-appstract"),
        ("onesignal", 31, "evt-old-onesignal"),
        ("paystack", 60, "evt-old-paystack"),
    ] {
        sqlx::query(
            "INSERT INTO app.provider_events (provider, provider_event_id, payload, status, created_at)
             VALUES ($1::app.provider, $2, '{}'::jsonb, 'processed', $3)",
        )
        .bind(provider)
        .bind(id)
        .bind(days(age))
        .execute(&w.pool)
        .await
        .unwrap();
    }

    let state = state_for(&w, unreachable_endpoints());
    let removed = run_at(&PurgeJob, &state, &w.pool, now).await.unwrap();
    assert_eq!(
        removed,
        3 + 1 + 2,
        "in-app rows, push subscriptions and provider events"
    );

    let left: Vec<Uuid> =
        sqlx::query_scalar("SELECT id FROM app.notifications WHERE user_id = $1 ORDER BY title")
            .bind(user)
            .fetch_all(&w.pool)
            .await
            .unwrap();
    assert_eq!(left.len(), kept.len());
    for id in &kept {
        assert!(left.contains(id), "a row inside its retention was removed");
    }
    let push_left: Vec<Uuid> =
        sqlx::query_scalar("SELECT id FROM app.push_subscriptions WHERE user_id = $1")
            .bind(user)
            .fetch_all(&w.pool)
            .await
            .unwrap();
    assert!(!push_left.contains(&revoked_old));
    assert!(push_left.contains(&revoked_recent));
    let events: Vec<String> = sqlx::query_scalar(
        "SELECT provider_event_id FROM app.provider_events ORDER BY provider_event_id",
    )
    .fetch_all(&w.pool)
    .await
    .unwrap();
    assert_eq!(events, ["evt-new-appstract", "evt-old-paystack"]);
}

#[sqlx::test]
async fn the_purge_writes_one_retention_audit_row_and_a_second_run_removes_nothing(pool: PgPool) {
    let w = world(pool).await;
    let user = insert_user(&w.pool, "sub-member", "member@ebaarhomes.test", "Mina").await;
    sqlx::query(
        "INSERT INTO app.notifications (org_id, user_id, audience, event, title, created_at)
         VALUES ($1, $2, 'staff', 'booking.requested', 'Old', now() - interval '400 days')",
    )
    .bind(w.org)
    .bind(user)
    .execute(&w.pool)
    .await
    .unwrap();
    let state = state_for(&w, unreachable_endpoints());

    assert_eq!(
        run_at(&PurgeJob, &state, &w.pool, OffsetDateTime::now_utc())
            .await
            .unwrap(),
        1
    );
    assert_eq!(
        run_at(&PurgeJob, &state, &w.pool, OffsetDateTime::now_utc())
            .await
            .unwrap(),
        0
    );
    let audits: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM app.audit_log WHERE org_id = $1 AND action = 'retention.purge'",
    )
    .bind(w.org)
    .fetch_one(&w.pool)
    .await
    .unwrap();
    assert_eq!(
        audits, 1,
        "one audit row for the run that deleted something"
    );
}

#[test]
fn the_job_names_cadences_and_registry_order_match_the_contract() {
    assert_eq!(RECONCILE_JOB, "notifications.reconcile");
    assert_eq!(PURGE_JOB, "notifications.purge");
    assert_eq!(ReconcileJob.cadence(), Cadence::EveryTick);
    assert_eq!(PurgeJob.cadence(), Cadence::Daily);
    let names: Vec<&str> = superhost::jobs::registry::jobs()
        .iter()
        .map(|job| job.name())
        .collect();
    let analytics = names
        .iter()
        .position(|name| *name == "analytics.purge")
        .expect("analytics.purge");
    let reconcile = names
        .iter()
        .position(|name| *name == "notifications.reconcile")
        .expect("reconcile");
    let purge = names
        .iter()
        .position(|name| *name == "notifications.purge")
        .expect("purge");
    assert!(analytics < reconcile && reconcile < purge, "{names:?}");
    assert_eq!(
        names.len(),
        names.iter().collect::<std::collections::HashSet<_>>().len()
    );
}

#[sqlx::test]
async fn a_storefront_less_database_has_nothing_to_reconcile_or_purge(pool: PgPool) {
    let keys = TestKeys::new();
    let state = state_with_db(pool.clone(), &keys).with_provider_endpoints(unreachable_endpoints());
    assert_eq!(
        run_at(&ReconcileJob, &state, &pool, OffsetDateTime::now_utc())
            .await
            .unwrap(),
        0
    );
    assert_eq!(
        run_at(&PurgeJob, &state, &pool, OffsetDateTime::now_utc())
            .await
            .unwrap(),
        0
    );
}

fn unreachable_endpoints() -> ProviderEndpoints {
    ProviderEndpoints {
        plunk: "http://127.0.0.1:9".to_owned(),
        appstract_sms: "http://127.0.0.1:9".to_owned(),
        onesignal: "http://127.0.0.1:9".to_owned(),
        paystack: "http://127.0.0.1:9".to_owned(),
    }
}
