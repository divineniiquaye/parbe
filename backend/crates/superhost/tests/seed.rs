// Integration tests: an unwrap or expect failure is the test failure. clippy.toml exempts
// #[test] items only, so helpers in this test crate need the allow as well.
#![allow(clippy::unwrap_used, clippy::expect_used)]

#[path = "../src/seed/mod.rs"]
mod seed;

use serde_json::Value;
use sqlx::PgPool;
use superhost::crypto::{Aad, EncryptionKey, Sealed};
use time::{Date, Duration, OffsetDateTime};
use uuid::Uuid;

const KEY_B64: &str = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=";

type SettingRow = (Uuid, String, Vec<u8>, Vec<u8>, Value);

type MirrorRow = (String, i64, i16, Option<bool>, Option<bool>);

fn key() -> EncryptionKey {
    EncryptionKey::from_base64(KEY_B64).unwrap()
}

fn guards(app_env: &str, orchestrator: bool) -> seed::Guards {
    seed::Guards {
        app_env: app_env.to_owned(),
        orchestrator,
        ..seed::Guards::default()
    }
}

fn bootstrap_options() -> seed::Options {
    seed::Options {
        mode: seed::Mode::StorefrontBootstrap,
        owner_email: Some("owner@ebaar.example".into()),
        expect_key_check: Some(key().key_check().unwrap()),
    }
}

fn provider_keys() -> seed::ProviderKeys {
    seed::ProviderKeys {
        encryption: Some(key()),
        plunk: Some("sk_test_plunk_12345678".into()),
        appstract: Some("test_appstract_key_12345678".into()),
    }
}

#[test]
fn an_unrecognised_app_env_reads_as_production() {
    let guards =
        seed::Guards::from_lookup(|key| (key == "APP_ENV").then(|| "Development".to_owned()));
    assert_eq!(guards.app_env, "production");
    assert!(!guards.orchestrator);
}

#[test]
fn the_demo_seed_refuses_production() {
    let err =
        seed::check_guards(&seed::Options::default(), &guards("production", false)).unwrap_err();
    assert!(matches!(err, seed::SeedError::Refused(_)), "{err}");
    assert!(
        seed::check_guards(&seed::Options::default(), &guards("preview", false)).is_ok(),
        "preview keeps the demo seed"
    );
    assert!(seed::check_guards(&seed::Options::default(), &guards("development", false)).is_ok());
}

#[test]
fn the_bootstrap_and_the_removals_are_orchestrator_only() {
    let options = bootstrap_options();
    assert!(
        seed::check_guards(&options, &guards("production", false)).is_err(),
        "no SUPERHOST_ORCHESTRATOR=1"
    );
    let mut env = guards("production", true);
    env.encryption_key = Some(KEY_B64.into());
    assert!(seed::check_guards(&options, &env).is_ok());

    for mode in [
        seed::Mode::RemoveLegacyDemo,
        seed::Mode::RemoveLegacyUsersMirror,
    ] {
        let removal = seed::Options {
            mode,
            owner_email: None,
            expect_key_check: None,
        };
        assert!(seed::check_guards(&removal, &guards("production", false)).is_err());
        assert!(seed::check_guards(&removal, &guards("production", true)).is_ok());
    }
}

#[test]
fn provider_keys_need_the_master_key_and_the_production_key_check() {
    let mut env = guards("production", true);
    env.plunk_key = Some("sk_test_plunk_12345678".into());
    let options = bootstrap_options();
    let err = seed::check_guards(&options, &env).unwrap_err();
    assert!(err.to_string().contains("APP_ENCRYPTION_KEY"), "{err}");

    env.encryption_key = Some(KEY_B64.into());
    let no_expect = seed::Options {
        expect_key_check: None,
        ..options.clone()
    };
    let err = seed::check_guards(&no_expect, &env).unwrap_err();
    assert!(err.to_string().contains("expect-key-check"), "{err}");

    let wrong = seed::Options {
        expect_key_check: Some("00".repeat(16)),
        ..options.clone()
    };
    assert!(seed::check_guards(&wrong, &env).is_err());
    assert!(seed::check_guards(&options, &env).is_ok());

    let local_env = seed::Guards {
        plunk_key: Some("sk_test_plunk_12345678".into()),
        ..guards("development", false)
    };
    assert!(
        seed::check_guards(&seed::Options::default(), &local_env).is_err(),
        "the local seed refuses provider keys without APP_ENCRYPTION_KEY"
    );
}

#[sqlx::test]
async fn bootstrap_creates_the_org_invitation_and_providers_and_is_idempotent(pool: PgPool) {
    let keys = provider_keys();
    let first = seed::bootstrap(&pool, "owner@ebaar.example", &keys)
        .await
        .unwrap();
    assert!(first.org_created);
    assert!(first.invitation_created);
    assert_eq!(first.providers_created, 2);

    let org: Uuid = sqlx::query_scalar("SELECT id FROM app.organizations WHERE is_storefront")
        .fetch_one(&pool)
        .await
        .unwrap();
    let invitation: (String, String, String) =
        sqlx::query_as("SELECT email, role::text, status::text FROM app.invitations")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(
        invitation,
        (
            "owner@ebaar.example".into(),
            "owner".into(),
            "pending".into()
        )
    );
    let system: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM app.users WHERE auth_user_id = 'system:bootstrap'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(system, 1);

    let settings: Vec<SettingRow> = sqlx::query_as(
        "SELECT id, provider::text, secret_ciphertext, secret_nonce, config
           FROM app.provider_settings ORDER BY provider",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(settings.len(), 2);
    for (_, provider, ciphertext, nonce, config) in &settings {
        assert_eq!(config["fromEmail"], "bookings@ebaarhomes.com");
        assert_eq!(config["fromName"], "Ebaar Homes");
        assert_eq!(config["senderId"], "EbaarHomes");
        let sealed = Sealed::from_parts(ciphertext.clone(), nonce).unwrap();
        let opened = key()
            .open_secrets(&sealed, &Aad::provider_settings(org, provider))
            .unwrap();
        assert!(
            opened.get("apiKey").is_some(),
            "the secret decrypts under its row"
        );
    }
    let audit: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM app.audit_log WHERE action = 'integration.update'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(audit, 2);

    let second = seed::bootstrap(&pool, "owner@ebaar.example", &keys)
        .await
        .unwrap();
    assert!(!second.org_created);
    assert!(!second.invitation_created);
    assert_eq!(second.providers_created, 0);

    let counts: (i64, i64, i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM app.organizations),
                (SELECT count(*) FROM app.invitations),
                (SELECT count(*) FROM app.users WHERE auth_user_id = 'system:bootstrap'),
                (SELECT count(*) FROM app.provider_settings)",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(counts, (1, 1, 1, 2), "a second run changes nothing");

    let settings_after: Vec<(Uuid, Vec<u8>)> =
        sqlx::query_as("SELECT id, secret_ciphertext FROM app.provider_settings ORDER BY provider")
            .fetch_all(&pool)
            .await
            .unwrap();
    let before: Vec<(Uuid, Vec<u8>)> = settings
        .into_iter()
        .map(|(id, _, ciphertext, _, _)| (id, ciphertext))
        .collect();
    let mut before = before;
    before.sort_by_key(|(id, _)| *id);
    let mut after = settings_after;
    after.sort_by_key(|(id, _)| *id);
    assert_eq!(before, after, "existing provider rows are not overwritten");
}

#[sqlx::test]
async fn bootstrap_without_provider_keys_creates_only_the_org_and_invitation(pool: PgPool) {
    let outcome = seed::bootstrap(&pool, "owner@ebaar.example", &seed::ProviderKeys::default())
        .await
        .unwrap();
    assert!(outcome.org_created);
    assert!(outcome.invitation_created);
    assert_eq!(outcome.providers_created, 0);
    let settings: i64 = sqlx::query_scalar("SELECT count(*) FROM app.provider_settings")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(settings, 0);
    let properties: i64 = sqlx::query_scalar("SELECT count(*) FROM app.properties")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(properties, 0, "the bootstrap creates no demo data");
}

#[sqlx::test]
async fn the_local_seed_matches_section_9_6_and_is_idempotent(pool: PgPool) {
    create_auth_users(&pool).await;
    let summary = seed::seed_demo(&pool, &seed::ProviderKeys::default())
        .await
        .unwrap();
    assert_eq!(summary.properties, 4);
    assert_eq!(summary.reservations, 29);
    assert_eq!(summary.tickets, 4);
    assert_eq!(summary.expenses, 8);
    assert_eq!(summary.blocks, 2);
    assert_eq!(summary.turnovers, 3);
    assert_eq!(summary.bot_answers, 6);
    assert_eq!(summary.canned_replies, 3);
    assert_eq!(summary.chats, 3);
    assert_eq!(summary.reviews, 6);
    assert_eq!(summary.restrictions, 2);
    assert_eq!(summary.payment_attempts, 4);
    assert_eq!(summary.refunds, 2);
    assert_eq!(summary.analytics_events, 300);
    assert_eq!(summary.notification_logs, 15);
    assert_eq!(summary.notification_attempts, 16);
    assert_eq!(summary.notification_events, 26);
    assert_eq!(summary.notifications, 10);

    let org: (Uuid, bool, String, String) = sqlx::query_as(
        "SELECT id, is_storefront, default_currency::text, timezone FROM app.organizations",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(org.1);
    assert_eq!(org.2, "GHS");
    assert_eq!(org.3, "Africa/Accra");

    let members: Vec<(String, String)> = sqlx::query_as(
        "SELECT u.email, m.role::text FROM app.members m
           JOIN app.users u ON u.id = m.user_id ORDER BY u.email",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(
        members,
        vec![
            ("cleaner@ebaar.example".into(), "cleaner".into()),
            ("fixit@ebaar.example".into(), "maintenance".into()),
            ("manager@ebaar.example".into(), "manager".into()),
            ("owner@ebaar.example".into(), "owner".into()),
            ("support@ebaar.example".into(), "support".into()),
        ]
    );

    let properties: Vec<(String, Option<String>, bool)> = sqlx::query_as(
        "SELECT name, slug, published_at IS NOT NULL FROM app.properties ORDER BY name",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(properties.len(), 4);
    assert_eq!(
        properties
            .iter()
            .filter(|(_, slug, published)| slug.is_some() && *published)
            .count(),
        3
    );
    let draft = properties
        .iter()
        .find(|(name, _, _)| name == "Cantonments Penthouse")
        .unwrap();
    assert_eq!((draft.1.clone(), draft.2), (None, false));

    let direct: Vec<(String, i64, String)> = sqlx::query_as(
        "SELECT p.name, l.nightly_price_minor, l.status::text
           FROM app.listings l JOIN app.properties p ON p.id = l.property_id
          WHERE l.channel = 'direct' ORDER BY p.name",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(
        direct,
        vec![
            ("Cantonments Penthouse".into(), 220_000, "draft".into()),
            ("East Legon Studio".into(), 60_000, "active".into()),
            ("Labone Courtyard House".into(), 160_000, "active".into()),
            ("Osu Garden Flat".into(), 95_000, "active".into()),
        ]
    );

    let checklists: Vec<(String, i64)> = sqlx::query_as(
        "SELECT p.name, count(c.id) FROM app.properties p
           JOIN app.property_checklist_items c ON c.property_id = p.id
          WHERE p.published_at IS NOT NULL
          GROUP BY p.name ORDER BY p.name",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(checklists.len(), 3);
    for (name, count) in checklists {
        assert!(
            (6..=8).contains(&count),
            "{name} has {count} checklist items"
        );
    }

    let confirmed: (String, String, String, i64, Uuid) = sqlx::query_as(
        "SELECT status::text, source::text, currency::text, total_minor, guest_user_id
           FROM app.reservations WHERE booking_ref = 'EB-7K3Q9P'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(confirmed.0, "confirmed");
    assert_eq!(confirmed.1, "website");
    assert_eq!(confirmed.2, "GHS");
    assert_eq!(confirmed.3, 285_000);
    let guest: Uuid =
        sqlx::query_scalar("SELECT id FROM app.users WHERE email = 'guest@ebaar.example'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(confirmed.4, guest);

    let holds: (i64, i64) = sqlx::query_as(
        "SELECT count(*) FILTER (WHERE hold_expires_at > now()),
                count(*) FILTER (WHERE hold_expires_at < now())
           FROM app.reservations WHERE source = 'website' AND status = 'tentative'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(holds, (1, 1), "one live hold and one expired hold");

    let (done_turnovers, scheduled): (i64, i64) = sqlx::query_as(
        "SELECT count(*) FILTER (WHERE status = 'done'),
                count(*) FILTER (WHERE status = 'scheduled' AND assignee_user_id IS NOT NULL)
           FROM app.cleaning_tasks",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(done_turnovers, 1);
    assert_eq!(scheduled, 2);
    let pending_items: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM app.cleaning_task_items i
           JOIN app.cleaning_tasks t ON t.id = i.task_id
          WHERE t.status = 'done' AND NOT i.done",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        pending_items, 0,
        "the done turnover ticked every checklist item"
    );

    let tickets: i64 = sqlx::query_scalar("SELECT count(*) FROM app.maintenance_tickets")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(tickets, 4);

    // Expenses (`api.md` §33): eight demo rows, the three bills each with its period, the one repair
    // linked to a ticket on that ticket's property, and the one USD line apart from the GHS lines.
    let (expenses, bills_with_period, linked_on_own_property, usd): (i64, i64, i64, i64) =
        sqlx::query_as(
            "SELECT (SELECT count(*) FROM app.expenses),
                    (SELECT count(*) FROM app.expenses
                      WHERE category IN ('electricity', 'water', 'internet') AND period_start IS NOT NULL),
                    (SELECT count(*) FROM app.expenses e
                       JOIN app.maintenance_tickets t ON t.id = e.maintenance_ticket_id
                      WHERE t.property_id = e.property_id),
                    (SELECT count(*) FROM app.expenses WHERE currency = 'USD')",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(
        (expenses, bills_with_period, linked_on_own_property, usd),
        (8, 3, 1, 1)
    );

    // Second run through the CLI path: the org is deleted and recreated; the content is the same.
    let guards = seed::Guards {
        app_env: "development".into(),
        ..seed::Guards::default()
    };
    seed::execute(&pool, &seed::Options::default(), &guards)
        .await
        .unwrap();
    let counts: (i64, i64, i64, i64, i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM app.organizations),
                (SELECT count(*) FROM app.properties),
                (SELECT count(*) FROM app.reservations),
                (SELECT count(*) FROM app.cleaning_tasks),
                (SELECT count(*) FROM app.maintenance_tickets),
                (SELECT count(*) FROM app.blocks)",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        counts,
        (1, 4, 29, 3, 4, 2),
        "stale tables are gone or recreated"
    );
    let new_org: Uuid = sqlx::query_scalar("SELECT id FROM app.organizations")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_ne!(new_org, org.0, "the org was recreated");
}

#[sqlx::test]
async fn the_demo_seed_refuses_production_and_writes_nothing(pool: PgPool) {
    create_auth_users(&pool).await;
    let err = seed::execute(
        &pool,
        &seed::Options::default(),
        &guards("production", false),
    )
    .await
    .unwrap_err();
    assert!(matches!(err, seed::SeedError::Refused(_)), "{err}");

    let (orgs, users, expenses): (i64, i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM app.organizations), (SELECT count(*) FROM app.users),
                (SELECT count(*) FROM app.expenses)",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        (orgs, users, expenses),
        (0, 0, 0),
        "the refusal runs no insert"
    );

    // The notification demo (NT-15) is written by the same run, so the refusal leaves it empty too.
    let notification_rows: (i64, i64, i64, i64, i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM app.notification_settings),
                (SELECT count(*) FROM app.notification_log),
                (SELECT count(*) FROM app.notification_attempts),
                (SELECT count(*) FROM app.notification_status_events),
                (SELECT count(*) FROM app.notifications),
                (SELECT count(*) FROM app.provider_settings)",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        notification_rows,
        (0, 0, 0, 0, 0, 0),
        "the refusal writes no notification or provider row"
    );
}

#[sqlx::test]
async fn the_seed_writes_no_row_for_a_non_storefront_org(pool: PgPool) {
    create_auth_users(&pool).await;
    let foreign_user = insert_user(&pool, "foreign-user", "foreign@ebaar.example").await;
    let foreign_org: Uuid = sqlx::query_scalar(
        "INSERT INTO app.organizations (name, created_by) VALUES ('Another Org', $1) RETURNING id",
    )
    .bind(foreign_user)
    .fetch_one(&pool)
    .await
    .unwrap();

    seed::execute(
        &pool,
        &seed::Options::default(),
        &guards("development", false),
    )
    .await
    .unwrap();

    // Every org-scoped table the seed writes must belong to the one storefront org.
    let outside: Vec<(String, i64)> = sqlx::query_as(
        "SELECT 'members' AS table_name, count(*)::bigint FROM app.members r
          WHERE NOT EXISTS (SELECT 1 FROM app.organizations o WHERE o.id = r.org_id AND o.is_storefront)
         UNION ALL SELECT 'properties', count(*)::bigint FROM app.properties r
          WHERE NOT EXISTS (SELECT 1 FROM app.organizations o WHERE o.id = r.org_id AND o.is_storefront)
         UNION ALL SELECT 'listings', count(*)::bigint FROM app.listings r
          WHERE NOT EXISTS (SELECT 1 FROM app.organizations o WHERE o.id = r.org_id AND o.is_storefront)
         UNION ALL SELECT 'reservations', count(*)::bigint FROM app.reservations r
          WHERE NOT EXISTS (SELECT 1 FROM app.organizations o WHERE o.id = r.org_id AND o.is_storefront)
         UNION ALL SELECT 'blocks', count(*)::bigint FROM app.blocks r
          WHERE NOT EXISTS (SELECT 1 FROM app.organizations o WHERE o.id = r.org_id AND o.is_storefront)
         UNION ALL SELECT 'cleaning_tasks', count(*)::bigint FROM app.cleaning_tasks r
          WHERE NOT EXISTS (SELECT 1 FROM app.organizations o WHERE o.id = r.org_id AND o.is_storefront)
         UNION ALL SELECT 'maintenance_tickets', count(*)::bigint FROM app.maintenance_tickets r
          WHERE NOT EXISTS (SELECT 1 FROM app.organizations o WHERE o.id = r.org_id AND o.is_storefront)
         UNION ALL SELECT 'expenses', count(*)::bigint FROM app.expenses r
          WHERE NOT EXISTS (SELECT 1 FROM app.organizations o WHERE o.id = r.org_id AND o.is_storefront)
         UNION ALL SELECT 'guest_restrictions', count(*)::bigint FROM app.guest_restrictions r
          WHERE NOT EXISTS (SELECT 1 FROM app.organizations o WHERE o.id = r.org_id AND o.is_storefront)
         UNION ALL SELECT 'review_requests', count(*)::bigint FROM app.review_requests r
          WHERE NOT EXISTS (SELECT 1 FROM app.organizations o WHERE o.id = r.org_id AND o.is_storefront)
         UNION ALL SELECT 'reviews', count(*)::bigint FROM app.reviews r
          WHERE NOT EXISTS (SELECT 1 FROM app.organizations o WHERE o.id = r.org_id AND o.is_storefront)
         UNION ALL SELECT 'chat_visitors', count(*)::bigint FROM app.chat_visitors r
          WHERE NOT EXISTS (SELECT 1 FROM app.organizations o WHERE o.id = r.org_id AND o.is_storefront)
         UNION ALL SELECT 'chat_conversations', count(*)::bigint FROM app.chat_conversations r
          WHERE NOT EXISTS (SELECT 1 FROM app.organizations o WHERE o.id = r.org_id AND o.is_storefront)
         UNION ALL SELECT 'chat_messages', count(*)::bigint FROM app.chat_messages r
          WHERE NOT EXISTS (SELECT 1 FROM app.organizations o WHERE o.id = r.org_id AND o.is_storefront)
         UNION ALL SELECT 'chat_bot_answers', count(*)::bigint FROM app.chat_bot_answers r
          WHERE NOT EXISTS (SELECT 1 FROM app.organizations o WHERE o.id = r.org_id AND o.is_storefront)
         UNION ALL SELECT 'chat_canned_replies', count(*)::bigint FROM app.chat_canned_replies r
          WHERE NOT EXISTS (SELECT 1 FROM app.organizations o WHERE o.id = r.org_id AND o.is_storefront)
         UNION ALL SELECT 'chat_escalations', count(*)::bigint FROM app.chat_escalations r
          WHERE NOT EXISTS (SELECT 1 FROM app.organizations o WHERE o.id = r.org_id AND o.is_storefront)
         UNION ALL SELECT 'payment_attempts', count(*)::bigint FROM app.payment_attempts r
          WHERE NOT EXISTS (SELECT 1 FROM app.organizations o WHERE o.id = r.org_id AND o.is_storefront)
         UNION ALL SELECT 'payment_refunds', count(*)::bigint FROM app.payment_refunds r
          WHERE NOT EXISTS (SELECT 1 FROM app.organizations o WHERE o.id = r.org_id AND o.is_storefront)
         UNION ALL SELECT 'analytics_events', count(*)::bigint FROM app.analytics_events r
          WHERE NOT EXISTS (SELECT 1 FROM app.organizations o WHERE o.id = r.org_id AND o.is_storefront)
         UNION ALL SELECT 'notification_settings', count(*)::bigint FROM app.notification_settings r
          WHERE NOT EXISTS (SELECT 1 FROM app.organizations o WHERE o.id = r.org_id AND o.is_storefront)
         UNION ALL SELECT 'notification_log', count(*)::bigint FROM app.notification_log r
          WHERE NOT EXISTS (SELECT 1 FROM app.organizations o WHERE o.id = r.org_id AND o.is_storefront)
         UNION ALL SELECT 'notification_attempts', count(*)::bigint FROM app.notification_attempts r
          WHERE NOT EXISTS (SELECT 1 FROM app.organizations o WHERE o.id = r.org_id AND o.is_storefront)
         UNION ALL SELECT 'notification_status_events', count(*)::bigint FROM app.notification_status_events r
          WHERE NOT EXISTS (SELECT 1 FROM app.organizations o WHERE o.id = r.org_id AND o.is_storefront)
         UNION ALL SELECT 'notifications', count(*)::bigint FROM app.notifications r
          WHERE NOT EXISTS (SELECT 1 FROM app.organizations o WHERE o.id = r.org_id AND o.is_storefront)
         ORDER BY table_name",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    for (table, count) in outside {
        assert_eq!(count, 0, "{table} has a row outside the storefront org");
    }

    let orgs: i64 = sqlx::query_scalar("SELECT count(*) FROM app.organizations")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(orgs, 2, "the foreign org is left alone");
    let foreign: Option<(String, Uuid)> =
        sqlx::query_as("SELECT name, created_by FROM app.organizations WHERE id = $1")
            .bind(foreign_org)
            .fetch_optional(&pool)
            .await
            .unwrap();
    assert_eq!(foreign, Some(("Another Org".to_owned(), foreign_user)));
}

#[sqlx::test]
async fn every_seeded_email_uses_the_example_tld(pool: PgPool) {
    create_auth_users(&pool).await;
    seed::execute(
        &pool,
        &seed::Options::default(),
        &guards("development", false),
    )
    .await
    .unwrap();

    let bad: Vec<(String, String)> = sqlx::query_as(
        "SELECT 'user' AS source, email FROM app.users WHERE lower(email) NOT LIKE '%.example'
         UNION ALL
         SELECT 'reservation', guest_email FROM app.reservations
          WHERE guest_email IS NOT NULL AND lower(guest_email) NOT LIKE '%.example'
         UNION ALL
         SELECT 'chat', contact_email FROM app.chat_conversations
          WHERE contact_email IS NOT NULL AND lower(contact_email) NOT LIKE '%.example'
         ORDER BY source, email",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert!(bad.is_empty(), "non-reserved addresses seeded: {bad:?}");

    let (users, reservations, chats): (i64, i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM app.users),
                (SELECT count(*) FROM app.reservations WHERE guest_email IS NOT NULL),
                (SELECT count(*) FROM app.chat_conversations WHERE contact_email IS NOT NULL)",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(users, 6, "the six demo users are the only app.users rows");
    assert!(reservations > 0 && chats == 3, "the checks saw real rows");
}

#[sqlx::test]
async fn running_the_seed_twice_yields_identical_counts(pool: PgPool) {
    create_auth_users(&pool).await;
    let env = guards("development", false);

    seed::execute(&pool, &seed::Options::default(), &env)
        .await
        .unwrap();
    let first = all_counts(&pool).await;
    assert_eq!(first, expected_counts(), "the seeded counts are exact");

    seed::execute(&pool, &seed::Options::default(), &env)
        .await
        .unwrap();
    let second = all_counts(&pool).await;
    assert_eq!(second, first, "a second run changes no count");
}

#[sqlx::test]
async fn the_engagement_demo_rows_match_section_10_11(pool: PgPool) {
    create_auth_users(&pool).await;
    seed::execute(
        &pool,
        &seed::Options::default(),
        &guards("development", false),
    )
    .await
    .unwrap();

    // The support member is verified, has no phone, and is the only support member.
    let support: (String, String, bool, Option<String>) = sqlx::query_as(
        "SELECT u.email, m.role::text, u.email_verified, u.phone
           FROM app.members m JOIN app.users u ON u.id = m.user_id
          WHERE u.email = 'support@ebaar.example'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        support,
        ("support@ebaar.example".into(), "support".into(), true, None)
    );

    let questions: Vec<String> =
        sqlx::query_scalar("SELECT question FROM app.chat_bot_answers ORDER BY position, id")
            .fetch_all(&pool)
            .await
            .unwrap();
    let expected: Vec<String> = seed::spec::BOT_ANSWERS
        .iter()
        .map(|answer| answer.question.to_owned())
        .collect();
    assert_eq!(questions, expected);

    let canned: Vec<String> =
        sqlx::query_scalar("SELECT title FROM app.chat_canned_replies ORDER BY position, id")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(
        canned,
        vec![
            "Thanks for your message".to_owned(),
            "Check-in details".to_owned(),
            "Payment link".to_owned(),
        ]
    );

    // One open conversation waits over two hours; one is answered; one is closed.
    let waiting: (String, Option<OffsetDateTime>, Option<OffsetDateTime>) = sqlx::query_as(
        "SELECT status, awaiting_since, escalated_for
           FROM app.chat_conversations WHERE contact_name = 'Waiting visitor'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(waiting.0, "open");
    let waited = OffsetDateTime::now_utc() - waiting.1.unwrap();
    assert!(
        waited >= Duration::hours(2) && waited < Duration::hours(2) + Duration::minutes(15),
        "waited {waited}"
    );
    assert!(waiting.2.is_none(), "no digest claimed the seeded wait yet");
    let waiting_count: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM app.chat_conversations
          WHERE status = 'open' AND awaiting_since IS NOT NULL",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(waiting_count, 1);

    let answered: (String, Option<OffsetDateTime>, Option<OffsetDateTime>, i64) = sqlx::query_as(
        "SELECT c.status, c.awaiting_since, c.first_staff_reply_at,
                (SELECT count(*) FROM app.chat_messages m
                  WHERE m.conversation_id = c.id AND m.author_kind = 'staff')
           FROM app.chat_conversations c WHERE c.contact_name = 'Answered visitor'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(answered.0, "open");
    assert!(answered.1.is_none());
    assert!(answered.2.is_some());
    assert_eq!(answered.3, 1);

    let closed: (String, Option<OffsetDateTime>, Option<Uuid>) = sqlx::query_as(
        "SELECT status, closed_at, closed_by
           FROM app.chat_conversations WHERE contact_name = 'Closed visitor'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(closed.0, "closed");
    assert!(closed.1.is_some() && closed.2.is_some());

    // Osu Garden Flat: four published reviews averaging at least 4.5 (Guest choice), plus one hidden.
    let osu: (i64, Option<f64>) = sqlx::query_as(
        "SELECT count(*), avg(rv.overall)::float8
           FROM app.reviews rv JOIN app.properties p ON p.id = rv.property_id
          WHERE p.slug = 'osu-garden-flat' AND rv.status = 'published'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(osu.0, 4);
    assert!(osu.1.unwrap() >= 4.5);
    let labone: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM app.reviews rv JOIN app.properties p ON p.id = rv.property_id
          WHERE p.slug = 'labone-courtyard-house' AND rv.status = 'published'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(labone, 1);
    let hidden: (String, Option<String>, Option<Uuid>) = sqlx::query_as(
        "SELECT status, hidden_reason, hidden_by FROM app.reviews WHERE status = 'hidden'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(hidden.0, "hidden");
    assert!(hidden.1.is_some_and(|reason| reason.len() >= 3));
    assert!(hidden.2.is_some());

    // Checked out three hours ago with no request; one checked-in stay with an open manual request.
    let auto: (String, OffsetDateTime) = sqlx::query_as(
        "SELECT guest_name, checked_out_at FROM app.reservations
          WHERE guest_name = 'Akosua Darko' AND status = 'checked_out'
            AND checked_out_at BETWEEN now() - interval '4 hours' AND now() - interval '2 hours'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(auto.0, "Akosua Darko");
    let auto_requests: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM app.review_requests rr
           JOIN app.reservations r ON r.id = rr.reservation_id
          WHERE r.guest_name = 'Akosua Darko'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        auto_requests, 0,
        "the automatic-request demo starts unclaimed"
    );

    let open: (String, String, OffsetDateTime) = sqlx::query_as(
        "SELECT r.guest_name, rr.kind, rr.expires_at
           FROM app.review_requests rr JOIN app.reservations r ON r.id = rr.reservation_id
          WHERE rr.used_at IS NULL",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(open.0, "Yaa Asantewaa");
    assert_eq!(open.1, "manual");
    assert!(open.2 > OffsetDateTime::now_utc());

    // A suspended and a banned contact guest; the banned one holds a confirmed, unpaid website booking.
    let restrictions: Vec<(String, String, Option<Date>, Option<String>)> = sqlx::query_as(
        "SELECT kind, guest_key, until_on, email_norm FROM app.guest_restrictions ORDER BY kind",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(restrictions.len(), 2);
    let suspended = restrictions
        .iter()
        .find(|(kind, _, _, _)| kind == "suspended")
        .unwrap();
    let banned = restrictions
        .iter()
        .find(|(kind, _, _, _)| kind == "banned")
        .unwrap();
    assert!(suspended.1.starts_with("e_") && banned.1.starts_with("e_"));
    assert!(suspended.2.is_some());
    assert!(banned.2.is_none());
    assert_eq!(
        suspended.3.as_deref(),
        Some("suspended.contact@ebaar.example")
    );
    assert_eq!(banned.3.as_deref(), Some("banned.contact@ebaar.example"));
    let bad_keys: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM app.guest_restrictions WHERE guest_key !~ '^e_[0-9a-f]{32}$'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(bad_keys, 0);

    let banned_booking: (String, String, String, Option<String>) = sqlx::query_as(
        "SELECT status::text, payment_status::text, source::text, guest_email
           FROM app.reservations WHERE booking_ref = 'EB-B8N4K2'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(banned_booking.0, "confirmed");
    assert_eq!(banned_booking.1, "awaiting_payment");
    assert_eq!(banned_booking.2, "website");
    assert_eq!(
        banned_booking.3.as_deref(),
        Some("banned.contact@ebaar.example")
    );

    // Four attempt states and two refunds, both on the one paid attempt.
    let statuses: Vec<String> =
        sqlx::query_scalar("SELECT status FROM app.payment_attempts ORDER BY status")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(
        statuses,
        vec![
            "abandoned".to_owned(),
            "failed".to_owned(),
            "initialized".to_owned(),
            "paid".to_owned(),
        ]
    );
    let paid_attempt: (Uuid, String, i64) = sqlx::query_as(
        "SELECT id, reference, amount_minor FROM app.payment_attempts WHERE status = 'paid'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(paid_attempt.1, seed::spec::PAID_ATTEMPT_REFERENCE);
    assert_eq!(paid_attempt.2, seed::spec::PAID_ATTEMPT_AMOUNT_MINOR);
    let refunds: Vec<(i64, String, Option<OffsetDateTime>)> = sqlx::query_as(
        "SELECT provider_refund_id, status, processed_at FROM app.payment_refunds
          WHERE attempt_id = $1 ORDER BY provider_refund_id",
    )
    .bind(paid_attempt.0)
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(refunds.len(), 2);
    assert!(refunds.iter().all(|(id, _, _)| *id >= 900_000_000));
    assert_eq!(
        (refunds[0].0, refunds[0].1.as_str(), refunds[0].2.is_some()),
        (seed::spec::PROCESSED_REFUND_ID, "processed", true)
    );
    assert_eq!(
        (refunds[1].0, refunds[1].1.as_str(), refunds[1].2.is_some()),
        (seed::spec::PENDING_REFUND_ID, "pending", false)
    );
    let refunds_on_unpaid: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM app.payment_refunds rf
           JOIN app.payment_attempts pa ON pa.id = rf.attempt_id
          WHERE pa.status <> 'paid'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(refunds_on_unpaid, 0);

    // Thirty days of normalised analytics with generated 32-hex visitor hashes.
    let analytics: (i64, i64, i64, i64) = sqlx::query_as(
        "SELECT count(DISTINCT day), count(*), count(DISTINCT path), count(DISTINCT device)
           FROM app.analytics_events",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(analytics, (30, 300, 10, 3));
    let bad_hashes: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM app.analytics_events WHERE visitor_hash !~ '^[0-9a-f]{32}$'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(bad_hashes, 0);
    let bad_paths: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM app.analytics_events WHERE path !~ '^/[a-z0-9/-]*$'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(bad_paths, 0);
}

#[sqlx::test]
async fn remove_legacy_demo_prints_blobs_and_deletes_only_the_seeded_org(pool: PgPool) {
    let demo = insert_user(&pool, "legacy-demo", "demo@superhost.app").await;
    let cleaner = insert_user(&pool, "legacy-cleaner", "cleaner@superhost.app").await;
    let fixit = insert_user(&pool, "legacy-fixit", "fixit@superhost.app").await;
    let other = insert_user(&pool, "other-user", "other@ebaar.example").await;

    let org: Uuid = sqlx::query_scalar(
        "INSERT INTO app.organizations (name, created_by) VALUES ('Coastline Stays', $1) RETURNING id",
    )
    .bind(demo)
    .fetch_one(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO app.uploads
             (org_id, entity_type, entity_id, kind, url, pathname, content_type, size_bytes, uploaded_by)
         VALUES ($1, 'property', $2, 'image', 'https://blob.example/legacy.jpg', 'org/legacy.jpg',
                 'image/jpeg', 1024, $3)",
    )
    .bind(org)
    .bind(Uuid::new_v4())
    .bind(demo)
    .execute(&pool)
    .await
    .unwrap();
    let keep: Uuid = sqlx::query_scalar(
        "INSERT INTO app.organizations (name, created_by) VALUES ('Another Org', $1) RETURNING id",
    )
    .bind(other)
    .fetch_one(&pool)
    .await
    .unwrap();

    seed::remove_legacy_demo(&pool).await.unwrap();
    let orgs: Vec<String> = sqlx::query_scalar("SELECT name FROM app.organizations ORDER BY name")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(orgs, vec!["Another Org".to_owned()]);
    assert!(
        sqlx::query_scalar::<_, Option<Uuid>>("SELECT id FROM app.organizations WHERE id = $1")
            .bind(keep)
            .fetch_one(&pool)
            .await
            .unwrap()
            .is_some()
    );
    let legacy_still_mirrored: i64 =
        sqlx::query_scalar("SELECT count(*) FROM app.users WHERE lower(email) = ANY($1::text[])")
            .bind(vec![
                "demo@superhost.app",
                "cleaner@superhost.app",
                "fixit@superhost.app",
            ])
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(
        legacy_still_mirrored, 3,
        "the mirror removal is a separate step"
    );

    let removed = seed::remove_legacy_users_mirror(&pool).await.unwrap();
    assert_eq!(removed, 3);
    for id in [demo, cleaner, fixit] {
        let exists: Option<Uuid> = sqlx::query_scalar("SELECT id FROM app.users WHERE id = $1")
            .bind(id)
            .fetch_optional(&pool)
            .await
            .unwrap();
        assert!(exists.is_none());
    }
    let other_exists: Option<Uuid> = sqlx::query_scalar("SELECT id FROM app.users WHERE id = $1")
        .bind(other)
        .fetch_optional(&pool)
        .await
        .unwrap();
    assert!(
        other_exists.is_some(),
        "only the three legacy emails are removed"
    );
}

const PRE_EXISTING_DEMO_PHONES: [&str; 3] = ["+233200000001", "+233200000777", "+233200000888"];

fn in_fictional_range(phone: &str) -> bool {
    let ghana = phone
        .strip_prefix("+23324000000")
        .filter(|digits| digits.len() == 1);
    let uk = phone
        .strip_prefix("+447700900")
        .filter(|digits| digits.len() == 3);
    ghana
        .or(uk)
        .is_some_and(|digits| digits.bytes().all(|byte| byte.is_ascii_digit()))
}

fn sorted(mut values: Vec<String>) -> Vec<String> {
    values.sort();
    values
}

async fn distinct_text(pool: &PgPool, sql: &'static str) -> Vec<String> {
    sorted(sqlx::query_scalar(sql).fetch_all(pool).await.unwrap())
}

const FINAL_STATUSES: [&str; 8] = [
    "delivered",
    "undelivered",
    "failed",
    "expired",
    "bounced",
    "suppressed",
    "logged",
    "skipped",
];

#[test]
fn the_notification_demo_phones_are_e164_in_the_fictional_ranges() {
    assert!(in_fictional_range("+233240000009"));
    assert!(in_fictional_range("+447700900999"));
    assert!(
        !in_fictional_range("+233200000001"),
        "the EB-15 guest number"
    );
    assert!(!in_fictional_range("+2332400001"), "one digit short");
    assert!(!in_fictional_range("+233240000010"), "one digit too many");
    assert!(
        !in_fictional_range("+447700901123"),
        "outside the drama range"
    );

    assert!(!seed::notifications::DEMO_PHONES.is_empty());
    for phone in seed::notifications::DEMO_PHONES {
        assert!(
            superhost::features::notifications::recipient::is_e164(phone),
            "{phone} is not E.164"
        );
        assert!(
            in_fictional_range(phone),
            "{phone} is outside the demo ranges"
        );
    }
}

#[test]
fn the_notification_demo_refuses_a_recipient_that_is_not_fictional() {
    use seed::notifications::check_demo_recipient as check;
    assert!(check("sms", "+233240000001").is_ok());
    assert!(check("sms", "+447700900123").is_ok());
    assert!(
        check("sms", "+233241234567").is_err(),
        "a number outside the demo range"
    );
    assert!(
        check("sms", "+233240000001 ").is_err(),
        "a number with a stray space"
    );
    assert!(check("email", "guest@ebaar.example").is_ok());
    assert!(
        check("email", "someone@gmail.com").is_err(),
        "a real mail domain"
    );
    assert!(
        check("push", "web push subscription").is_ok(),
        "push carries a label"
    );

    let err = check("sms", "+233241234567").unwrap_err();
    assert!(matches!(err, seed::SeedError::Refused(_)), "{err}");
    assert!(
        !err.to_string().contains("241234567"),
        "the refusal names no recipient"
    );
}

#[sqlx::test]
async fn every_stored_demo_phone_is_e164_and_fictional_or_predates_the_demo(pool: PgPool) {
    create_auth_users(&pool).await;
    seed::execute(
        &pool,
        &seed::Options::default(),
        &guards("development", false),
    )
    .await
    .unwrap();

    let phones: Vec<String> = sqlx::query_scalar(
        "SELECT phone FROM app.users WHERE phone IS NOT NULL
         UNION SELECT guest_phone FROM app.reservations WHERE guest_phone IS NOT NULL
         UNION SELECT phone_norm FROM app.guest_restrictions WHERE phone_norm IS NOT NULL",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert!(phones.len() >= 3, "the seed stores demo phones: {phones:?}");
    for phone in &phones {
        assert!(
            superhost::features::notifications::recipient::is_e164(phone),
            "{phone} is not E.164"
        );
        assert!(
            in_fictional_range(phone) || PRE_EXISTING_DEMO_PHONES.contains(&phone.as_str()),
            "{phone} is neither in a fictional range nor a pre-existing demo number"
        );
    }
    // The notification demo adds no number outside the fictional ranges.
    for phone in seed::notifications::DEMO_PHONES {
        assert!(in_fictional_range(phone), "{phone}");
    }
}

#[sqlx::test]
async fn the_notification_demo_stores_masked_recipients_and_no_secret(pool: PgPool) {
    create_auth_users(&pool).await;
    seed::execute(
        &pool,
        &seed::Options::default(),
        &guards("development", false),
    )
    .await
    .unwrap();

    let rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT channel::text, recipient_masked FROM app.notification_log ORDER BY 1, 2",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(rows.len(), 15);
    for (channel, masked) in &rows {
        match channel.as_str() {
            "sms" => {
                let head_ok = masked.starts_with("+23324") || masked.starts_with("+44770");
                assert!(
                    head_ok && masked.contains('*') && !masked.contains(" "),
                    "sms recipient is not masked: {masked}"
                );
                assert!(
                    !seed::notifications::DEMO_PHONES.contains(&masked.as_str()),
                    "a full number is stored"
                );
            }
            "email" => assert!(
                masked.contains("***@") && masked.ends_with(".example"),
                "email recipient is not a masked .example address: {masked}"
            ),
            "push" => assert!(
                masked == "web push subscription" || masked == "admin push subscription",
                "push recipient is not a label: {masked}"
            ),
            other => panic!("unexpected channel {other}"),
        }
    }

    // No push subscription and no provider key row: the demo holds no OneSignal key and no device.
    let (subscriptions, provider_rows): (i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM app.push_subscriptions),
                (SELECT count(*) FROM app.provider_settings)",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!((subscriptions, provider_rows), (0, 0));
}

#[sqlx::test]
async fn the_notification_demo_covers_every_status_provider_channel_and_source(pool: PgPool) {
    create_auth_users(&pool).await;
    seed::execute(
        &pool,
        &seed::Options::default(),
        &guards("development", false),
    )
    .await
    .unwrap();

    // Every status of the enum (`data-model.md` §12.1 rule 5), at the log row and at the attempt.
    let every_status = sorted(
        [
            "bounced",
            "delivered",
            "expired",
            "failed",
            "logged",
            "queued",
            "sent",
            "skipped",
            "suppressed",
            "undelivered",
        ]
        .map(str::to_owned)
        .to_vec(),
    );
    assert_eq!(
        distinct_text(
            &pool,
            "SELECT DISTINCT status::text FROM app.notification_log"
        )
        .await,
        every_status,
        "log rows"
    );
    assert_eq!(
        distinct_text(
            &pool,
            "SELECT DISTINCT status::text FROM app.notification_attempts"
        )
        .await,
        every_status,
        "attempts"
    );
    assert_eq!(
        distinct_text(
            &pool,
            "SELECT DISTINCT provider FROM app.notification_attempts"
        )
        .await,
        sorted(
            ["appstract_sms", "log", "onesignal", "plunk"]
                .map(str::to_owned)
                .to_vec()
        ),
        "every provider of the routing table"
    );
    assert_eq!(
        distinct_text(
            &pool,
            "SELECT DISTINCT channel::text FROM app.notification_log"
        )
        .await,
        sorted(["email", "push", "sms"].map(str::to_owned).to_vec()),
        "every channel"
    );
    assert_eq!(
        distinct_text(
            &pool,
            "SELECT DISTINCT source FROM app.notification_status_events"
        )
        .await,
        sorted(["reconcile", "send", "webhook"].map(str::to_owned).to_vec()),
        "every status source"
    );
    assert_eq!(
        distinct_text(
            &pool,
            "SELECT DISTINCT delivered_via FROM app.notification_attempts WHERE delivered_via IS NOT NULL",
        )
        .await,
        sorted(["rcs", "sms"].map(str::to_owned).to_vec()),
        "SMS and RCS are both learnt"
    );
    let (events, attempts): (i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM app.notification_status_events),
                (SELECT count(*) FROM app.notification_attempts)",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!((attempts, events), (16, 26));
}

#[sqlx::test]
async fn the_notification_attempts_follow_the_status_machine_and_fallback_rules(pool: PgPool) {
    create_auth_users(&pool).await;
    seed::execute(
        &pool,
        &seed::Options::default(),
        &guards("development", false),
    )
    .await
    .unwrap();

    // The log row mirrors its latest attempt, and attempt_count counts the attempts (providers §13.3).
    let mirrors: Vec<MirrorRow> = sqlx::query_as(
        "SELECT l.id::text, count(a.id), l.attempt_count,
                (SELECT x.status::text = l.status::text FROM app.notification_attempts x
                  WHERE x.log_id = l.id ORDER BY x.seq DESC LIMIT 1),
                (SELECT x.provider = l.provider FROM app.notification_attempts x
                  WHERE x.log_id = l.id ORDER BY x.seq DESC LIMIT 1)
           FROM app.notification_log l
           LEFT JOIN app.notification_attempts a ON a.log_id = l.id
          GROUP BY l.id",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    for (log, count, attempt_count, status_ok, provider_ok) in &mirrors {
        if *count > 0 {
            assert_eq!(*attempt_count as i64, *count, "attempt_count of {log}");
            assert_eq!(
                (*status_ok, *provider_ok),
                (Some(true), Some(true)),
                "mirror of {log}"
            );
        }
    }

    // A final status sets final_at; a non-final one leaves it empty. The last status event is the status.
    let (final_violations, last_event_violations): (i64, i64) = sqlx::query_as(
        "SELECT
           (SELECT count(*) FROM app.notification_attempts a
             WHERE (a.final_at IS NOT NULL) <> (a.status::text = ANY($1::text[]))),
           (SELECT count(*) FROM app.notification_attempts a
             WHERE (SELECT e.status FROM app.notification_status_events e
                     WHERE e.attempt_id = a.id ORDER BY e.occurred_at DESC, e.id DESC LIMIT 1)
                   IS DISTINCT FROM a.status)",
    )
    .bind(FINAL_STATUSES.map(str::to_owned).to_vec())
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!((final_violations, last_event_violations), (0, 0));

    // Fallback: a second attempt only after a skipped or definitely refused first one (two rows here).
    let second_without_refusal: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM app.notification_attempts a2
          WHERE a2.seq = 2 AND NOT EXISTS (
                SELECT 1 FROM app.notification_attempts a1
                 WHERE a1.log_id = a2.log_id AND a1.seq = 1 AND a1.status IN ('skipped', 'failed'))",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(second_without_refusal, 0);
    let fallbacks: i64 =
        sqlx::query_scalar("SELECT count(*) FROM app.notification_log WHERE attempt_count = 2")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(
        fallbacks, 2,
        "the not-live fallback and the refused-send fallback"
    );

    // Negative: no fallback after an opt-out (suppressed) or an ambiguous error.
    let fallback_after_stop: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM app.notification_log l
          WHERE (SELECT count(*) FROM app.notification_attempts a WHERE a.log_id = l.id) > 1
            AND EXISTS (SELECT 1 FROM app.notification_attempts a
                         WHERE a.log_id = l.id
                           AND (a.status = 'suppressed' OR a.error_code LIKE '%.ambiguous'))",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(fallback_after_stop, 0, "a stopped message never falls back");
    let stopped: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM app.notification_attempts
          WHERE status = 'suppressed' OR error_code LIKE '%.ambiguous'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        stopped, 2,
        "one opt-out and one ambiguous AppStract answer are seeded"
    );

    // The msg_test_1 attempt that demo step 5 completes, and no status event for the demo's webhook id.
    let test_attempt: (String, String, bool, String, String, String) = sqlx::query_as(
        "SELECT a.provider, a.status::text, a.next_check_at > now(), l.template, l.route, l.channel::text
           FROM app.notification_attempts a
           JOIN app.notification_log l ON l.id = a.log_id
          WHERE a.provider_message_id = 'msg_test_1'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        test_attempt,
        (
            "appstract_sms".into(),
            "sent".into(),
            true,
            "booking_requested_sms".into(),
            "ghana_sms".into(),
            "sms".into()
        ),
        "msg_test_1 is sent and not yet due for reconcile"
    );
    let demo_event_seeded: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM app.notification_status_events WHERE provider_event_id = 'evt_test_1'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        demo_event_seeded, 0,
        "demo step 5 must be the first delivery report"
    );
}

#[sqlx::test]
async fn the_notification_demo_has_default_switches_and_in_app_rows_for_the_demo_users(
    pool: PgPool,
) {
    create_auth_users(&pool).await;
    seed::execute(
        &pool,
        &seed::Options::default(),
        &guards("development", false),
    )
    .await
    .unwrap();

    // One settings row with the defaults of data-model.md §12.2 (demo step 6 needs international SMS off).
    let settings: (String, String, bool, bool, i32, bool, bool, bool, i64) = sqlx::query_as(
        "SELECT email_provider::text, ghana_sms_provider::text, fallback_enabled,
                international_sms_enabled, international_daily_cap, otp_via_onesignal,
                international_otp_enabled, push_enabled,
                (SELECT count(*) FROM app.notification_settings)
           FROM app.notification_settings",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        settings,
        (
            "plunk".into(),
            "appstract_sms".into(),
            true,
            false,
            100,
            false,
            false,
            false,
            1
        )
    );

    // Guest: read rows only, so the bell shows no unread until staff confirm (demo step 7).
    // Owner, manager and support: read and unread. Cleaners and maintenance have no feed (data-model.md §12.5).
    let feeds: Vec<(String, String, i64, i64)> = sqlx::query_as(
        "SELECT u.email, n.audience, count(*) FILTER (WHERE n.read_at IS NULL),
                count(*) FILTER (WHERE n.read_at IS NOT NULL)
           FROM app.notifications n
           JOIN app.users u ON u.id = n.user_id
          GROUP BY u.email, n.audience
          ORDER BY u.email, n.audience",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    let expected = [
        ("guest@ebaar.example", "guest", 0, 2),
        ("manager@ebaar.example", "staff", 1, 1),
        ("owner@ebaar.example", "staff", 2, 2),
        ("support@ebaar.example", "staff", 1, 1),
    ];
    let expected: Vec<(String, String, i64, i64)> = expected
        .into_iter()
        .map(|(email, audience, unread, read)| {
            (email.to_owned(), audience.to_owned(), unread, read)
        })
        .collect();
    assert_eq!(feeds, expected);
}

#[sqlx::test]
async fn all_counts_include_the_notification_tables(pool: PgPool) {
    create_auth_users(&pool).await;
    seed::execute(
        &pool,
        &seed::Options::default(),
        &guards("development", false),
    )
    .await
    .unwrap();
    let counts = all_counts(&pool).await;
    for table in [
        "notification_attempts",
        "notification_log",
        "notification_settings",
        "notification_status_events",
        "notifications",
        "provider_settings",
        "push_subscriptions",
    ] {
        assert!(
            counts.iter().any(|(name, _)| name == table),
            "{table} is counted"
        );
    }
}

async fn all_counts(pool: &PgPool) -> Vec<(String, i64)> {
    let mut counts: Vec<(String, i64)> = sqlx::query_as(
        "SELECT 'analytics_events' AS table_name, count(*)::bigint FROM app.analytics_events
         UNION ALL SELECT 'analytics_salts', count(*)::bigint FROM app.analytics_salts
         UNION ALL SELECT 'blocks', count(*)::bigint FROM app.blocks
         UNION ALL SELECT 'chat_bot_answers', count(*)::bigint FROM app.chat_bot_answers
         UNION ALL SELECT 'chat_canned_replies', count(*)::bigint FROM app.chat_canned_replies
         UNION ALL SELECT 'chat_conversations', count(*)::bigint FROM app.chat_conversations
         UNION ALL SELECT 'chat_escalations', count(*)::bigint FROM app.chat_escalations
         UNION ALL SELECT 'chat_messages', count(*)::bigint FROM app.chat_messages
         UNION ALL SELECT 'chat_visitors', count(*)::bigint FROM app.chat_visitors
         UNION ALL SELECT 'cleaning_tasks', count(*)::bigint FROM app.cleaning_tasks
         UNION ALL SELECT 'expenses', count(*)::bigint FROM app.expenses
         UNION ALL SELECT 'guest_restrictions', count(*)::bigint FROM app.guest_restrictions
         UNION ALL SELECT 'listings', count(*)::bigint FROM app.listings
         UNION ALL SELECT 'maintenance_tickets', count(*)::bigint FROM app.maintenance_tickets
         UNION ALL SELECT 'members', count(*)::bigint FROM app.members
         UNION ALL SELECT 'notification_attempts', count(*)::bigint FROM app.notification_attempts
         UNION ALL SELECT 'notification_log', count(*)::bigint FROM app.notification_log
         UNION ALL SELECT 'notification_settings', count(*)::bigint FROM app.notification_settings
         UNION ALL SELECT 'notification_status_events', count(*)::bigint FROM app.notification_status_events
         UNION ALL SELECT 'notifications', count(*)::bigint FROM app.notifications
         UNION ALL SELECT 'payment_attempts', count(*)::bigint FROM app.payment_attempts
         UNION ALL SELECT 'payment_refunds', count(*)::bigint FROM app.payment_refunds
         UNION ALL SELECT 'properties', count(*)::bigint FROM app.properties
         UNION ALL SELECT 'provider_settings', count(*)::bigint FROM app.provider_settings
         UNION ALL SELECT 'push_subscriptions', count(*)::bigint FROM app.push_subscriptions
         UNION ALL SELECT 'release_markers', count(*)::bigint FROM app.release_markers
         UNION ALL SELECT 'reservations', count(*)::bigint FROM app.reservations
         UNION ALL SELECT 'review_requests', count(*)::bigint FROM app.review_requests
         UNION ALL SELECT 'reviews', count(*)::bigint FROM app.reviews
         UNION ALL SELECT 'users', count(*)::bigint FROM app.users",
    )
    .fetch_all(pool)
    .await
    .unwrap();
    // Sorted here, not by the database, so the collation cannot reorder the two lists.
    counts.sort();
    counts
}

fn expected_counts() -> Vec<(String, i64)> {
    let mut counts: Vec<(String, i64)> = [
        ("analytics_events", 300),
        ("analytics_salts", 0),
        ("blocks", 2),
        ("chat_bot_answers", 6),
        ("chat_canned_replies", 3),
        ("chat_conversations", 3),
        ("chat_escalations", 0),
        ("chat_messages", 7),
        ("chat_visitors", 3),
        ("cleaning_tasks", 3),
        ("expenses", 8),
        ("guest_restrictions", 2),
        ("listings", 6),
        ("maintenance_tickets", 4),
        ("members", 5),
        ("notification_attempts", 16),
        ("notification_log", 15),
        ("notification_settings", 1),
        ("notification_status_events", 26),
        ("notifications", 10),
        ("payment_attempts", 4),
        ("payment_refunds", 2),
        ("properties", 4),
        ("provider_settings", 0),
        ("push_subscriptions", 0),
        ("release_markers", 1),
        ("reservations", 29),
        ("review_requests", 7),
        ("reviews", 6),
        ("users", 6),
    ]
    .into_iter()
    .map(|(table, count)| (table.to_owned(), count))
    .collect();
    counts.sort();
    counts
}

async fn create_auth_users(pool: &PgPool) {
    sqlx::query(
        r#"CREATE TABLE public."user" (
               id text PRIMARY KEY,
               email text NOT NULL,
               name text NOT NULL,
               "emailVerified" boolean NOT NULL DEFAULT false,
               "phoneNumber" text,
               "phoneNumberVerified" boolean NOT NULL DEFAULT false
           )"#,
    )
    .execute(pool)
    .await
    .unwrap();
    for user in seed::spec::DEMO_USERS {
        sqlx::query(
            r#"INSERT INTO public."user"
                   (id, email, name, "emailVerified", "phoneNumber", "phoneNumberVerified")
               VALUES ($1, $2, $3, true, $4, $5)"#,
        )
        .bind(format!("auth-{}", user.email))
        .bind(user.email)
        .bind(user.name)
        .bind(user.phone)
        .bind(user.phone.is_some())
        .execute(pool)
        .await
        .unwrap();
    }
}

async fn insert_user(pool: &PgPool, auth_id: &str, email: &str) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO app.users (auth_user_id, email, name) VALUES ($1, $2, $3) RETURNING id",
    )
    .bind(auth_id)
    .bind(email)
    .bind(auth_id)
    .fetch_one(pool)
    .await
    .unwrap()
}
