use time::{Date, Duration, OffsetDateTime};
use uuid::Uuid;

use superhost::features::notifications::recipient::{mask_email, mask_phone};
use superhost::features::notifications::templates::stay_dates;

use super::spec;
use super::{SeedError, Team, Tx};

pub const DEMO_PHONES: [&str; 9] = [
    "+233240000001",
    "+233240000002",
    "+233240000003",
    "+233240000004",
    "+233240000005",
    "+233240000006",
    "+447700900123",
    "+447700900124",
    "+447700900125",
];

const WEBSITE_GUESTS: i64 = 2;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) struct NotificationCounts {
    pub logs: usize,
    pub attempts: usize,
    pub events: usize,
    pub notifications: usize,
}

#[derive(Clone, Copy)]
enum Member {
    Guest,
    Owner,
    Manager,
    Support,
}

impl Member {
    fn id(self, team: &Team) -> Uuid {
        match self {
            Self::Guest => team.guest,
            Self::Owner => team.owner,
            Self::Manager => team.manager,
            Self::Support => team.support,
        }
    }
}

#[derive(Clone, Copy)]
struct Step {
    source: &'static str,
    status: &'static str,
    ago: i64,
    event: Option<&'static str>,
    error_code: Option<&'static str>,
}

const fn send(status: &'static str, ago: i64) -> Step {
    Step {
        source: "send",
        status,
        ago,
        event: None,
        error_code: None,
    }
}

const fn webhook(status: &'static str, ago: i64, event: &'static str) -> Step {
    Step {
        source: "webhook",
        status,
        ago,
        event: Some(event),
        error_code: None,
    }
}

const fn reconcile(status: &'static str, ago: i64) -> Step {
    Step {
        source: "reconcile",
        status,
        ago,
        event: None,
        error_code: None,
    }
}

struct Attempt {
    provider: &'static str,
    message_id: Option<&'static str>,
    delivered_via: Option<&'static str>,
    segments: Option<i16>,
    encoding: Option<&'static str>,
    cost_minor: Option<i64>,
    refunded: Option<bool>,
    error: Option<&'static str>,
    steps: &'static [Step],
}

const fn attempt(
    provider: &'static str,
    message_id: Option<&'static str>,
    steps: &'static [Step],
) -> Attempt {
    Attempt {
        provider,
        message_id,
        delivered_via: None,
        segments: None,
        encoding: None,
        cost_minor: None,
        refunded: None,
        error: None,
        steps,
    }
}

struct Log {
    channel: &'static str,
    route: &'static str,
    event: &'static str,
    template: &'static str,
    recipient: &'static str,
    user: Option<Member>,
    booking: Option<&'static str>,
    age: i64,
    skipped: Option<&'static str>,
    attempts: &'static [Attempt],
}

const GUEST_EMAIL: &str = "guest@ebaar.example";

const LOGS: &[Log] = &[
    // 1. Ghana SMS through AppStract, delivered with one segment: the delivered path.
    Log {
        channel: "sms",
        route: "ghana_sms",
        event: "booking.requested",
        template: "booking_requested_sms",
        recipient: "+233240000001",
        user: None,
        booking: None,
        age: 180,
        skipped: None,
        attempts: &[Attempt {
            delivered_via: Some("sms"),
            segments: Some(1),
            encoding: Some("GSM-7"),
            cost_minor: Some(4),
            refunded: Some(false),
            ..attempt(
                "appstract_sms",
                Some("msg_demo_0001"),
                &[
                    send("queued", 180),
                    webhook("sent", 179, "evt_demo_0001a"),
                    webhook("delivered", 178, "evt_demo_0001b"),
                ],
            )
        }],
    },
    // 2. Ghana SMS undelivered, with the AppStract error code and a refund.
    Log {
        channel: "sms",
        route: "ghana_sms",
        event: "review.requested",
        template: "review_request_sms",
        recipient: "+233240000002",
        user: None,
        booking: None,
        age: 100,
        skipped: None,
        attempts: &[Attempt {
            segments: Some(1),
            encoding: Some("GSM-7"),
            cost_minor: Some(4),
            refunded: Some(true),
            ..attempt(
                "appstract_sms",
                Some("msg_demo_0002"),
                &[
                    send("queued", 100),
                    webhook("sent", 99, "evt_demo_0002a"),
                    Step {
                        error_code: Some("appstract.unreachable"),
                        ..webhook("undelivered", 95, "evt_demo_0002b")
                    },
                ],
            )
        }],
    },
    // 3. Ghana SMS never reported: the reconcile job expires it after 25 hours.
    Log {
        channel: "sms",
        route: "ghana_sms",
        event: "booking.requested",
        template: "booking_requested_sms",
        recipient: "+233240000003",
        user: None,
        booking: None,
        age: 1560,
        skipped: None,
        attempts: &[attempt(
            "appstract_sms",
            Some("msg_demo_0003"),
            &[
                send("queued", 1560),
                webhook("sent", 1559, "evt_demo_0003a"),
                reconcile("expired", 1500),
            ],
        )],
    },
    // 4. Ghana SMS with an ambiguous answer: the send may have happened, so the message stops here.
    Log {
        channel: "sms",
        route: "ghana_sms",
        event: "booking.confirmed",
        template: "booking_confirmed_sms",
        recipient: "+233240000004",
        user: None,
        booking: None,
        age: 60,
        skipped: None,
        attempts: &[Attempt {
            error: Some("AppStract did not answer in time."),
            ..attempt(
                "appstract_sms",
                None,
                &[Step {
                    error_code: Some("appstract.ambiguous"),
                    ..send("failed", 60)
                }],
            )
        }],
    },
    // 5. International SMS through OneSignal, delivered over RCS (learnt later, so recorded here).
    Log {
        channel: "sms",
        route: "international_sms",
        event: "booking.confirmed",
        template: "booking_confirmed_sms",
        recipient: "+447700900123",
        user: None,
        booking: None,
        age: 40,
        skipped: None,
        attempts: &[Attempt {
            delivered_via: Some("rcs"),
            segments: Some(1),
            encoding: Some("GSM-7"),
            ..attempt(
                "onesignal",
                Some("onesignal_demo_0005"),
                &[
                    send("queued", 40),
                    webhook("delivered", 38, "onesignal_evt_demo_0005"),
                ],
            )
        }],
    },
    // 6. International SMS the recipient opted out of: suppressed, and no fallback.
    Log {
        channel: "sms",
        route: "international_sms",
        event: "review.requested",
        template: "review_request_sms",
        recipient: "+447700900124",
        user: None,
        booking: None,
        age: 22,
        skipped: None,
        attempts: &[Attempt {
            error: Some("The recipient has not subscribed to SMS."),
            ..attempt(
                "onesignal",
                None,
                &[Step {
                    error_code: Some("onesignal.not_subscribed"),
                    ..send("suppressed", 22)
                }],
            )
        }],
    },
    // 7. International SMS stopped by its switch: no provider was tried, so no attempt row.
    Log {
        channel: "sms",
        route: "international_sms",
        event: "booking.confirmed",
        template: "booking_confirmed_sms",
        recipient: "+447700900125",
        user: None,
        booking: None,
        age: 15,
        skipped: Some("sms.international_off"),
        attempts: &[],
    },
    // 8. Ghana SMS accepted by AppStract and still in flight; the reconcile job is not due yet.
    Log {
        channel: "sms",
        route: "ghana_sms",
        event: "booking.confirmed",
        template: "booking_confirmed_sms",
        recipient: "+233240000005",
        user: None,
        booking: None,
        age: 4,
        skipped: None,
        attempts: &[attempt(
            "appstract_sms",
            Some("msg_demo_0008"),
            &[send("queued", 4)],
        )],
    },
    // 9. Guest email through Plunk: accepted and never reported back, so it stays sent.
    Log {
        channel: "email",
        route: "email",
        event: "booking.requested",
        template: "booking_requested_guest",
        recipient: GUEST_EMAIL,
        user: Some(Member::Guest),
        booking: Some("EB-P4X8M2"),
        age: 240,
        skipped: None,
        attempts: &[attempt(
            "plunk",
            Some("plunk_demo_0009"),
            &[send("sent", 240)],
        )],
    },
    // 10. Guest email: Plunk refused it definitely, so OneSignal sent it (a two-attempt fallback).
    Log {
        channel: "email",
        route: "email",
        event: "booking.confirmed",
        template: "booking_confirmed",
        recipient: GUEST_EMAIL,
        user: Some(Member::Guest),
        booking: Some("EB-7K3Q9P"),
        age: 500,
        skipped: None,
        attempts: &[
            Attempt {
                error: Some("Plunk refused the message."),
                ..attempt(
                    "plunk",
                    None,
                    &[Step {
                        error_code: Some("plunk.rejected"),
                        ..send("failed", 500)
                    }],
                )
            },
            attempt(
                "onesignal",
                Some("onesignal_demo_0010"),
                &[
                    send("sent", 499),
                    webhook("delivered", 497, "onesignal_evt_demo_0010"),
                ],
            ),
        ],
    },
    // 11. Review request email through OneSignal, bounced by the mailbox.
    Log {
        channel: "email",
        route: "email",
        event: "review.requested",
        template: "review_request",
        recipient: "kwame@ebaar.example",
        user: None,
        booking: None,
        age: 900,
        skipped: None,
        attempts: &[attempt(
            "onesignal",
            Some("onesignal_demo_0011"),
            &[
                send("sent", 900),
                webhook("bounced", 890, "onesignal_evt_demo_0011"),
            ],
        )],
    },
    // 12. Staff push to the admin app, accepted by OneSignal.
    Log {
        channel: "push",
        route: "push",
        event: "staff.booking_requested",
        template: "staff.booking_requested",
        recipient: "admin push subscription",
        user: Some(Member::Owner),
        booking: Some("EB-P4X8M2"),
        age: 30,
        skipped: None,
        attempts: &[attempt(
            "onesignal",
            Some("onesignal_demo_0012"),
            &[send("sent", 30)],
        )],
    },
    // 13. Guest push to the website app: OneSignal has no subscription, so the push failed.
    Log {
        channel: "push",
        route: "push",
        event: "booking.confirmed",
        template: "booking.confirmed",
        recipient: "web push subscription",
        user: Some(Member::Guest),
        booking: Some("EB-7K3Q9P"),
        age: 120,
        skipped: None,
        attempts: &[Attempt {
            error: Some("OneSignal has no subscription for this user."),
            ..attempt(
                "onesignal",
                None,
                &[Step {
                    error_code: Some("onesignal.not_subscribed"),
                    ..send("failed", 120)
                }],
            )
        }],
    },
    // 14. OneSignal is not live, so the primary is skipped and the log sender records the message.
    Log {
        channel: "email",
        route: "email",
        event: "booking.requested",
        template: "booking_requested_guest",
        recipient: GUEST_EMAIL,
        user: Some(Member::Guest),
        booking: None,
        age: 5,
        skipped: None,
        attempts: &[
            Attempt {
                error: Some("the provider is not live"),
                ..attempt(
                    "onesignal",
                    None,
                    &[Step {
                        error_code: Some("provider.off"),
                        ..send("skipped", 5)
                    }],
                )
            },
            attempt("log", None, &[send("logged", 5)]),
        ],
    },
    // 15. The AppStract attempt that demo step 5 completes with the fixture webhook (`providers.md` §12.5).
    Log {
        channel: "sms",
        route: "ghana_sms",
        event: "booking.requested",
        template: "booking_requested_sms",
        recipient: "+233240000006",
        user: None,
        booking: None,
        age: 3,
        skipped: None,
        attempts: &[attempt(
            "appstract_sms",
            Some("msg_test_1"),
            &[
                send("queued", 3),
                webhook("sent", 2, "evt_demo_sent_msg_test_1"),
            ],
        )],
    },
];

struct Note {
    who: Member,
    audience: &'static str,
    event: &'static str,
    title: String,
    body: String,
    link: String,
    reservation: Option<Uuid>,
    created_ago: i64,
    read_ago: Option<i64>,
}

struct Booking {
    id: Uuid,
    reference: &'static str,
    property: &'static str,
    stay: String,
}

pub(super) async fn demo_org(
    tx: &mut Tx<'_>,
    org: Uuid,
    team: &Team,
    now: OffsetDateTime,
) -> Result<NotificationCounts, SeedError> {
    sqlx::query(
        "INSERT INTO app.notification_settings (org_id) VALUES ($1) ON CONFLICT (org_id) DO NOTHING",
    )
    .bind(org)
    .execute(&mut **tx)
    .await?;

    let mut counts = NotificationCounts::default();
    for log in LOGS {
        insert_log(tx, org, team, now, log, &mut counts).await?;
    }

    for note in notes(tx, org, now.date()).await? {
        insert_note(tx, org, team, now, &note).await?;
        counts.notifications += 1;
    }
    Ok(counts)
}

async fn notes(tx: &mut Tx<'_>, org: Uuid, today: Date) -> Result<Vec<Note>, SeedError> {
    let confirmed = booking(tx, org, today, "EB-7K3Q9P").await?;
    let requested = booking(tx, org, today, "EB-P4X8M2").await?;
    let expired = booking(tx, org, today, "EB-T6R2N9").await?;

    let staff_request =
        |who: Member, held: &Booking, created_ago: i64, read_ago: Option<i64>| Note {
            who,
            audience: "staff",
            event: "staff.booking_requested",
            title: format!("New booking request {}", held.reference),
            body: format!("{}, {}, {WEBSITE_GUESTS} guests.", held.property, held.stay),
            link: format!("/reservations/{}", held.id),
            reservation: Some(held.id),
            created_ago,
            read_ago,
        };
    let chat_waiting = |who: Member, read_ago: Option<i64>| Note {
        who,
        audience: "staff",
        event: "staff.chat_waiting",
        title: "1 chat(s) waiting".to_owned(),
        body: "The oldest has waited 2 hours.".to_owned(),
        link: "/chat".to_owned(),
        reservation: None,
        created_ago: 40,
        read_ago,
    };
    let review = |who: Member, read_ago: Option<i64>| Note {
        who,
        audience: "staff",
        event: "staff.review_submitted",
        title: "New 5-star review".to_owned(),
        body: "Osu Garden Flat.".to_owned(),
        link: "/reviews".to_owned(),
        reservation: None,
        created_ago: 1500,
        read_ago,
    };

    Ok(vec![
        Note {
            who: Member::Guest,
            audience: "guest",
            event: "booking.confirmed",
            title: format!("Booking {} is confirmed", confirmed.reference),
            body: format!("{}, {}.", confirmed.property, confirmed.stay),
            link: format!("/bookings/{}", confirmed.reference),
            reservation: Some(confirmed.id),
            created_ago: 2880,
            read_ago: Some(2800),
        },
        Note {
            who: Member::Guest,
            audience: "guest",
            event: "booking.requested",
            title: format!("Request {} received", requested.reference),
            body: format!("We reply within 18 hours about {}.", requested.property),
            link: format!("/bookings/{}", requested.reference),
            reservation: Some(requested.id),
            created_ago: 240,
            read_ago: Some(200),
        },
        staff_request(Member::Owner, &requested, 25, None),
        chat_waiting(Member::Owner, None),
        review(Member::Owner, Some(1000)),
        staff_request(Member::Owner, &expired, 4320, Some(4300)),
        staff_request(Member::Manager, &requested, 25, None),
        review(Member::Manager, Some(1000)),
        chat_waiting(Member::Support, None),
        staff_request(Member::Support, &expired, 4320, Some(4300)),
    ])
}

async fn booking(
    tx: &mut Tx<'_>,
    org: Uuid,
    today: Date,
    reference: &'static str,
) -> Result<Booking, SeedError> {
    let website = spec::WEBSITE_BOOKINGS
        .iter()
        .find(|candidate| candidate.booking_ref == reference)
        .ok_or(sqlx::Error::RowNotFound)?;
    let id = reservation_id(tx, org, reference)
        .await?
        .ok_or(sqlx::Error::RowNotFound)?;
    Ok(Booking {
        id,
        reference,
        property: spec::PROPERTIES[website.property].name,
        stay: stay_dates(
            today + Duration::days(website.from),
            today + Duration::days(website.to),
            false,
        ),
    })
}

async fn reservation_id(
    tx: &mut Tx<'_>,
    org: Uuid,
    reference: &str,
) -> Result<Option<Uuid>, SeedError> {
    Ok(
        sqlx::query_scalar(
            "SELECT id FROM app.reservations WHERE org_id = $1 AND booking_ref = $2",
        )
        .bind(org)
        .bind(reference)
        .fetch_optional(&mut **tx)
        .await?,
    )
}

fn at(now: OffsetDateTime, ago: i64) -> OffsetDateTime {
    now - Duration::minutes(ago)
}

fn status_of(attempt: &Attempt) -> &'static str {
    attempt.steps.last().map_or("queued", |step| step.status)
}

fn is_final(status: &str) -> bool {
    !matches!(status, "queued" | "sent")
}

async fn recipient_hash(tx: &mut Tx<'_>, recipient: &str) -> Result<String, SeedError> {
    let input = format!(":{}", recipient.to_lowercase());
    Ok(sqlx::query_scalar("SELECT md5($1)")
        .bind(input)
        .fetch_one(&mut **tx)
        .await?)
}

pub fn check_demo_recipient(channel: &str, recipient: &str) -> Result<(), SeedError> {
    let fictional = match channel {
        "sms" => DEMO_PHONES.contains(&recipient),
        "email" => recipient.ends_with(".example"),
        _ => true,
    };
    if fictional {
        Ok(())
    } else {
        Err(SeedError::refused(format!(
            "a notification demo {channel} recipient must be a fictional address"
        )))
    }
}

async fn insert_log(
    tx: &mut Tx<'_>,
    org: Uuid,
    team: &Team,
    now: OffsetDateTime,
    log: &Log,
    counts: &mut NotificationCounts,
) -> Result<(), SeedError> {
    check_demo_recipient(log.channel, log.recipient)?;
    let created = at(now, log.age);
    let user = log.user.map(|member| member.id(team));
    let reservation = match log.booking {
        Some(reference) => reservation_id(tx, org, reference).await?,
        None => None,
    };
    let (masked, hash_input) = match log.channel {
        "sms" => (mask_phone(log.recipient), log.recipient.to_owned()),
        "push" => (
            log.recipient.to_owned(),
            user.map(|id| id.to_string()).unwrap_or_default(),
        ),
        _ => (mask_email(log.recipient), log.recipient.to_owned()),
    };
    let hash = recipient_hash(tx, &hash_input).await?;

    // The log row mirrors its latest attempt (`data-model.md` §12.1 rule 1). A row that no provider was
    // tried for carries the reason of the switch or cap that stopped it, and no attempt.
    let (provider, status, delivered_via, final_at, message_id, error) = match log.attempts.last() {
        Some(last) => {
            let status = status_of(last);
            let final_at = is_final(status).then(|| {
                let step = last.steps.last().map_or(0, |step| step.ago);
                at(now, step)
            });
            (
                last.provider,
                status,
                last.delivered_via,
                final_at,
                last.message_id,
                None,
            )
        }
        None => ("log", "skipped", None, None, None, log.skipped),
    };
    let attempt_count: i16 = if log.attempts.len() > 1 { 2 } else { 1 };

    let log_id: Uuid = sqlx::query_scalar(
        "INSERT INTO app.notification_log
             (org_id, channel, provider, template, route, event, recipient_masked, recipient_hash,
              reservation_id, user_id, status, error, test, delivered_via, provider_message_id,
              attempt_count, final_at, created_at, updated_at)
         VALUES ($1, $2::app.notification_channel, $3, $4, $5, $6, $7, $8, $9, $10,
                 $11::app.notification_status, $12, false, $13, $14, $15, $16, $17, $17)
         RETURNING id",
    )
    .bind(org)
    .bind(log.channel)
    .bind(provider)
    .bind(log.template)
    .bind(log.route)
    .bind(log.event)
    .bind(&masked)
    .bind(&hash)
    .bind(reservation)
    .bind(user)
    .bind(status)
    .bind(error)
    .bind(delivered_via)
    .bind(message_id)
    .bind(attempt_count)
    .bind(final_at)
    .bind(created)
    .fetch_one(&mut **tx)
    .await?;
    counts.logs += 1;

    for (index, attempt) in log.attempts.iter().enumerate() {
        // A message has at most two tries: the primary and one fallback (`providers.md` §13.3).
        let seq: i16 = if index == 0 { 1 } else { 2 };
        let events = insert_attempt(tx, org, log_id, seq, log, attempt, now).await?;
        counts.attempts += 1;
        counts.events += events;
    }
    Ok(())
}

async fn insert_attempt(
    tx: &mut Tx<'_>,
    org: Uuid,
    log_id: Uuid,
    seq: i16,
    log: &Log,
    attempt: &Attempt,
    now: OffsetDateTime,
) -> Result<usize, SeedError> {
    let status = status_of(attempt);
    let created = at(now, log.age);
    let last = attempt.steps.last().copied();
    let error_code = last.and_then(|step| step.error_code);
    let sent_at = attempt
        .steps
        .iter()
        .find(|step| step.status == "sent")
        .map(|step| at(now, step.ago));
    let delivered_at = attempt
        .steps
        .iter()
        .find(|step| step.status == "delivered")
        .map(|step| at(now, step.ago));
    let final_at = last
        .filter(|_| is_final(status))
        .map(|step| at(now, step.ago));
    // AppStract and OneSignal SMS attempts with a message id are checked ten minutes after they were made
    // (`data-model.md` §12.4); a final attempt has no next check.
    let polled = (attempt.provider == "appstract_sms")
        || (attempt.provider == "onesignal" && log.channel == "sms");
    let next_check_at = (!is_final(status) && polled && attempt.message_id.is_some())
        .then(|| created + Duration::minutes(10));
    let cost_currency = attempt.cost_minor.map(|_| "GHS");

    let attempt_id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO app.notification_attempts
             (id, org_id, log_id, seq, provider, status, provider_message_id, delivered_via,
              error_code, error, segments, encoding, cost_minor, cost_currency, refunded, test,
              sent_at, delivered_at, final_at, next_check_at, check_count, created_at, updated_at)
         VALUES ($1, $2, $3, $4, $5, $6::app.notification_status, $7, $8, $9, $10, $11, $12, $13,
                 $14, $15, false, $16, $17, $18, $19, 0, $20, $20)",
    )
    .bind(attempt_id)
    .bind(org)
    .bind(log_id)
    .bind(seq)
    .bind(attempt.provider)
    .bind(status)
    .bind(attempt.message_id)
    .bind(attempt.delivered_via)
    .bind(error_code)
    .bind(attempt.error)
    .bind(attempt.segments)
    .bind(attempt.encoding)
    .bind(attempt.cost_minor)
    .bind(cost_currency)
    .bind(attempt.refunded)
    .bind(sent_at)
    .bind(delivered_at)
    .bind(final_at)
    .bind(next_check_at)
    .bind(created)
    .execute(&mut **tx)
    .await?;

    for step in attempt.steps {
        sqlx::query(
            "INSERT INTO app.notification_status_events
                 (org_id, attempt_id, source, status, provider_event_id, error_code, occurred_at, applied)
             VALUES ($1, $2, $3, $4::app.notification_status, $5, $6, $7, true)",
        )
        .bind(org)
        .bind(attempt_id)
        .bind(step.source)
        .bind(step.status)
        .bind(step.event)
        .bind(step.error_code)
        .bind(at(now, step.ago))
        .execute(&mut **tx)
        .await?;
    }
    Ok(attempt.steps.len())
}

async fn insert_note(
    tx: &mut Tx<'_>,
    org: Uuid,
    team: &Team,
    now: OffsetDateTime,
    note: &Note,
) -> Result<(), SeedError> {
    let user = note.who.id(team);
    let dedupe_key = note
        .reservation
        .map(|reservation| format!("{}:{reservation}:{user}", note.event));
    sqlx::query(
        "INSERT INTO app.notifications
             (org_id, user_id, audience, event, title, body, link_path, reservation_id, dedupe_key,
              read_at, created_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)",
    )
    .bind(org)
    .bind(user)
    .bind(note.audience)
    .bind(note.event)
    .bind(&note.title)
    .bind(&note.body)
    .bind(&note.link)
    .bind(note.reservation)
    .bind(dedupe_key)
    .bind(note.read_ago.map(|ago| at(now, ago)))
    .bind(at(now, note.created_ago))
    .execute(&mut **tx)
    .await?;
    Ok(())
}
