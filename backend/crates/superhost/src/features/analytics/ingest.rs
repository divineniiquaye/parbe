pub const OTHER: &str = "/other";

pub const MAX_EVENTS_PER_VISITOR_HOUR: i64 = 120;

pub const MAX_OTHER_PER_DAY: i64 = 1_000;

// Case-insensitive fragments of the bot list in `data-model.md` §10.9.6.
// A user agent that contains any of them is dropped and never stored.
pub const BOT_PATTERNS: [&str; 21] = [
    "bot",
    "crawl",
    "spider",
    "slurp",
    "preview",
    "headless",
    "lighthouse",
    "pingdom",
    "monitor",
    "facebookexternalhit",
    "whatsapp",
    "telegram",
    "curl",
    "wget",
    "python",
    "go-http",
    "java/",
    "okhttp",
    "axios",
    "node-fetch",
    "vercel",
];

const STATIC_PATHS: [&str; 15] = [
    "/",
    "/homes",
    "/spaces",
    "/about",
    "/experiences",
    "/corporate",
    "/contact",
    "/privacy",
    "/terms",
    "/refund-policy",
    "/sign-in",
    "/sign-up",
    "/verify",
    "/forgot-password",
    "/account",
];

#[must_use]
pub fn normalise_path(raw: &str) -> String {
    let lowered = raw.to_ascii_lowercase();
    let before_query = lowered.split(['?', '#']).next().unwrap_or_default();
    let without_query = before_query.trim_end_matches('/');
    let mut path = if without_query.is_empty() {
        "/".to_owned()
    } else {
        without_query.to_owned()
    };

    if path == "/bookings" || path.starts_with("/bookings/") {
        return "/bookings".to_owned();
    }
    if path == "/reviews" || path.starts_with("/reviews/") {
        return "/reviews".to_owned();
    }
    if let Some(rest) = path.strip_prefix("/homes/") {
        let (slug, book) = match rest.strip_suffix("/book") {
            Some(slug) => (slug, true),
            None => (rest, false),
        };
        if !valid_slug(slug) {
            return OTHER.to_owned();
        }
        path = if book {
            format!("/homes/{slug}/book")
        } else {
            format!("/homes/{slug}")
        };
        return path;
    }
    if STATIC_PATHS.contains(&path.as_str()) {
        return path;
    }
    OTHER.to_owned()
}

#[must_use]
pub fn valid_slug(slug: &str) -> bool {
    (1..=80).contains(&slug.len())
        && slug.split('-').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        })
}

#[must_use]
pub fn property_slug(path: &str) -> Option<&str> {
    let rest = path.strip_prefix("/homes/")?;
    Some(rest.strip_suffix("/book").unwrap_or(rest))
}

#[must_use]
pub fn is_bot(user_agent: &str) -> bool {
    let ua = user_agent.to_ascii_lowercase();
    BOT_PATTERNS.iter().any(|pattern| ua.contains(pattern))
}

#[must_use]
pub fn device_class(user_agent: &str) -> &'static str {
    let ua = user_agent.to_ascii_lowercase();
    if ua.contains("ipad")
        || ua.contains("tablet")
        || (ua.contains("android") && !ua.contains("mobile"))
    {
        "tablet"
    } else if ua.contains("mobi") {
        "mobile"
    } else {
        "desktop"
    }
}

#[must_use]
pub fn country_code(raw: &str) -> Option<String> {
    let bytes = raw.as_bytes();
    if bytes.len() == 2 && bytes.iter().all(u8::is_ascii_alphabetic) {
        Some(raw.to_ascii_uppercase())
    } else {
        None
    }
}

#[must_use]
pub fn referrer_host(raw: &str, web_url: Option<&str>) -> Option<String> {
    let host = url_host(raw)?;
    if let Some(own) = web_url.and_then(url_host)
        && (host == own || host == format!("www.{own}"))
    {
        return None;
    }
    Some(host)
}

fn url_host(raw: &str) -> Option<String> {
    let (_, rest) = raw.split_once("://")?;
    let authority = rest.split(['/', '?', '#']).next()?.trim();
    if authority.is_empty() {
        return None;
    }
    let after_user = authority
        .rsplit_once('@')
        .map_or(authority, |(_, host)| host);
    let host = match after_user.rsplit_once(':') {
        Some((host, port)) if !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit()) => host,
        // A colon that is not a numeric port is an IPv6 literal or malformed, neither of which the
        // `referrer_host` column can store.
        Some(_) => return None,
        None => after_user,
    };
    let host = host.to_ascii_lowercase();
    let shaped = !host.is_empty()
        && host.len() <= 253
        && host
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'-'));
    shaped.then_some(host)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_are_normalised_by_the_allow_list() {
        // The four contract cases.
        assert_eq!(normalise_path("/bookings/EB-7K3Q9P"), "/bookings");
        assert_eq!(normalise_path("/reviews/AbC123xYz"), "/reviews");
        assert_eq!(normalise_path("/homes/x?utm=y"), "/homes/x");
        assert_eq!(normalise_path("/HOMES/"), "/homes");
    }

    #[test]
    fn paths_drop_queries_fragments_case_and_trailing_slashes() {
        assert_eq!(normalise_path("/"), "/");
        assert_eq!(normalise_path(""), "/");
        assert_eq!(normalise_path("?utm=1"), "/");
        assert_eq!(normalise_path("/About/"), "/about");
        assert_eq!(normalise_path("/homes/x?utm=y"), "/homes/x");
        assert_eq!(
            normalise_path("/Homes/Osu-Garden-Flat/"),
            "/homes/osu-garden-flat"
        );
        assert_eq!(
            normalise_path("/Homes/Osu-Garden-Flat/Book?dates=1#top"),
            "/homes/osu-garden-flat/book"
        );
        assert_eq!(
            normalise_path("/homes/osu-garden-flat/book/"),
            "/homes/osu-garden-flat/book"
        );
    }

    #[test]
    fn dynamic_segments_collapse_to_one_bucket() {
        assert_eq!(normalise_path("/bookings"), "/bookings");
        assert_eq!(normalise_path("/bookings/"), "/bookings");
        assert_eq!(normalise_path("/BOOKINGS/EB-7K3Q9P?x=1"), "/bookings");
        assert_eq!(normalise_path("/bookings/EB-7K3Q9P/extra"), "/bookings");
        assert_eq!(normalise_path("/reviews"), "/reviews");
        assert_eq!(normalise_path("/reviews/"), "/reviews");
        assert_eq!(normalise_path("/reviews/abc/def"), "/reviews");
        assert_eq!(normalise_path("/reviews/EB-7K3Q9P?token=1"), "/reviews");
    }

    #[test]
    fn the_bare_review_page_is_reviews() {
        // `data-model.md` §10.9.4: `/reviews` and every `/reviews/…` normalise to `/reviews`.
        assert_eq!(normalise_path("/reviews"), "/reviews");
        assert_eq!(normalise_path("/Reviews"), "/reviews");
        assert_eq!(normalise_path("/reviews?from=1"), "/reviews");
        assert_eq!(normalise_path("/reviews#top"), "/reviews");
        assert_eq!(normalise_path("/reviews/AbC123xYz"), "/reviews");
        assert_eq!(normalise_path("/reviewsx/abc"), OTHER);
        assert_eq!(normalise_path("/reviewsx"), OTHER);
    }

    #[test]
    fn anything_outside_the_allow_list_is_other() {
        for path in [
            "/unknown",
            "/homes/Not_A_Slug",
            "/homes/x/book/extra",
            "/spaces/rooftop",
            "/admin",
            "/bookingsx",
            "/reviewsx/abc",
        ] {
            assert_eq!(normalise_path(path), OTHER, "path {path}");
        }
        for path in [
            "/spaces",
            "/account",
            "/experiences",
            "/refund-policy",
            "/sign-in",
        ] {
            assert_eq!(normalise_path(path), path);
        }
    }

    #[test]
    fn property_slugs_come_only_from_the_two_allowed_shapes() {
        assert_eq!(
            property_slug("/homes/osu-garden-flat"),
            Some("osu-garden-flat")
        );
        assert_eq!(
            property_slug("/homes/osu-garden-flat/book"),
            Some("osu-garden-flat")
        );
        assert_eq!(property_slug("/homes"), None);
        assert_eq!(property_slug("/"), None);
        assert_eq!(property_slug(OTHER), None);
    }

    #[test]
    fn every_bot_pattern_drops_its_user_agent() {
        for pattern in BOT_PATTERNS {
            let ua = format!("Mozilla/5.0 (compatible; {})", pattern.to_uppercase());
            assert!(is_bot(&ua), "pattern {pattern}");
        }
        assert!(is_bot("Googlebot/2.1 (+http://www.google.com/bot.html)"));
        assert!(is_bot("Mozilla/5.0 (compatible; YandexBot/3.0)"));
        assert!(!is_bot(
            "Mozilla/5.0 (iPhone; CPU iPhone OS 17_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.0 Mobile/15E148 Safari/604.1"
        ));
    }

    #[test]
    fn devices_follow_the_tablet_then_mobile_table() {
        let cases = [
            (
                "Mozilla/5.0 (iPad; CPU OS 17_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.0 Mobile/15E148 Safari/604.1",
                "tablet",
            ),
            (
                "Mozilla/5.0 (Linux; Android 13; SM-X700) AppleWebKit/537.36",
                "tablet",
            ),
            (
                "Mozilla/5.0 (Linux; Android 13; SM-G991B) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120 Mobile Safari/537.36",
                "mobile",
            ),
            (
                "Mozilla/5.0 (iPhone; CPU iPhone OS 17_0 like Mac OS X) Mobile/15E148",
                "mobile",
            ),
            (
                "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 Version/17.0 Safari/605.1.15",
                "desktop",
            ),
            (
                "Mozilla/5.0 (X11; Linux x86_64) Gecko/20100101 Firefox/121.0",
                "desktop",
            ),
        ];
        for (ua, expected) in cases {
            assert_eq!(device_class(ua), expected, "ua {ua}");
        }
    }

    #[test]
    fn countries_are_two_letters_else_unknown() {
        assert_eq!(country_code("GH").as_deref(), Some("GH"));
        assert_eq!(country_code("gh").as_deref(), Some("GH"));
        assert_eq!(country_code("gB").as_deref(), Some("GB"));
        assert_eq!(country_code(""), None);
        assert_eq!(country_code("G"), None);
        assert_eq!(country_code("USA"), None);
        assert_eq!(country_code("G1"), None);
        assert_eq!(country_code("1H"), None);
    }

    #[test]
    fn referrer_hosts_are_lowercased_and_drop_user_info_and_ports() {
        let web = Some("https://ebaarhomes.com");
        assert_eq!(
            referrer_host("https://Google.com/search?q=ebaar", web).as_deref(),
            Some("google.com")
        );
        assert_eq!(
            referrer_host("http://WWW.Airbnb.com:443/rooms/1", web).as_deref(),
            Some("www.airbnb.com")
        );
        assert_eq!(
            referrer_host("https://user:pass@Example.COM/x", web).as_deref(),
            Some("example.com")
        );
        assert_eq!(
            referrer_host("https://instagram.com", None).as_deref(),
            Some("instagram.com")
        );
    }

    #[test]
    fn own_hosts_and_unparseable_referrers_are_null() {
        let web = Some("https://ebaarhomes.com");
        assert_eq!(referrer_host("https://ebaarhomes.com/homes/osu", web), None);
        assert_eq!(
            referrer_host("https://www.ebaarhomes.com/homes/osu", web),
            None
        );
        assert_eq!(referrer_host("https://EBAARHOMES.COM/", web), None);
        for raw in [
            "",
            "ebaarhomes.com/homes",
            "not a url",
            "https://",
            "https://exa mple.com/x",
            "https://example.com:abc/x",
            "https://[::1]/x",
        ] {
            assert_eq!(referrer_host(raw, None), None, "referrer {raw}");
        }
        // A non-web scheme is still a URL with a host; the column stores it.
        assert_eq!(
            referrer_host("android-app://com.example", None).as_deref(),
            Some("com.example")
        );
    }

    #[test]
    fn a_www_web_url_is_also_its_own_host() {
        let web = Some("https://www.ebaarhomes.com");
        assert_eq!(referrer_host("https://www.ebaarhomes.com/x", web), None);
        assert_eq!(
            referrer_host("https://ebaarhomes.com/x", web).as_deref(),
            Some("ebaarhomes.com"),
            "the contract names only WEB_URL's host and its www. form"
        );
    }

    #[test]
    fn the_timezone_is_the_storefront_one() {
        assert_eq!(super::super::dto::TIMEZONE, "Africa/Accra");
    }
}
