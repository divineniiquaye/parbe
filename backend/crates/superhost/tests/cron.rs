// Integration tests: an unwrap or expect failure is the test failure. clippy.toml exempts
// #[test] items only, so helpers in this test crate need the allow as well.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use axum::routing::get;
use serde_json::{Value, json};
use sqlx::PgPool;
use superhost::auth::WebService;
use superhost::jobs::tick;
use superhost::jobs::{Cadence, Job, JobContext, JobError, JobFuture, JobStatus};
use superhost::state::AppState;
use tokio::time::Instant;
use tower::ServiceExt;

use common::TestKeys;

const CRON: &str = "cron-secret-for-tests-0123456789abcdef";
const INTERNAL: &str = "internal-token-for-tests-0123456789abcdef";
const WEB_SERVICE: &str = "web-service-token-for-tests-0123456789";

fn state(pool: &PgPool, keys: &TestKeys) -> AppState {
    common::state_with_db(pool.clone(), keys)
        .with_cron_secret(Some(CRON))
        .with_internal_token(Some(INTERNAL))
        .with_web_service_token(Some(WEB_SERVICE))
}

fn internal(state: AppState) -> Router {
    superhost::internal::router().with_state(state)
}

async fn send(
    app: &Router,
    method: Method,
    uri: &str,
    headers: &[(&str, &str)],
) -> (StatusCode, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    for (name, value) in headers {
        builder = builder.header(*name, *value);
    }
    let response = app
        .clone()
        .oneshot(builder.body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let bytes = axum::body::to_bytes(response.into_body(), 1 << 20)
        .await
        .unwrap();
    let json = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).unwrap_or(Value::Null)
    };
    (status, json)
}

fn bearer(value: &str) -> String {
    format!("Bearer {value}")
}

async fn lease_rows(pool: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM app.job_leases")
        .fetch_one(pool)
        .await
        .unwrap()
}

#[derive(Clone, Copy)]
enum Outcome {
    Done(u32),
    Failed,
    Slow(u32, Duration),
}

struct TestJob {
    name: &'static str,
    cadence: Cadence,
    outcome: Outcome,
    runs: Arc<AtomicU32>,
}

impl TestJob {
    fn new(name: &'static str, cadence: Cadence, outcome: Outcome) -> Self {
        Self {
            name,
            cadence,
            outcome,
            runs: Arc::new(AtomicU32::new(0)),
        }
    }

    fn runs(&self) -> u32 {
        self.runs.load(Ordering::SeqCst)
    }
}

impl Job for TestJob {
    fn name(&self) -> &'static str {
        self.name
    }

    fn cadence(&self) -> Cadence {
        self.cadence
    }

    fn run<'a>(&'a self, _ctx: JobContext<'a>, _deadline: Instant) -> JobFuture<'a> {
        let runs = Arc::clone(&self.runs);
        let outcome = self.outcome;
        Box::pin(async move {
            runs.fetch_add(1, Ordering::SeqCst);
            match outcome {
                Outcome::Done(processed) => Ok(processed),
                Outcome::Failed => Err(JobError::failed("the test job failed")),
                Outcome::Slow(processed, wait) => {
                    tokio::time::sleep(wait).await;
                    Ok(processed)
                }
            }
        })
    }
}

// ---------------------------------------------------------------------------------------------
// `GET /internal/cron/tick` — the secret gate (`api.md` §21.2, §26).
// ---------------------------------------------------------------------------------------------

#[sqlx::test]
async fn a_tick_without_a_bearer_token_is_401_and_writes_no_lease(pool: PgPool) {
    let keys = TestKeys::new();
    let app = internal(state(&pool, &keys));

    let (status, body) = send(&app, Method::GET, "/cron/tick", &[]).await;

    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body["error"]["code"], "UNAUTHENTICATED");
    assert_eq!(lease_rows(&pool).await, 0);
}

#[sqlx::test]
async fn a_tick_with_a_wrong_secret_is_401_and_writes_no_lease(pool: PgPool) {
    let keys = TestKeys::new();
    let app = internal(state(&pool, &keys));
    let wrong = bearer(&"z".repeat(CRON.len()));

    let (status, body) = send(
        &app,
        Method::GET,
        "/cron/tick",
        &[("authorization", &wrong)],
    )
    .await;

    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body["error"]["code"], "UNAUTHENTICATED");
    assert_eq!(lease_rows(&pool).await, 0);
}

#[sqlx::test]
async fn the_internal_service_token_and_the_web_service_token_are_not_cron_secrets(pool: PgPool) {
    let keys = TestKeys::new();
    let app = internal(state(&pool, &keys));

    // `INTERNAL_SERVICE_TOKEN` is not accepted on the scheduler route (`api.md` §21.2).
    let internal_token = bearer(INTERNAL);
    let (status, body) = send(
        &app,
        Method::GET,
        "/cron/tick",
        &[("authorization", &internal_token)],
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "{body}");
    assert_eq!(body["error"]["code"], "UNAUTHENTICATED");

    // Nor is the web service token, in the header or in `Authorization`.
    let web = bearer(WEB_SERVICE);
    let (status, _) = send(
        &app,
        Method::GET,
        "/cron/tick",
        &[
            ("authorization", &web),
            ("x-web-service-token", WEB_SERVICE),
        ],
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(lease_rows(&pool).await, 0);
}

#[sqlx::test]
async fn an_unset_or_short_cron_secret_refuses_every_tick(pool: PgPool) {
    let keys = TestKeys::new();

    // Unset: even a well-formed call with the internal token is refused.
    let unset = common::state_with_db(pool.clone(), &keys).with_internal_token(Some(INTERNAL));
    let internal_token = bearer(INTERNAL);
    let (status, _) = send(
        &internal(unset),
        Method::GET,
        "/cron/tick",
        &[("authorization", &internal_token)],
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    // 31 characters: set, presented correctly, still refused.
    let short = "c".repeat(31);
    let short_state = common::state_with_db(pool.clone(), &keys).with_cron_secret(Some(&short));
    let short_bearer = bearer(&short);
    let (status, _) = send(
        &internal(short_state),
        Method::GET,
        "/cron/tick",
        &[("authorization", &short_bearer)],
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(lease_rows(&pool).await, 0);
}

#[sqlx::test]
async fn a_post_tick_is_405_and_writes_no_lease(pool: PgPool) {
    let keys = TestKeys::new();
    let app = internal(state(&pool, &keys));
    let token = bearer(CRON);

    let (status, _) = send(
        &app,
        Method::POST,
        "/cron/tick",
        &[("authorization", &token)],
    )
    .await;

    assert_eq!(status, StatusCode::METHOD_NOT_ALLOWED);
    assert_eq!(lease_rows(&pool).await, 0);
}

#[sqlx::test]
async fn a_valid_tick_reports_the_budget_and_runs_the_registry(pool: PgPool) {
    let keys = TestKeys::new();
    let app = internal(state(&pool, &keys));
    let token = bearer(CRON);

    let (status, body) = send(
        &app,
        Method::GET,
        "/cron/tick",
        &[("authorization", &token)],
    )
    .await;

    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["budgetMs"], 10_000);
    assert_eq!(body["deadlineHit"], false);
    assert!(
        body["startedAt"].as_str().is_some_and(|at| !at.is_empty()),
        "{body}"
    );
    // The registry grows with each job card (`registry.rs`); this test follows it rather than
    // naming jobs, so a later card only appends its own line there.
    let registered: Vec<&str> = superhost::jobs::registry::jobs()
        .iter()
        .map(|job| job.name())
        .collect();
    let reported: Vec<&str> = body["jobs"]
        .as_array()
        .expect("jobs array")
        .iter()
        .map(|row| row["job"].as_str().expect("job name"))
        .collect();
    assert_eq!(reported, registered, "{body}");
    for row in body["jobs"].as_array().unwrap() {
        assert_eq!(row["status"], "ok", "{body}");
        assert_eq!(row["note"], Value::Null, "{body}");
    }
    assert_eq!(
        lease_rows(&pool).await,
        i64::try_from(registered.len()).unwrap(),
        "every registered job takes its lease"
    );
}

// ---------------------------------------------------------------------------------------------
// The runner: leases, cadence, error isolation and the budget (`data-model.md` §10.7).
// ---------------------------------------------------------------------------------------------

#[sqlx::test]
async fn two_concurrent_ticks_run_a_job_once(pool: PgPool) {
    let keys = TestKeys::new();
    let state = common::state_with_db(pool.clone(), &keys);
    // Warm two connections so neither tick pays for connection setup while the other holds the
    // lease; a fresh connection can take longer than the job itself. The job holds the lease for
    // five seconds (inside the ten-second budget) so a second tick cannot acquire after an early
    // finish when the machine is loaded; the flake this replaces used 300 ms.
    let warm = vec![pool.acquire().await.unwrap(), pool.acquire().await.unwrap()];
    drop(warm);
    let job = Arc::new(TestJob::new(
        "test.lease",
        Cadence::EveryTick,
        Outcome::Slow(1, Duration::from_secs(5)),
    ));
    let jobs: Vec<Arc<dyn Job>> = vec![job.clone()];

    let (first, second) = tokio::join!(
        tick::run(&state, &jobs, tick::BUDGET),
        tick::run(&state, &jobs, tick::BUDGET),
    );

    let reports: Vec<_> = first
        .unwrap()
        .jobs
        .into_iter()
        .chain(second.unwrap().jobs)
        .collect();
    assert_eq!(
        job.runs(),
        1,
        "the lease lets exactly one tick run the job: {reports:?}"
    );
    assert_eq!(reports.len(), 2);
    let ran = reports
        .iter()
        .find(|report| report.status == JobStatus::Ok)
        .expect("one tick ran the job");
    assert_eq!(ran.processed, 1);
    let skipped = reports
        .iter()
        .find(|report| report.status == JobStatus::Skipped)
        .expect("the other tick skipped it");
    assert_eq!(skipped.note, Some("lease held"));

    let (status, processed, held): (Option<String>, i32, bool) = sqlx::query_as(
        "SELECT last_status, last_processed, leased_until IS NOT NULL
           FROM app.job_leases WHERE job = 'test.lease'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(status.as_deref(), Some("ok"));
    assert_eq!(processed, 1);
    assert!(!held, "the finish released the lease");
}

#[sqlx::test]
async fn an_every_tick_job_runs_on_every_tick(pool: PgPool) {
    let keys = TestKeys::new();
    let state = common::state_with_db(pool.clone(), &keys);
    let job = Arc::new(TestJob::new(
        "test.every",
        Cadence::EveryTick,
        Outcome::Done(3),
    ));
    let jobs: Vec<Arc<dyn Job>> = vec![job.clone()];

    let first = tick::run(&state, &jobs, tick::BUDGET).await.unwrap();
    let second = tick::run(&state, &jobs, tick::BUDGET).await.unwrap();

    assert_eq!(first.jobs[0].status, JobStatus::Ok);
    assert_eq!(second.jobs[0].status, JobStatus::Ok);
    assert_eq!(job.runs(), 2);
}

#[sqlx::test]
async fn a_daily_job_does_not_rerun_within_23_hours(pool: PgPool) {
    let keys = TestKeys::new();
    let state = common::state_with_db(pool.clone(), &keys);
    let job = Arc::new(TestJob::new("test.daily", Cadence::Daily, Outcome::Done(7)));
    let jobs: Vec<Arc<dyn Job>> = vec![job.clone()];

    let first = tick::run(&state, &jobs, tick::BUDGET).await.unwrap();
    assert_eq!(first.jobs[0].status, JobStatus::Ok);
    assert_eq!(first.jobs[0].processed, 7);

    let second = tick::run(&state, &jobs, tick::BUDGET).await.unwrap();
    assert_eq!(second.jobs[0].status, JobStatus::Skipped);
    assert_eq!(job.runs(), 1, "once per 23 h");

    // A finish older than 23 hours re-opens the gate.
    sqlx::query(
        "UPDATE app.job_leases SET last_finished_at = now() - interval '24 hours'
          WHERE job = 'test.daily'",
    )
    .execute(&pool)
    .await
    .unwrap();
    let third = tick::run(&state, &jobs, tick::BUDGET).await.unwrap();
    assert_eq!(third.jobs[0].status, JobStatus::Ok);
    assert_eq!(job.runs(), 2);
}

#[sqlx::test]
async fn a_failing_job_is_a_row_and_never_a_failed_tick(pool: PgPool) {
    let keys = TestKeys::new();
    let tick_state = common::state_with_db(pool.clone(), &keys);
    let job = Arc::new(TestJob::new(
        "test.fail",
        Cadence::EveryTick,
        Outcome::Failed,
    ));
    let jobs: Vec<Arc<dyn Job>> = vec![job.clone()];

    // The runner returns a report, not an error: a job error cannot fail the tick.
    let report = tick::run(&tick_state, &jobs, tick::BUDGET)
        .await
        .expect("the tick itself succeeds");
    let row = &report.jobs[0];
    assert_eq!(row.status, JobStatus::Error);
    assert_eq!(row.processed, 0);
    assert_eq!(row.job, "test.fail");

    let body = serde_json::to_value(&report).unwrap();
    assert_eq!(body["jobs"][0]["status"], "error");
    assert!(body["jobs"][0]["note"].is_null(), "{body}");
    assert_eq!(body["budgetMs"], 10_000);

    let (status, error): (Option<String>, Option<String>) = sqlx::query_as(
        "SELECT last_status, last_error FROM app.job_leases WHERE job = 'test.fail'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(status.as_deref(), Some("error"));
    let error = error.unwrap_or_default();
    assert!(!error.is_empty() && error.chars().count() <= 300, "{error}");

    // The route stays 200 for a well-formed call, so the scheduler does not retry the tick.
    let token = bearer(CRON);
    let app = internal(state(&pool, &keys));
    let (http, _) = send(
        &app,
        Method::GET,
        "/cron/tick",
        &[("authorization", &token)],
    )
    .await;
    assert_eq!(http, StatusCode::OK);
}

#[sqlx::test]
async fn a_tick_without_enough_budget_reports_the_job_skipped(pool: PgPool) {
    let keys = TestKeys::new();
    let state = common::state_with_db(pool.clone(), &keys);
    let job = Arc::new(TestJob::new(
        "test.budget",
        Cadence::EveryTick,
        Outcome::Done(1),
    ));
    let jobs: Vec<Arc<dyn Job>> = vec![job.clone()];

    // Less than the 3 s a job needs to start (`data-model.md` §10.7).
    let report = tick::run(&state, &jobs, Duration::from_secs(2))
        .await
        .unwrap();

    assert!(report.deadline_hit);
    assert_eq!(report.budget_ms, 2_000);
    assert_eq!(report.jobs[0].status, JobStatus::Skipped);
    assert_eq!(job.runs(), 0, "a job that cannot start never runs");
    assert_eq!(
        lease_rows(&pool).await,
        0,
        "a budget skip never takes a lease"
    );
}

// ---------------------------------------------------------------------------------------------
// The `WebService` extractor (`api.md` §21.2), over a test route.
// ---------------------------------------------------------------------------------------------

async fn web_route(service: WebService) -> axum::Json<Value> {
    axum::Json(json!({
        "guest": service.guest().map(|guest| guest.email.clone()),
    }))
}

fn web_app(state: AppState) -> Router {
    Router::new()
        .route("/web-service", get(web_route))
        .with_state(state)
}

#[sqlx::test]
async fn web_service_refuses_a_missing_wrong_unset_or_short_token(pool: PgPool) {
    let keys = TestKeys::new();

    // Missing.
    let app = web_app(state(&pool, &keys));
    let (status, body) = send(&app, Method::GET, "/web-service", &[]).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body["error"]["code"], "UNAUTHENTICATED");

    // Wrong.
    let wrong = "w".repeat(WEB_SERVICE.len());
    let (status, _) = send(
        &app,
        Method::GET,
        "/web-service",
        &[("x-web-service-token", &wrong)],
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    // The cron secret is not a web service token.
    let (status, _) = send(
        &app,
        Method::GET,
        "/web-service",
        &[("x-web-service-token", CRON)],
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    // Unset.
    let unset = web_app(common::state_with_db(pool.clone(), &keys));
    let (status, _) = send(
        &unset,
        Method::GET,
        "/web-service",
        &[("x-web-service-token", WEB_SERVICE)],
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    // 31 characters: set, presented correctly, still refused.
    let short = "s".repeat(31);
    let short_state =
        common::state_with_db(pool.clone(), &keys).with_web_service_token(Some(&short));
    let (status, _) = send(
        &web_app(short_state),
        Method::GET,
        "/web-service",
        &[("x-web-service-token", &short)],
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test]
async fn web_service_refuses_a_present_but_invalid_guest_jwt(pool: PgPool) {
    let keys = TestKeys::new();
    let app = web_app(state(&pool, &keys));

    // Not a token at all.
    let (status, body) = send(
        &app,
        Method::GET,
        "/web-service",
        &[
            ("x-web-service-token", WEB_SERVICE),
            ("authorization", &bearer("not-a-jwt")),
        ],
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body["error"]["code"], "UNAUTHENTICATED");

    // Well formed, signed by an untrusted key.
    let forged = common::sign_jwt(
        &keys.other,
        &common::eddsa_header(),
        &common::valid_claims("sub-forged", "forged@ebaarhomes.test", "Fora"),
    );
    let (status, _) = send(
        &app,
        Method::GET,
        "/web-service",
        &[
            ("x-web-service-token", WEB_SERVICE),
            ("authorization", &bearer(&forged)),
        ],
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test]
async fn web_service_accepts_the_token_with_and_without_a_guest(pool: PgPool) {
    let keys = TestKeys::new();
    let app = web_app(state(&pool, &keys));

    // Server-to-server with no signed-in visitor.
    let (status, body) = send(
        &app,
        Method::GET,
        "/web-service",
        &[("x-web-service-token", WEB_SERVICE)],
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(body["guest"].is_null(), "{body}");

    // A signed-in visitor is carried through.
    let guest = common::token_for(&keys, "sub-visitor", "visitor@ebaarhomes.test", "Vera");
    let (status, body) = send(
        &app,
        Method::GET,
        "/web-service",
        &[
            ("x-web-service-token", WEB_SERVICE),
            ("authorization", &bearer(&guest)),
        ],
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["guest"], "visitor@ebaarhomes.test");
}
