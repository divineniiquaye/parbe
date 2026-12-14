// Integration tests: an unwrap or expect failure is the test failure. clippy.toml exempts
// #[test] items only, so helpers in this test crate need the allow as well.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use axum::http::{Method, StatusCode};
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

const ROUTES: &[(&str, &str, bool)] = &[
    ("GET", "/me", false),
    ("POST", "/onboarding", false),
    ("GET", "/guest/me", false),
    ("GET", "/org", true),
    ("PATCH", "/org", true),
    ("GET", "/org/members", true),
    ("PATCH", "/org/members/{memberId}", true),
    ("DELETE", "/org/members/{memberId}", true),
    ("GET", "/org/invitations", true),
    ("POST", "/org/invitations", true),
    ("DELETE", "/org/invitations/{id}", true),
    ("GET", "/properties", true),
    ("POST", "/properties", true),
    ("GET", "/properties/{id}", true),
    ("PATCH", "/properties/{id}", true),
    ("DELETE", "/properties/{id}", true),
    ("GET", "/properties/{id}/checklist", true),
    ("PUT", "/properties/{id}/checklist", true),
    ("GET", "/listings", true),
    ("POST", "/listings", true),
    ("GET", "/listings/{id}", true),
    ("PATCH", "/listings/{id}", true),
    ("DELETE", "/listings/{id}", true),
    ("POST", "/listings/{id}/ical/sync", true),
    ("POST", "/listings/{id}/ical/rotate-token", true),
    ("GET", "/reservations", true),
    ("POST", "/reservations", true),
    ("GET", "/reservations/{id}", true),
    ("PATCH", "/reservations/{id}", true),
    ("POST", "/reservations/{id}/check-in", true),
    ("POST", "/reservations/{id}/check-out", true),
    ("POST", "/reservations/{id}/cancel", true),
    ("GET", "/blocks", true),
    ("POST", "/blocks", true),
    ("DELETE", "/blocks/{id}", true),
    ("GET", "/availability", true),
    ("GET", "/cleaning-tasks", true),
    ("POST", "/cleaning-tasks", true),
    ("GET", "/cleaning-tasks/{id}", true),
    ("PATCH", "/cleaning-tasks/{id}", true),
    ("POST", "/cleaning-tasks/{id}/status", true),
    ("PATCH", "/cleaning-tasks/{id}/items/{itemId}", true),
    ("GET", "/maintenance-tickets", true),
    ("POST", "/maintenance-tickets", true),
    ("GET", "/maintenance-tickets/{id}", true),
    ("PATCH", "/maintenance-tickets/{id}", true),
    ("POST", "/maintenance-tickets/{id}/comments", true),
    ("GET", "/uploads", true),
    ("POST", "/uploads", true),
    ("PATCH", "/uploads/{id}", true),
    ("DELETE", "/uploads/{id}", true),
    ("GET", "/dashboard", true),
    ("GET", "/audit", true),
];

const PUBLIC_ROUTE: (&str, &str) = ("GET", "/public/ical/{file}");

fn concrete(template: &str) -> String {
    let mut out = String::new();
    let mut rest = template;
    while let Some(start) = rest.find('{') {
        out.push_str(&rest[..start]);
        let end = rest[start..]
            .find('}')
            .map(|e| start + e)
            .unwrap_or(rest.len() - 1);
        if rest[start..=end].contains("file") {
            out.push_str(&format!("{}.ics", "0".repeat(64)));
        } else {
            out.push_str(&Uuid::new_v4().to_string());
        }
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    out
}

fn body_for(method: &str, path: &str) -> Option<Value> {
    match (method, path) {
        ("PUT", p) if p.ends_with("/checklist") => Some(json!({ "items": [] })),
        ("GET" | "DELETE", _) => None,
        _ => Some(json!({})),
    }
}

async fn fixture(pool: PgPool) -> (axum::Router, Uuid, String, String, String) {
    let keys = TestKeys::new();
    let owner = insert_user(&pool, "conf-owner", "conf-owner@example.com", "Owen").await;
    let org = insert_org(&pool, owner, "Conformance Org").await;
    let cleaner = insert_user(&pool, "conf-cln", "conf-cln@example.com", "Casey").await;
    add_member(&pool, org, cleaner, "cleaner").await;
    let fixit = insert_user(&pool, "conf-fix", "conf-fix@example.com", "Frank").await;
    add_member(&pool, org, fixit, "maintenance").await;
    let owner_token = token_for(&keys, "conf-owner", "conf-owner@example.com", "Owen");
    let cleaner_token = token_for(&keys, "conf-cln", "conf-cln@example.com", "Casey");
    let fixit_token = token_for(&keys, "conf-fix", "conf-fix@example.com", "Frank");
    let app = app(state_with_db(pool, &keys));
    (app, org, owner_token, cleaner_token, fixit_token)
}

#[sqlx::test]
async fn every_contract_route_is_mounted_and_answers(pool: PgPool) {
    let (app, org, owner, _, _) = fixture(pool).await;
    for (method, template, org_header) in ROUTES {
        let path = concrete(template);
        let method = Method::from_bytes(method.as_bytes()).unwrap();
        let (status, body) = send(
            &app,
            method.clone(),
            &path,
            Some(&owner),
            org_header.then_some(org),
            body_for(method.as_str(), template),
        )
        .await;
        assert_ne!(
            status,
            StatusCode::METHOD_NOT_ALLOWED,
            "{method} {template}"
        );
        assert!(
            !(status == StatusCode::NOT_FOUND && body == Value::Null),
            "{method} {template} is not mounted (router miss)"
        );
    }
}

#[sqlx::test]
async fn every_route_but_the_public_feed_requires_a_token(pool: PgPool) {
    let (app, org, _, _, _) = fixture(pool).await;
    for (method, template, org_header) in ROUTES {
        let path = concrete(template);
        let method = Method::from_bytes(method.as_bytes()).unwrap();
        let (status, body) = send(
            &app,
            method.clone(),
            &path,
            None,
            org_header.then_some(org),
            body_for(method.as_str(), template),
        )
        .await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{method} {template}");
        assert_eq!(
            body["error"]["code"], "UNAUTHENTICATED",
            "{method} {template}"
        );
    }
}

#[sqlx::test]
async fn the_public_feed_is_mounted_without_a_token(pool: PgPool) {
    let (app, _, _, _, _) = fixture(pool).await;
    let (method, template) = PUBLIC_ROUTE;
    let path = concrete(template);
    let (status, body) = send(
        &app,
        Method::from_bytes(method.as_bytes()).unwrap(),
        &path,
        None,
        None,
        None,
    )
    .await;
    assert_eq!(
        status,
        StatusCode::NOT_FOUND,
        "an unknown token is a 404 envelope, not a 401"
    );
    assert_eq!(body["error"]["code"], "NOT_FOUND");
}

#[sqlx::test]
async fn manager_surfaces_refuse_cleaners_and_maintenance(pool: PgPool) {
    let (app, org, _, cleaner, fixit) = fixture(pool).await;
    let forbidden = [
        (Method::GET, "/org/members".to_owned()),
        (Method::GET, "/org/invitations".to_owned()),
        (Method::PATCH, "/org".to_owned()),
        (Method::GET, "/reservations".to_owned()),
        (Method::GET, "/blocks".to_owned()),
        (
            Method::GET,
            format!(
                "/availability?propertyId={}&from=2026-12-01&to=2026-12-02",
                Uuid::new_v4()
            ),
        ),
        (Method::GET, "/audit".to_owned()),
    ];
    for token in [&cleaner, &fixit] {
        for (method, path) in &forbidden {
            let body = if *method == Method::PATCH {
                Some(json!({ "name": "x" }))
            } else {
                None
            };
            let (status, _) = send(&app, method.clone(), path, Some(token), Some(org), body).await;
            assert_eq!(status, StatusCode::FORBIDDEN, "{method} {path}");
        }
    }
}

const L10_ORG_ROUTES: &[(&str, &str)] = &[
    ("POST", "/org/invitations/{id}/resend"),
    ("GET", "/integrations"),
    ("PUT", "/integrations/plunk"),
    ("DELETE", "/integrations/plunk"),
    ("POST", "/integrations/plunk/test"),
    ("GET", "/notifications/log"),
];

#[sqlx::test]
async fn a_guest_token_is_refused_on_every_org_route(pool: PgPool) {
    let keys = TestKeys::new();
    let owner = insert_user(&pool, "conf-owner", "conf-owner@example.com", "Owen").await;
    let org = insert_org(&pool, owner, "Conformance Org").await;
    let app = app(state_with_db(pool.clone(), &keys));
    let guest = token_for(&keys, "conf-guest", "conf-guest@example.com", "Gina");
    let org_routes = ROUTES
        .iter()
        .filter(|(_, _, org_header)| *org_header)
        .map(|(method, template, _)| (*method, *template))
        .chain(L10_ORG_ROUTES.iter().copied());

    for (method, template) in org_routes {
        let path = concrete(template);
        let method = Method::from_bytes(method.as_bytes()).unwrap();
        for (header, expected) in [
            (Some(org), StatusCode::FORBIDDEN),
            (None, StatusCode::BAD_REQUEST),
        ] {
            let (status, body) = send(
                &app,
                method.clone(),
                &path,
                Some(&guest),
                header,
                body_for(method.as_str(), template),
            )
            .await;
            assert_eq!(status, expected, "{method} {template}: {body}");
        }
    }
    let members: i64 = sqlx::query_scalar("SELECT count(*) FROM app.members")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(members, 1, "the guest gained no membership");
}
