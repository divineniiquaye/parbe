use crate::enums::Provider;
use crate::features::integrations::registry::label;
use crate::features::notifications::recipient::is_placeholder;

const DEFAULT_PREFIXES: [&str; 38] = [
    "+1", "+51", "+52", "+54", "+55", "+56", "+31", "+32", "+33", "+34", "+39", "+41", "+43",
    "+44", "+45", "+46", "+47", "+48", "+49", "+351", "+352", "+353", "+354", "+358", "+60", "+63",
    "+65", "+66", "+81", "+82", "+90", "+91", "+852", "+853", "+886", "+971", "+61", "+64",
];

const PROBLEM_ORDER: [&str; 10] = [
    "plunk_not_live",
    "appstract_not_live",
    "onesignal_not_live",
    "onesignal_email_sender_missing",
    "onesignal_sms_sender_missing",
    "onesignal_ghana_unsupported",
    "international_off",
    "otp_via_onesignal_off",
    "push_off",
    "admin_app_missing",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    pub email_provider: Provider,
    pub ghana_sms_provider: Provider,
    pub fallback_enabled: bool,
    pub international_sms_enabled: bool,
    pub international_daily_cap: i32,
    pub sms_country_prefixes: Vec<String>,
    pub otp_via_onesignal: bool,
    pub international_otp_enabled: bool,
    pub push_enabled: bool,
}

impl Settings {
    #[must_use]
    pub fn defaults() -> Self {
        Self {
            email_provider: Provider::Plunk,
            ghana_sms_provider: Provider::AppstractSms,
            fallback_enabled: true,
            international_sms_enabled: false,
            international_daily_cap: 100,
            sms_country_prefixes: DEFAULT_PREFIXES.iter().map(|p| (*p).to_owned()).collect(),
            otp_via_onesignal: false,
            international_otp_enabled: false,
            push_enabled: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Liveness {
    pub plunk: bool,
    pub appstract_sms: bool,
    pub onesignal: bool,
    pub onesignal_email_sender: bool,
    pub onesignal_sms_sender: bool,
    pub onesignal_otp_sms_sender: bool,
    pub admin_push_app: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    Message,
    Otp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RouteKind {
    Email,
    GhanaSms,
    InternationalSms,
}

impl RouteKind {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Email => "email",
            Self::GhanaSms => "ghana_sms",
            Self::InternationalSms => "international_sms",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Blocked {
    InvalidRecipient,
    InternationalOff,
    OtpInternationalOff,
    CountryNotAllowed,
    DailyCap,
    ProviderOff,
}

impl Blocked {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRecipient => "invalid_recipient",
            Self::InternationalOff => "international_off",
            Self::OtpInternationalOff => "otp_international_off",
            Self::CountryNotAllowed => "country_not_allowed",
            Self::DailyCap => "daily_cap",
            Self::ProviderOff => "provider_off",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    pub route: RouteKind,
    pub attempts: Vec<Provider>,
    pub blocked: Option<Blocked>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RouteStatus {
    pub route: &'static str,
    pub primary: Option<Provider>,
    pub fallback: Option<Provider>,
    pub effective: &'static str,
    pub problems: Vec<&'static str>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Surface {
    Web,
    Admin,
}

#[must_use]
pub fn plan(
    settings: &Settings,
    live: &Liveness,
    to: &str,
    purpose: Purpose,
    international_sent_today: i64,
) -> Plan {
    let (route, valid) = classify(to);
    if !valid {
        return Plan {
            route,
            attempts: Vec::new(),
            blocked: Some(Blocked::InvalidRecipient),
        };
    }
    match route {
        RouteKind::Email => {
            let (primary, fallback) = email_providers(settings, purpose);
            Plan {
                route,
                attempts: attempts(primary, fallback, |p| email_ready(live, p)),
                blocked: None,
            }
        }
        RouteKind::GhanaSms => {
            let (primary, fallback) = ghana_providers(settings, purpose);
            Plan {
                route,
                attempts: attempts(primary, fallback, |p| sms_ready(live, p, purpose)),
                blocked: None,
            }
        }
        RouteKind::InternationalSms => {
            international(settings, live, to, purpose, international_sent_today)
        }
    }
}

#[must_use]
pub fn push_available(settings: &Settings, live: &Liveness, surface: Surface) -> bool {
    settings.push_enabled
        && live.onesignal
        && match surface {
            Surface::Web => true,
            Surface::Admin => live.admin_push_app,
        }
}

#[must_use]
pub fn code_route_live(settings: &Settings, live: &Liveness, email: bool) -> bool {
    if email {
        let (primary, fallback) = email_providers(settings, Purpose::Otp);
        !attempts(primary, fallback, |p| email_ready(live, p)).is_empty()
    } else {
        let (primary, fallback) = ghana_providers(settings, Purpose::Otp);
        !attempts(primary, fallback, |p| sms_ready(live, p, Purpose::Otp)).is_empty()
    }
}

#[must_use]
pub fn international_codes_open(settings: &Settings, live: &Liveness) -> bool {
    settings.international_sms_enabled
        && settings.otp_via_onesignal
        && settings.international_otp_enabled
        && sms_ready(live, Provider::Onesignal, Purpose::Otp)
}

#[must_use]
pub fn route_table(settings: &Settings, live: &Liveness) -> Vec<RouteStatus> {
    vec![
        email_row("email", settings, live, Purpose::Message),
        email_row("otp_email", settings, live, Purpose::Otp),
        ghana_row("ghana_sms", settings, live, Purpose::Message),
        ghana_row("otp_ghana_sms", settings, live, Purpose::Otp),
        international_row("international_sms", settings, live, Purpose::Message),
        international_row("otp_international_sms", settings, live, Purpose::Otp),
        push_row(settings, live),
    ]
}

#[must_use]
pub fn classify(to: &str) -> (RouteKind, bool) {
    if to.contains('@') {
        let usable = plunk_address(to) && !is_placeholder(to);
        return (RouteKind::Email, usable);
    }
    if to.starts_with("+233") {
        return (RouteKind::GhanaSms, is_ghana_mobile(to));
    }
    if to.starts_with('+') {
        return (RouteKind::InternationalSms, is_e164(to));
    }
    (RouteKind::Email, false)
}

fn plunk_address(to: &str) -> bool {
    superhost_connectors::plunk::is_valid_address(to)
}

fn is_ghana_mobile(to: &str) -> bool {
    to.len() == 13
        && to.starts_with("+233")
        && matches!(to.as_bytes()[4], b'2' | b'5')
        && to.as_bytes()[5..].iter().all(u8::is_ascii_digit)
}

fn is_e164(to: &str) -> bool {
    let Some(digits) = to.strip_prefix('+') else {
        return false;
    };
    (8..=15).contains(&digits.len())
        && digits.as_bytes()[0] != b'0'
        && digits.bytes().all(|byte| byte.is_ascii_digit())
}

fn email_providers(settings: &Settings, purpose: Purpose) -> (Provider, Option<Provider>) {
    if purpose == Purpose::Otp && !settings.otp_via_onesignal {
        return (Provider::Plunk, None);
    }
    let primary = settings.email_provider;
    let other = if primary == Provider::Plunk {
        Provider::Onesignal
    } else {
        Provider::Plunk
    };
    (primary, settings.fallback_enabled.then_some(other))
}

fn ghana_providers(settings: &Settings, purpose: Purpose) -> (Provider, Option<Provider>) {
    let primary = if purpose == Purpose::Otp && !settings.otp_via_onesignal {
        Provider::AppstractSms
    } else {
        settings.ghana_sms_provider
    };
    let fallback = (primary == Provider::Onesignal && settings.fallback_enabled)
        .then_some(Provider::AppstractSms);
    (primary, fallback)
}

fn attempts(
    primary: Provider,
    fallback: Option<Provider>,
    ready: impl Fn(Provider) -> bool,
) -> Vec<Provider> {
    [Some(primary), fallback]
        .into_iter()
        .flatten()
        .filter(|provider| ready(*provider))
        .collect()
}

fn international(
    settings: &Settings,
    live: &Liveness,
    to: &str,
    purpose: Purpose,
    sent_today: i64,
) -> Plan {
    let blocked = if !settings.international_sms_enabled {
        Some(Blocked::InternationalOff)
    } else if purpose == Purpose::Otp
        && !(settings.otp_via_onesignal && settings.international_otp_enabled)
    {
        Some(Blocked::OtpInternationalOff)
    } else if !settings
        .sms_country_prefixes
        .iter()
        .any(|prefix| to.starts_with(prefix.as_str()))
    {
        Some(Blocked::CountryNotAllowed)
    } else if sent_today >= i64::from(settings.international_daily_cap) {
        Some(Blocked::DailyCap)
    } else if !sms_ready(live, Provider::Onesignal, purpose) {
        Some(Blocked::ProviderOff)
    } else {
        None
    };
    let attempts = if blocked.is_none() {
        vec![Provider::Onesignal]
    } else {
        Vec::new()
    };
    Plan {
        route: RouteKind::InternationalSms,
        attempts,
        blocked,
    }
}

fn email_ready(live: &Liveness, provider: Provider) -> bool {
    match provider {
        Provider::Plunk => live.plunk,
        Provider::Onesignal => live.onesignal && live.onesignal_email_sender,
        Provider::AppstractSms | Provider::Paystack => false,
    }
}

fn sms_ready(live: &Liveness, provider: Provider, purpose: Purpose) -> bool {
    match provider {
        Provider::AppstractSms => live.appstract_sms,
        Provider::Onesignal => {
            live.onesignal
                && match purpose {
                    Purpose::Message => live.onesignal_sms_sender,
                    Purpose::Otp => live.onesignal_otp_sms_sender,
                }
        }
        Provider::Plunk | Provider::Paystack => false,
    }
}

#[derive(Clone, Copy)]
enum Lane {
    Email,
    Sms(Purpose),
}

fn provider_problems(out: &mut Vec<&'static str>, live: &Liveness, provider: Provider, lane: Lane) {
    match provider {
        Provider::Plunk => {
            if !live.plunk {
                out.push("plunk_not_live");
            }
        }
        Provider::AppstractSms => {
            if !live.appstract_sms {
                out.push("appstract_not_live");
            }
        }
        Provider::Onesignal => {
            if !live.onesignal {
                out.push("onesignal_not_live");
                return;
            }
            match lane {
                Lane::Email => {
                    if !live.onesignal_email_sender {
                        out.push("onesignal_email_sender_missing");
                    }
                }
                Lane::Sms(purpose) => {
                    let sender = match purpose {
                        Purpose::Message => live.onesignal_sms_sender,
                        Purpose::Otp => live.onesignal_otp_sms_sender,
                    };
                    if !sender {
                        out.push("onesignal_sms_sender_missing");
                    }
                }
            }
        }
        Provider::Paystack => {}
    }
}

fn effective(
    primary: Provider,
    fallback: Option<Provider>,
    ready: impl Fn(Provider) -> bool,
) -> &'static str {
    [Some(primary), fallback]
        .into_iter()
        .flatten()
        .find(|provider| ready(*provider))
        .map_or("log", label)
}

fn ordered(mut problems: Vec<&'static str>) -> Vec<&'static str> {
    problems.sort_by_key(|problem| PROBLEM_ORDER.iter().position(|known| known == problem));
    problems.dedup();
    problems
}

fn email_row(
    route: &'static str,
    settings: &Settings,
    live: &Liveness,
    purpose: Purpose,
) -> RouteStatus {
    let (primary, fallback) = email_providers(settings, purpose);
    let mut problems = Vec::new();
    for provider in [Some(primary), fallback].into_iter().flatten() {
        provider_problems(&mut problems, live, provider, Lane::Email);
    }
    RouteStatus {
        route,
        primary: Some(primary),
        fallback,
        effective: effective(primary, fallback, |p| email_ready(live, p)),
        problems: ordered(problems),
    }
}

fn ghana_row(
    route: &'static str,
    settings: &Settings,
    live: &Liveness,
    purpose: Purpose,
) -> RouteStatus {
    let (primary, fallback) = ghana_providers(settings, purpose);
    let mut problems = Vec::new();
    for provider in [Some(primary), fallback].into_iter().flatten() {
        provider_problems(&mut problems, live, provider, Lane::Sms(purpose));
    }
    if primary == Provider::Onesignal {
        problems.push("onesignal_ghana_unsupported");
    }
    RouteStatus {
        route,
        primary: Some(primary),
        fallback,
        effective: effective(primary, fallback, |p| sms_ready(live, p, purpose)),
        problems: ordered(problems),
    }
}

fn international_row(
    route: &'static str,
    settings: &Settings,
    live: &Liveness,
    purpose: Purpose,
) -> RouteStatus {
    let mut switches = Vec::new();
    if !settings.international_sms_enabled {
        switches.push("international_off");
    }
    if purpose == Purpose::Otp {
        if !settings.otp_via_onesignal {
            switches.push("otp_via_onesignal_off");
        }
        if !settings.international_otp_enabled {
            switches.push("international_off");
        }
    }
    if !switches.is_empty() {
        return RouteStatus {
            route,
            primary: Some(Provider::Onesignal),
            fallback: None,
            effective: "off",
            problems: ordered(switches),
        };
    }
    let mut problems = Vec::new();
    provider_problems(&mut problems, live, Provider::Onesignal, Lane::Sms(purpose));
    RouteStatus {
        route,
        primary: Some(Provider::Onesignal),
        fallback: None,
        effective: if sms_ready(live, Provider::Onesignal, purpose) {
            "onesignal"
        } else {
            "log"
        },
        problems: ordered(problems),
    }
}

fn push_row(settings: &Settings, live: &Liveness) -> RouteStatus {
    if !settings.push_enabled {
        return RouteStatus {
            route: "push",
            primary: Some(Provider::Onesignal),
            fallback: None,
            effective: "off",
            problems: vec!["push_off"],
        };
    }
    let mut problems = Vec::new();
    if !live.onesignal {
        problems.push("onesignal_not_live");
    }
    if !live.admin_push_app {
        problems.push("admin_app_missing");
    }
    RouteStatus {
        route: "push",
        primary: Some(Provider::Onesignal),
        fallback: None,
        effective: if live.onesignal { "onesignal" } else { "log" },
        problems: ordered(problems),
    }
}

#[cfg(test)]
mod tests {
    use super::plan as route_plan;
    use super::*;

    fn live_all() -> Liveness {
        Liveness {
            plunk: true,
            appstract_sms: true,
            onesignal: true,
            onesignal_email_sender: true,
            onesignal_sms_sender: true,
            onesignal_otp_sms_sender: true,
            admin_push_app: true,
        }
    }

    fn nothing_live() -> Liveness {
        Liveness::default()
    }

    fn with_intl(mut settings: Settings) -> Settings {
        settings.international_sms_enabled = true;
        settings
    }

    fn ghana() -> &'static str {
        "+233241234567"
    }

    const UK: &str = "+447700900123";

    // One test per row of `development-plan.md` §16.3 and `providers.md` §13.2.

    #[test]
    fn email_plunk_first_and_onesignal_as_fallback_when_both_are_live() {
        let plan = route_plan(
            &Settings::defaults(),
            &live_all(),
            "guest@example.com",
            Purpose::Message,
            0,
        );
        assert_eq!(plan.route, RouteKind::Email);
        assert_eq!(plan.attempts, [Provider::Plunk, Provider::Onesignal]);
        assert_eq!(plan.blocked, None);
    }

    #[test]
    fn email_with_plunk_not_live_uses_onesignal_when_fallback_is_on() {
        let live = Liveness {
            plunk: false,
            ..live_all()
        };
        let plan = route_plan(
            &Settings::defaults(),
            &live,
            "guest@example.com",
            Purpose::Message,
            0,
        );
        assert_eq!(plan.attempts, [Provider::Onesignal]);
    }

    #[test]
    fn email_with_fallback_off_and_plunk_not_live_is_logged_not_sent_elsewhere() {
        let settings = Settings {
            fallback_enabled: false,
            ..Settings::defaults()
        };
        let live = Liveness {
            plunk: false,
            ..live_all()
        };
        let plan = route_plan(&settings, &live, "guest@example.com", Purpose::Message, 0);
        assert!(plan.attempts.is_empty());
        assert_eq!(plan.blocked, None);
    }

    #[test]
    fn email_onesignal_primary_without_an_email_sender_is_not_live() {
        let settings = Settings {
            email_provider: Provider::Onesignal,
            ..Settings::defaults()
        };
        let live = Liveness {
            onesignal_email_sender: false,
            ..live_all()
        };
        let plan = route_plan(&settings, &live, "guest@example.com", Purpose::Message, 0);
        assert_eq!(plan.attempts, [Provider::Plunk]);
    }

    #[test]
    fn a_code_with_codes_through_onesignal_off_is_plunk_only() {
        let live = live_all();
        let plan = route_plan(
            &Settings::defaults(),
            &live,
            "guest@example.com",
            Purpose::Otp,
            0,
        );
        assert_eq!(plan.attempts, [Provider::Plunk]);
        let plunk_down = Liveness {
            plunk: false,
            ..live
        };
        let plan = route_plan(
            &Settings::defaults(),
            &plunk_down,
            "guest@example.com",
            Purpose::Otp,
            0,
        );
        assert!(
            plan.attempts.is_empty(),
            "OneSignal is never a step for a code while the switch is off"
        );
    }

    #[test]
    fn a_code_with_codes_through_onesignal_on_starts_at_the_email_provider() {
        let settings = Settings {
            otp_via_onesignal: true,
            ..Settings::defaults()
        };
        let plan = route_plan(&settings, &live_all(), "guest@example.com", Purpose::Otp, 0);
        assert_eq!(plan.attempts, [Provider::Plunk, Provider::Onesignal]);
    }

    #[test]
    fn a_ghana_mobile_goes_to_appstract_and_never_to_onesignal_by_itself() {
        let plan = route_plan(
            &Settings::defaults(),
            &live_all(),
            ghana(),
            Purpose::Message,
            0,
        );
        assert_eq!(plan.route, RouteKind::GhanaSms);
        assert_eq!(plan.attempts, [Provider::AppstractSms]);
        let appstract_down = Liveness {
            appstract_sms: false,
            ..live_all()
        };
        let plan = route_plan(
            &Settings::defaults(),
            &appstract_down,
            ghana(),
            Purpose::Message,
            0,
        );
        assert!(
            plan.attempts.is_empty(),
            "no automatic move to OneSignal for Ghana (F4)"
        );
        assert_eq!(
            plan.blocked, None,
            "the log sender takes it, the message is not blocked"
        );
    }

    #[test]
    fn a_ghana_mobile_on_onesignal_falls_back_to_appstract_when_fallback_is_on() {
        let settings = Settings {
            ghana_sms_provider: Provider::Onesignal,
            ..Settings::defaults()
        };
        let plan = route_plan(&settings, &live_all(), ghana(), Purpose::Message, 0);
        assert_eq!(plan.attempts, [Provider::Onesignal, Provider::AppstractSms]);
        let no_sender = Liveness {
            onesignal_sms_sender: false,
            ..live_all()
        };
        let plan = route_plan(&settings, &no_sender, ghana(), Purpose::Message, 0);
        assert_eq!(plan.attempts, [Provider::AppstractSms]);
    }

    #[test]
    fn a_ghana_code_with_codes_through_onesignal_off_is_appstract_even_when_set_to_onesignal() {
        let settings = Settings {
            ghana_sms_provider: Provider::Onesignal,
            ..Settings::defaults()
        };
        let plan = route_plan(&settings, &live_all(), ghana(), Purpose::Otp, 0);
        assert_eq!(plan.attempts, [Provider::AppstractSms]);
    }

    #[test]
    fn an_international_number_with_the_switch_off_is_blocked() {
        let plan = route_plan(&Settings::defaults(), &live_all(), UK, Purpose::Message, 0);
        assert_eq!(plan.route, RouteKind::InternationalSms);
        assert_eq!(plan.blocked, Some(Blocked::InternationalOff));
        assert!(plan.attempts.is_empty());
    }

    #[test]
    fn an_international_number_outside_the_allowed_prefixes_is_blocked() {
        let plan = route_plan(
            &with_intl(Settings::defaults()),
            &live_all(),
            "+2348012345678",
            Purpose::Message,
            0,
        );
        assert_eq!(plan.blocked, Some(Blocked::CountryNotAllowed));
    }

    #[test]
    fn the_daily_cap_blocks_at_the_cap_and_not_below_it() {
        let settings = with_intl(Settings::defaults());
        let at_cap = route_plan(&settings, &live_all(), UK, Purpose::Message, 100);
        assert_eq!(at_cap.blocked, Some(Blocked::DailyCap));
        let below = route_plan(&settings, &live_all(), UK, Purpose::Message, 99);
        assert_eq!(below.blocked, None);
        assert_eq!(below.attempts, [Provider::Onesignal]);
    }

    #[test]
    fn an_international_number_with_onesignal_not_live_is_provider_off() {
        let plan = route_plan(
            &with_intl(Settings::defaults()),
            &nothing_live(),
            UK,
            Purpose::Message,
            0,
        );
        assert_eq!(plan.blocked, Some(Blocked::ProviderOff));
    }

    #[test]
    fn an_international_number_with_every_switch_and_a_sender_goes_to_onesignal_once() {
        let plan = route_plan(
            &with_intl(Settings::defaults()),
            &live_all(),
            UK,
            Purpose::Message,
            0,
        );
        assert_eq!(plan.attempts, [Provider::Onesignal]);
        assert_eq!(plan.blocked, None);
    }

    #[test]
    fn an_international_code_needs_both_code_switches() {
        let settings = with_intl(Settings::defaults());
        let plan = route_plan(&settings, &live_all(), UK, Purpose::Otp, 0);
        assert_eq!(plan.blocked, Some(Blocked::OtpInternationalOff));
        let both = Settings {
            otp_via_onesignal: true,
            international_otp_enabled: true,
            ..settings
        };
        let plan = route_plan(&both, &live_all(), UK, Purpose::Otp, 0);
        assert_eq!(plan.attempts, [Provider::Onesignal]);
    }

    #[test]
    fn a_placeholder_or_a_non_e164_number_is_an_invalid_recipient() {
        for to in [
            "guest@phone.ebaar.invalid",
            "0241234567",
            "+2331234",
            "+233 24 123 4567",
            "not-an-address",
        ] {
            let plan = route_plan(&Settings::defaults(), &live_all(), to, Purpose::Message, 0);
            assert_eq!(plan.blocked, Some(Blocked::InvalidRecipient), "{to}");
            assert!(plan.attempts.is_empty(), "{to}");
        }
    }

    #[test]
    fn push_needs_the_switch_live_onesignal_and_for_admin_the_admin_app() {
        let settings = Settings {
            push_enabled: true,
            ..Settings::defaults()
        };
        assert!(push_available(&settings, &live_all(), Surface::Web));
        assert!(push_available(&settings, &live_all(), Surface::Admin));
        let no_admin = Liveness {
            admin_push_app: false,
            ..live_all()
        };
        assert!(push_available(&settings, &no_admin, Surface::Web));
        assert!(!push_available(&settings, &no_admin, Surface::Admin));
        assert!(!push_available(
            &Settings::defaults(),
            &live_all(),
            Surface::Web
        ));
        assert!(!push_available(&settings, &nothing_live(), Surface::Web));
    }

    #[test]
    fn the_defaults_have_every_route_off_or_logged_and_the_contract_order() {
        let table = route_table(&Settings::defaults(), &nothing_live());
        let names: Vec<&str> = table.iter().map(|row| row.route).collect();
        assert_eq!(
            names,
            [
                "email",
                "otp_email",
                "ghana_sms",
                "otp_ghana_sms",
                "international_sms",
                "otp_international_sms",
                "push"
            ]
        );
        assert_eq!(table[0].effective, "log");
        assert_eq!(table[4].effective, "off");
        assert_eq!(table[4].problems, ["international_off"]);
        assert_eq!(table[6].problems, ["push_off"]);
    }

    #[test]
    fn a_route_problem_list_follows_the_fixed_order() {
        let settings = Settings {
            ghana_sms_provider: Provider::Onesignal,
            push_enabled: true,
            ..Settings::defaults()
        };
        let table = route_table(&settings, &nothing_live());
        assert_eq!(
            table[2].problems,
            [
                "appstract_not_live",
                "onesignal_not_live",
                "onesignal_ghana_unsupported"
            ]
        );
        assert_eq!(
            table[6].problems,
            ["onesignal_not_live", "admin_app_missing"]
        );
    }

    #[test]
    fn codes_are_live_when_their_provider_is_and_the_international_codes_need_all_four_parts() {
        assert!(code_route_live(&Settings::defaults(), &live_all(), true));
        assert!(!code_route_live(
            &Settings::defaults(),
            &nothing_live(),
            true
        ));
        assert!(code_route_live(&Settings::defaults(), &live_all(), false));
        let settings = with_intl(Settings {
            otp_via_onesignal: true,
            international_otp_enabled: true,
            ..Settings::defaults()
        });
        assert!(international_codes_open(&settings, &live_all()));
        assert!(!international_codes_open(
            &settings,
            &Liveness {
                onesignal_otp_sms_sender: false,
                ..live_all()
            }
        ));
        assert!(!international_codes_open(
            &with_intl(Settings::defaults()),
            &live_all()
        ));
    }
}
