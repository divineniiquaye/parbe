use std::error::Error as StdError;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use reqwest::{StatusCode, Url};

pub const TIMEOUT: Duration = Duration::from_secs(10);
pub const MAX_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_REDIRECTS: usize = 3;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum FetchError {
    #[error("the feed URL is not valid")]
    InvalidUrl,
    #[error("the feed must be fetched over https")]
    NotHttps,
    #[error("the feed host resolves to a private or local address")]
    PrivateAddress,
    #[error("the feed answered with HTTP {0}")]
    Status(u16),
    #[error("the feed redirected too many times")]
    TooManyRedirects,
    #[error("the feed is larger than 2 MiB")]
    TooLarge,
    #[error("the feed could not be reached: {0}")]
    Network(String),
}

#[derive(Debug, thiserror::Error)]
#[error("the feed host resolves to a private or local address")]
pub struct ForbiddenAddress;

pub fn is_forbidden_ip(ip: IpAddr) -> bool {
    match ip.to_canonical() {
        IpAddr::V4(v4) => {
            let o = v4.octets();
            v4.is_loopback()
                || v4.is_private()
                || v4.is_link_local()
                || v4.is_unspecified()
                || v4.is_broadcast()
                || v4.is_documentation()
                || v4.is_multicast() // 224.0.0.0/4
                || o[0] == 0 // 0.0.0.0/8
                || o[0] >= 240 // 240.0.0.0/4 reserved
                || (o[0] == 100 && (64..=127).contains(&o[1])) // 100.64.0.0/10 carrier-grade NAT
                || (o[0] == 198 && (o[1] == 18 || o[1] == 19)) // 198.18.0.0/15 benchmarking
                || (o[0] == 192 && o[1] == 0 && o[2] == 0) // 192.0.0.0/24 IETF assignments
        }
        IpAddr::V6(v6) => {
            let s = v6.segments();
            v6.is_loopback()
                || v6.is_unspecified()
                || (s[0] & 0xfe00) == 0xfc00 // fc00::/7 unique local
                || (s[0] & 0xffc0) == 0xfe80 // fe80::/10 link-local
                || (s[0] & 0xffc0) == 0xfec0 // fec0::/10 site-local (deprecated)
                || (s[0] & 0xff00) == 0xff00 // ff00::/8 multicast
                || s[0] == 0x2002 // 2002::/16 6to4 embeds an IPv4 address
                || s[..6].iter().all(|&seg| seg == 0) // ::/96 IPv4-compatible
                || (s[0] == 0x64 && s[1] == 0xff9b && s[2..6].iter().all(|&seg| seg == 0)) // 64:ff9b::/96 NAT64
        }
    }
}

pub struct GuardedResolver {
    inner: Arc<dyn Resolve>,
}

impl GuardedResolver {
    pub fn new(inner: Arc<dyn Resolve>) -> Self {
        Self { inner }
    }
}

impl Resolve for GuardedResolver {
    fn resolve(&self, name: Name) -> Resolving {
        let pending = self.inner.resolve(name);
        Box::pin(async move {
            let answers: Vec<SocketAddr> = pending.await?.collect();
            if answers.is_empty() {
                return Err("the host has no addresses".into());
            }
            let public: Vec<SocketAddr> = answers
                .into_iter()
                .filter(|addr| !is_forbidden_ip(addr.ip()))
                .collect();
            if public.is_empty() {
                return Err(ForbiddenAddress.into());
            }
            Ok(Box::new(public.into_iter()) as Addrs)
        })
    }
}

pub struct SystemResolver;

impl Resolve for SystemResolver {
    fn resolve(&self, name: Name) -> Resolving {
        let host = name.as_str().to_owned();
        Box::pin(async move {
            let addrs: Vec<SocketAddr> =
                tokio::net::lookup_host((host.as_str(), 0)).await?.collect();
            Ok(Box::new(addrs.into_iter()) as Addrs)
        })
    }
}

// The iCal client: names resolve through the guard, redirects are never followed by reqwest (each
// hop is checked here), no proxy is used (an env proxy would bypass the resolver), and the request
// timeout is [`TIMEOUT`].
// Built once in `AppState`.
pub fn client(inner: Arc<dyn Resolve>) -> Result<reqwest::Client, reqwest::Error> {
    reqwest::Client::builder()
        .timeout(TIMEOUT)
        .redirect(reqwest::redirect::Policy::none())
        .no_proxy()
        .dns_resolver(GuardedResolver::new(inner))
        .build()
}

pub async fn fetch_feed(
    client: &reqwest::Client,
    raw_url: &str,
    allow_private: bool,
) -> Result<String, FetchError> {
    fetch_feed_within(client, raw_url, allow_private, TIMEOUT).await
}

pub async fn fetch_feed_within(
    client: &reqwest::Client,
    raw_url: &str,
    allow_private: bool,
    budget: Duration,
) -> Result<String, FetchError> {
    match tokio::time::timeout(budget, fetch_hops(client, raw_url, allow_private)).await {
        Ok(result) => result,
        Err(_elapsed) => Err(FetchError::Network("timed out".into())),
    }
}

async fn fetch_hops(
    client: &reqwest::Client,
    raw_url: &str,
    allow_private: bool,
) -> Result<String, FetchError> {
    let mut url = Url::parse(raw_url).map_err(|_| FetchError::InvalidUrl)?;
    for _hop in 0..=MAX_REDIRECTS {
        check_destination(&url, allow_private)?;
        let mut response = client
            .get(url.clone())
            .send()
            .await
            .map_err(network_error)?;
        let status = response.status();
        if status.is_redirection() {
            let location = response
                .headers()
                .get(reqwest::header::LOCATION)
                .and_then(|v| v.to_str().ok())
                .ok_or(FetchError::Status(status.as_u16()))?;
            url = url.join(location).map_err(|_| FetchError::InvalidUrl)?;
            continue;
        }
        if status != StatusCode::OK {
            return Err(FetchError::Status(status.as_u16()));
        }
        if response
            .content_length()
            .is_some_and(|len| len > MAX_BYTES as u64)
        {
            return Err(FetchError::TooLarge);
        }
        let mut body = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(network_error)? {
            if body.len() + chunk.len() > MAX_BYTES {
                return Err(FetchError::TooLarge);
            }
            body.extend_from_slice(&chunk);
        }
        return Ok(String::from_utf8_lossy(&body).into_owned());
    }
    Err(FetchError::TooManyRedirects)
}

fn check_destination(url: &Url, allow_private: bool) -> Result<(), FetchError> {
    if url.scheme() != "https" && !(allow_private && url.scheme() == "http") {
        return Err(FetchError::NotHttps);
    }
    if allow_private {
        return Ok(());
    }
    let host = url.host_str().ok_or(FetchError::InvalidUrl)?;
    let literal = host.trim_start_matches('[').trim_end_matches(']');
    match literal.parse::<IpAddr>() {
        Ok(ip) => reject_if_forbidden(ip),
        Err(_) => Ok(()),
    }
}

fn network_error(err: reqwest::Error) -> FetchError {
    if refused_by_guard(&err) {
        return FetchError::PrivateAddress;
    }
    let reason = if err.is_timeout() {
        "timed out"
    } else if err.is_connect() {
        "connection failed"
    } else {
        "request failed"
    };
    FetchError::Network(reason.into())
}

fn refused_by_guard(err: &(dyn StdError + 'static)) -> bool {
    let mut current = Some(err);
    while let Some(source) = current {
        if source.is::<ForbiddenAddress>() {
            return true;
        }
        current = source.source();
    }
    false
}

fn reject_if_forbidden(ip: IpAddr) -> Result<(), FetchError> {
    if is_forbidden_ip(ip) {
        Err(FetchError::PrivateAddress)
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forbids_private_loopback_and_link_local() {
        for ip in [
            "127.0.0.1",
            "10.1.2.3",
            "172.16.0.9",
            "192.168.1.1",
            "169.254.169.254",
            "0.0.0.0",
            "100.64.0.1",
            "::1",
            "fd00::1",
            "fe80::1",
            "::ffff:10.0.0.1",
        ] {
            assert!(is_forbidden_ip(ip.parse().unwrap()), "{ip} must be refused");
        }
    }

    #[test]
    fn allows_public_addresses() {
        for ip in ["8.8.8.8", "151.101.1.140", "2606:4700:4700::1111"] {
            assert!(!is_forbidden_ip(ip.parse().unwrap()), "{ip} is public");
        }
    }

    #[test]
    fn forbids_the_special_purpose_ranges() {
        for ip in [
            "64:ff9b::808:808",
            "2002:7f00:1::1",
            "::8.8.8.8",
            "fec0::1",
            "ff02::1",
            "224.0.0.1",
            "239.255.255.250",
            "240.0.0.1",
            "255.255.255.255",
            "198.18.0.1",
            "198.19.255.255",
            "192.0.0.5",
        ] {
            assert!(is_forbidden_ip(ip.parse().unwrap()), "{ip} must be refused");
        }
    }

    #[tokio::test]
    async fn guard_keeps_public_answers_and_refuses_when_none_remain() {
        let mixed = GuardedResolver::new(Arc::new(Answers(vec!["127.0.0.1", "93.184.216.34"])));
        let kept: Vec<SocketAddr> = mixed
            .resolve("feed.example.test".parse().unwrap())
            .await
            .expect("one public answer remains")
            .collect();
        assert_eq!(kept, vec!["93.184.216.34:0".parse::<SocketAddr>().unwrap()]);

        let loopback_only =
            GuardedResolver::new(Arc::new(Answers(vec!["127.0.0.1", "169.254.169.254"])));
        let err = loopback_only
            .resolve("feed.example.test".parse().unwrap())
            .await
            .err()
            .expect("no public answer: refused");
        assert!(err.is::<ForbiddenAddress>());
    }

    #[tokio::test]
    async fn a_name_that_only_resolves_to_loopback_is_refused_at_connect_time() {
        let client = client(Arc::new(Answers(vec!["127.0.0.1"]))).expect("client builds");
        assert_eq!(
            fetch_feed(&client, "https://feed.example.test/a.ics", false).await,
            Err(FetchError::PrivateAddress)
        );
    }

    #[tokio::test]
    async fn the_whole_fetch_is_bounded_by_one_budget() {
        let client = client(Arc::new(Never)).expect("client builds");
        assert_eq!(
            fetch_feed_within(
                &client,
                "https://feed.example.test/a.ics",
                false,
                Duration::from_millis(50)
            )
            .await,
            Err(FetchError::Network("timed out".into()))
        );
    }

    struct Answers(Vec<&'static str>);

    impl Resolve for Answers {
        fn resolve(&self, _name: Name) -> Resolving {
            let addrs: Vec<SocketAddr> = self
                .0
                .iter()
                .map(|ip| SocketAddr::new(ip.parse().unwrap(), 0))
                .collect();
            Box::pin(async move { Ok(Box::new(addrs.into_iter()) as Addrs) })
        }
    }

    struct Never;

    impl Resolve for Never {
        fn resolve(&self, _name: Name) -> Resolving {
            Box::pin(std::future::pending())
        }
    }

    #[tokio::test]
    async fn refuses_plain_http_and_private_literals_without_the_test_hook() {
        let client = reqwest::Client::new();
        assert_eq!(
            fetch_feed(&client, "http://example.com/a.ics", false).await,
            Err(FetchError::NotHttps)
        );
        assert_eq!(
            fetch_feed(&client, "https://127.0.0.1/a.ics", false).await,
            Err(FetchError::PrivateAddress)
        );
        assert_eq!(
            fetch_feed(&client, "https://169.254.169.254/latest", false).await,
            Err(FetchError::PrivateAddress)
        );
    }
}
