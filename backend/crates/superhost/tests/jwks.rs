// Integration tests: an unwrap or expect failure is the test failure. clippy.toml exempts
// #[test] items only, so helpers in this test crate need the allow as well.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use common::*;
use superhost::auth::{HttpJwks, JwksSource};

type Reply = (u16, Duration, String);

fn serve(replies: Vec<Reply>) -> (String, Arc<AtomicUsize>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let addr = listener.local_addr().unwrap();
    let hits = Arc::new(AtomicUsize::new(0));
    let replies = Arc::new(replies);
    let counter = Arc::clone(&hits);
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let n = counter.fetch_add(1, Ordering::SeqCst);
            let replies = Arc::clone(&replies);
            std::thread::spawn(move || {
                let mut buf = [0u8; 4096];
                let _ = stream.read(&mut buf);
                let (status, delay, body) = replies[n.min(replies.len() - 1)].clone();
                std::thread::sleep(delay);
                let location = if (300..400).contains(&status) {
                    "Location: /elsewhere\r\n"
                } else {
                    ""
                };
                let response = format!(
                    "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nContent-Type: application/json\r\n{location}Connection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(response.as_bytes());
            });
        }
    });
    (format!("http://{addr}/jwks"), hits)
}

fn jwks_body(keys: &TestKeys) -> String {
    serde_json::to_string(&keys.jwks()).expect("JWKS serializes")
}

#[tokio::test]
async fn a_dead_jwks_endpoint_is_not_retried_on_every_request() {
    let (url, hits) = serve(vec![(500, Duration::ZERO, "down".into())]);
    let source = HttpJwks::new(url, reqwest::Client::new());
    for _ in 0..5 {
        assert!(source.keys(false).await.is_err(), "no keys yet");
    }
    assert_eq!(
        hits.load(Ordering::SeqCst),
        1,
        "one attempt, then the back-off applies"
    );
}

#[tokio::test]
async fn stale_keys_keep_serving_while_the_refresh_is_backed_off() {
    let keys = TestKeys::new();
    let (url, hits) = serve(vec![
        (200, Duration::ZERO, jwks_body(&keys)),
        (500, Duration::ZERO, "down".into()),
    ]);
    let source = HttpJwks::with_policy(
        url,
        reqwest::Client::new(),
        superhost::auth::JwksPolicy {
            ttl: Duration::ZERO,
            failure_backoff: Duration::from_secs(60),
        },
    );
    assert!(source.keys(false).await.is_ok(), "first fetch succeeds");
    for _ in 0..4 {
        let set = source.keys(false).await.expect("stale keys are served");
        assert_eq!(set.keys.len(), 1);
    }
    assert_eq!(
        hits.load(Ordering::SeqCst),
        2,
        "the success, one failed refresh, then no retries during the back-off"
    );
}

#[tokio::test]
async fn requests_do_not_queue_behind_a_slow_refresh_when_keys_are_known() {
    let keys = TestKeys::new();
    let (url, _hits) = serve(vec![
        (200, Duration::ZERO, jwks_body(&keys)),
        (500, Duration::from_millis(1500), "slow".into()),
    ]);
    let source = Arc::new(HttpJwks::with_policy(
        url,
        reqwest::Client::new(),
        superhost::auth::JwksPolicy {
            ttl: Duration::ZERO,
            failure_backoff: Duration::from_secs(60),
        },
    ));
    source.keys(false).await.expect("first fetch succeeds");

    let slow = {
        let source = Arc::clone(&source);
        tokio::spawn(async move { source.keys(false).await })
    };
    tokio::time::sleep(Duration::from_millis(100)).await;
    let started = Instant::now();
    let set = source.keys(false).await.expect("stale keys are served");
    assert_eq!(set.keys.len(), 1);
    assert!(
        started.elapsed() < Duration::from_millis(800),
        "served without waiting for the 1.5 s refresh"
    );
    let _ = slow.await;
}

#[tokio::test]
async fn the_shared_outbound_client_never_follows_redirects() {
    let (url, hits) = serve(vec![(302, Duration::ZERO, String::new())]);
    let state = superhost::state::AppState::new(None, None);
    let http = state.http.as_ref().expect("the JWKS client builds");
    let response = http.get(&url).send().await.expect("request completes");
    assert_eq!(response.status(), 302);
    assert_eq!(
        hits.load(Ordering::SeqCst),
        1,
        "the redirect target was not requested"
    );
}
