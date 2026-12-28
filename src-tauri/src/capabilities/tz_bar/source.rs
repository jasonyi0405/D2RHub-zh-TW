//! Fetches Terror Zone schedules: where from, when, and what to do when an
//! answer is missing, stale or refuses the Token.

use super::settings::{Entry, SourceChoice};
use super::zones::{self, ParseError, Picked, TokenProblem, Zone};
use crate::capabilities::game_overlay::Language;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// A copy of the d2tz.info answer that its author publishes for D2R-TZ-Tracker.
/// It needs no Token but may stop being updated.
pub(crate) const PUBLIC_URL: &str =
    "https://pub-5d751f109af6422e8dd41f80718cd92a.r2.dev/tz_data.json";
/// Asked with the user's own Token, which only ever travels in a header.
pub(crate) const D2TZ_URL: &str = "https://api.d2tz.info/public/tz";

const TIMEOUT: Duration = Duration::from_secs(10);
const MAX_BODY: usize = 1024 * 1024;

const RETRY_SECONDS: i64 = 60;
/// Right after a change the sources have not been updated yet.
const AFTER_CHANGE_SECONDS: i64 = 60;
const QUICK_RETRIES: u32 = 5;
const SLOW_RETRY_SECONDS: i64 = 10 * 60;
const MAX_RETRY_AFTER_SECONDS: i64 = 60 * 60;
const TOKEN_REST_SECONDS: i64 = 30 * 60;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Server {
    Cn,
    International,
}

impl Server {
    pub(crate) fn choose(choice: SourceChoice, language: Language) -> Self {
        match choice {
            SourceChoice::Cn => Self::Cn,
            SourceChoice::International => Self::International,
            SourceChoice::Auto if language == Language::Simplified => Self::Cn,
            SourceChoice::Auto => Self::International,
        }
    }
}

/// Where the zones on display came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Origin {
    Cn,
    Token,
    Public,
    Custom,
}

impl Origin {
    fn describe(self) -> &'static str {
        match self {
            Self::Cn => "国服",
            Self::Token => "d2tz.info（个人 Token）",
            Self::Public => "公用网址",
            Self::Custom => "自定义网址",
        }
    }
}

/// Why an attempt brought nothing. No variant can carry an address or a Token.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case", tag = "code", content = "status")]
pub(crate) enum FetchError {
    Network,
    Status(u16),
    NotReady,
    Format,
    /// The bar is being switched off.
    Cancelled,
}

impl FetchError {
    fn describe(self) -> String {
        match self {
            Self::Network => "连不上服务器".to_string(),
            Self::Status(status) => format!("服务器返回 HTTP {status}"),
            Self::NotReady => "服务器的数据还没更新".to_string(),
            Self::Format => "数据格式不对".to_string(),
            Self::Cancelled => "已取消".to_string(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Reply {
    pub status: u16,
    pub body: String,
    pub etag: Option<String>,
    pub retry_after: Option<i64>,
}

/// The network, so that tests can stand in for it.
pub(crate) trait Transport: Send + Sync {
    /// The China source D2RHub has always used.
    fn cn(&self) -> Result<Vec<Zone>, FetchError>;
    fn get(&self, url: &str, token: Option<&str>, etag: Option<&str>) -> Result<Reply, FetchError>;
}

/// Gives up as soon as `stop` is raised, so switching the bar off or leaving
/// D2RHub never waits for a server.
pub(crate) struct Internet {
    stop: Arc<AtomicBool>,
}

impl Internet {
    pub(crate) fn new(stop: Arc<AtomicBool>) -> Self {
        Self { stop }
    }

    fn run<T>(
        &self,
        work: impl std::future::Future<Output = Result<T, FetchError>>,
    ) -> Result<T, FetchError> {
        tauri::async_runtime::block_on(async {
            let stopped = async {
                while !self.stop.load(Ordering::Acquire) {
                    tokio::time::sleep(Duration::from_millis(50)).await;
                }
            };
            tokio::select! {
                result = work => result,
                () = stopped => Err(FetchError::Cancelled),
            }
        })
    }
}

impl Transport for Internet {
    fn cn(&self) -> Result<Vec<Zone>, FetchError> {
        self.run(async {
            let items = crate::commands::terror_zone::fetch_terror_zone_items()
                .await
                .map_err(|_| FetchError::Network)?;
            Ok(items
                .into_iter()
                .filter_map(|item| {
                    let names = item.names();
                    (!names.is_empty()).then(|| Zone::cn(names, item.time, item.end_time))
                })
                .collect())
        })
    }

    fn get(&self, url: &str, token: Option<&str>, etag: Option<&str>) -> Result<Reply, FetchError> {
        self.run(get(url, token, etag))
    }
}

async fn get(url: &str, token: Option<&str>, etag: Option<&str>) -> Result<Reply, FetchError> {
    use reqwest::header::{HeaderValue, AUTHORIZATION, ETAG, IF_NONE_MATCH, RETRY_AFTER};
    // Errors of the client name the address, so none is passed on.
    let network = |_: reqwest::Error| FetchError::Network;
    let client = reqwest::Client::builder()
        .timeout(TIMEOUT)
        .build()
        .map_err(network)?;
    let mut request = client.get(url);
    if let Some(token) = token {
        let mut token = HeaderValue::from_str(token).map_err(|_| FetchError::Format)?;
        token.set_sensitive(true);
        request = request.header(AUTHORIZATION, token);
    }
    if let Some(etag) = etag {
        request = request.header(IF_NONE_MATCH, etag);
    }
    let mut response = request.send().await.map_err(network)?;
    let header = |name| {
        let value = response.headers().get(name)?;
        value.to_str().ok().map(str::to_string)
    };
    let mut reply = Reply {
        status: response.status().as_u16(),
        body: String::new(),
        etag: header(ETAG),
        retry_after: header(RETRY_AFTER).and_then(|value| value.trim().parse().ok()),
    };
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(network)? {
        if body.len() + chunk.len() > MAX_BODY {
            return Err(FetchError::Format);
        }
        body.extend_from_slice(&chunk);
    }
    // The content type says HTML although it is JSON; it is ignored.
    reply.body = String::from_utf8(body).map_err(|_| FetchError::Format)?;
    Ok(reply)
}

/// What the bar and the settings page know about the data.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Feed {
    pub zones: Vec<Zone>,
    pub origin: Option<Origin>,
    /// Unix seconds of the last answer that could be used.
    pub updated_at: Option<i64>,
    pub token_problem: Option<TokenProblem>,
    pub error: Option<FetchError>,
}

impl Feed {
    pub(crate) fn is_synced(&self) -> bool {
        self.updated_at.is_some()
    }

    pub(crate) fn pick(&self, now: i64) -> Picked<'_> {
        zones::pick(&self.zones, now)
    }

    /// What is wrong with the Token, once there is nothing else to show. The
    /// public copy without a current zone means that it is no longer updated.
    pub(crate) fn notice(&self, now: i64) -> Option<TokenProblem> {
        (self.origin == Some(Origin::Public) && self.pick(now).current.is_none())
            .then(|| self.token_problem.unwrap_or(TokenProblem::Required))
    }
}

struct Cached {
    url: String,
    etag: Option<String>,
    zones: Vec<Zone>,
}

struct Failure {
    error: FetchError,
    retry_after: Option<i64>,
}

impl From<FetchError> for Failure {
    fn from(error: FetchError) -> Self {
        Self {
            error,
            retry_after: None,
        }
    }
}

enum Refused {
    Token(TokenProblem),
    Failed(Failure),
}

/// Decides when to ask whom. Driven by the clock it is given, so a whole day
/// can be played through in a test.
pub(crate) struct Fetcher {
    feed: Feed,
    server: Option<Server>,
    token_revision: u64,
    next_at: i64,
    retries: u32,
    /// The change the next attempt waits for has not been seen yet.
    change_at: Option<i64>,
    token_rests_until: i64,
    cached: Option<Cached>,
    logged: Option<String>,
}

impl Default for Fetcher {
    fn default() -> Self {
        Self {
            feed: Feed::default(),
            server: None,
            token_revision: 0,
            next_at: i64::MIN,
            retries: 0,
            change_at: None,
            token_rests_until: i64::MIN,
            cached: None,
            logged: None,
        }
    }
}

impl Fetcher {
    pub(crate) fn feed(&self) -> &Feed {
        &self.feed
    }

    /// Follows the settings. Zones of another server disappear at once; a new
    /// Token keeps what is known until it brings something. Returns whether
    /// the feed changed.
    pub(crate) fn follow(&mut self, server: Server, token_revision: u64) -> bool {
        let moved = self.server != Some(server);
        if !moved && self.token_revision == token_revision {
            return false;
        }
        self.server = Some(server);
        self.token_revision = token_revision;
        self.next_at = i64::MIN;
        self.retries = 0;
        self.change_at = None;
        self.token_rests_until = i64::MIN;
        self.feed.token_problem = None;
        if moved {
            self.feed = Feed::default();
            self.logged = None;
        }
        true
    }

    pub(crate) fn is_due(&self, now: i64) -> bool {
        self.server.is_some() && now >= self.next_at
    }

    pub(crate) fn fetch(&mut self, transport: &dyn Transport, entry: &Entry, now: i64) {
        let answer = match self.server {
            Some(Server::Cn) => transport
                .cn()
                .map(|zones| (Origin::Cn, zones))
                .map_err(Failure::from),
            Some(Server::International) => self.international(transport, entry, now),
            None => return,
        };
        match answer {
            Ok((origin, zones)) => {
                // An empty answer must not wipe out a round that still runs.
                if !zones.is_empty() || self.feed.pick(now).current.is_none() {
                    self.feed.zones = zones;
                }
                self.feed.origin = Some(origin);
                self.feed.updated_at = Some(now);
                self.feed.error = None;
                self.schedule(now);
                self.log_success(origin, now);
            }
            Err(Failure {
                error: FetchError::Cancelled,
                ..
            }) => {}
            Err(Failure { error, retry_after }) => {
                self.feed.error = Some(error);
                let wait = retry_after
                    .unwrap_or(RETRY_SECONDS)
                    .clamp(1, MAX_RETRY_AFTER_SECONDS);
                self.next_at = now + wait;
                self.log_once("WARN", format!("取得 TZ 数据失败：{}", error.describe()));
            }
        }
    }

    fn international(
        &mut self,
        transport: &dyn Transport,
        entry: &Entry,
        now: i64,
    ) -> Result<(Origin, Vec<Zone>), Failure> {
        if let Entry::Token(token) = entry {
            if now >= self.token_rests_until {
                match self.ask(transport, D2TZ_URL, Some(token)) {
                    Ok(zones) => {
                        self.feed.token_problem = None;
                        return Ok((Origin::Token, zones));
                    }
                    Err(Refused::Token(problem)) => {
                        self.feed.token_problem = Some(problem);
                        self.token_rests_until = now + TOKEN_REST_SECONDS;
                        super::log(
                            "WARN",
                            &format!("API Token 不能用（{problem:?}），改用公用网址"),
                        );
                    }
                    Err(Refused::Failed(failure)) => return Err(failure),
                }
            }
        }
        let (origin, url) = match entry {
            Entry::Url(url) => (Origin::Custom, url.as_str()),
            _ => (Origin::Public, PUBLIC_URL),
        };
        match self.ask(transport, url, None) {
            Ok(zones) => Ok((origin, zones)),
            Err(Refused::Failed(failure)) => Err(failure),
            // An address that wants a Token was not asked with one.
            Err(Refused::Token(_)) => Err(FetchError::Format.into()),
        }
    }

    fn ask(
        &mut self,
        transport: &dyn Transport,
        url: &str,
        token: Option<&str>,
    ) -> Result<Vec<Zone>, Refused> {
        let failed = |error: FetchError| Refused::Failed(error.into());
        if token.is_some_and(|token| !is_plausible_token(token)) {
            return Err(Refused::Token(TokenProblem::Invalid));
        }
        let known = self
            .cached
            .as_ref()
            .filter(|cached| token.is_none() && cached.url == url);
        let etag = known.and_then(|cached| cached.etag.as_deref());
        let reply = transport.get(url, token, etag).map_err(failed)?;
        match reply.status {
            304 => {
                return known
                    .map(|cached| cached.zones.clone())
                    .ok_or_else(|| failed(FetchError::Format));
            }
            200..=299 => {}
            401 | 403 => {
                return Err(match zones::parse_d2tz(&reply.body) {
                    Err(ParseError::Token(problem)) => Refused::Token(problem),
                    _ if token.is_some() => Refused::Token(TokenProblem::Invalid),
                    _ => failed(FetchError::Status(reply.status)),
                });
            }
            503 => {
                return Err(Refused::Failed(Failure {
                    error: FetchError::NotReady,
                    retry_after: reply.retry_after,
                }));
            }
            status => return Err(failed(FetchError::Status(status))),
        }
        let zones = zones::parse_d2tz(&reply.body).map_err(|error| match error {
            ParseError::Token(problem) if token.is_some() => Refused::Token(problem),
            _ => failed(FetchError::Format),
        })?;
        if token.is_none() {
            self.cached = Some(Cached {
                url: url.to_string(),
                etag: reply.etag,
                zones: zones.clone(),
            });
        }
        Ok(zones)
    }

    /// Once the following round is known there is nothing to ask until it has
    /// begun. Otherwise ask a few times quickly, then rarely.
    fn schedule(&mut self, now: i64) {
        let picked = self.feed.pick(now);
        let has_next = picked.next.is_some();
        let change = match (picked.current, picked.next) {
            (Some(current), _) => Some(current.end + 1),
            (None, Some(next)) => Some(next.start),
            (None, None) => None,
        };
        if self.change_at.is_some_and(|at| now >= at) {
            self.retries = 0;
        }
        self.change_at = change;
        let after_change = change.map(|at| at + AFTER_CHANGE_SECONDS);
        self.next_at = if has_next {
            self.retries = 0;
            after_change.unwrap_or(now + SLOW_RETRY_SECONDS)
        } else {
            let wait = if self.retries < QUICK_RETRIES {
                self.retries += 1;
                RETRY_SECONDS
            } else {
                SLOW_RETRY_SECONDS
            };
            let retry = now + wait;
            after_change.map_or(retry, |at| at.min(retry).max(now + RETRY_SECONDS))
        };
    }

    fn log_success(&mut self, origin: Origin, now: i64) {
        let picked = self.feed.pick(now);
        let known = |known: bool| if known { "有" } else { "没有" };
        self.log_once(
            "INFO",
            format!(
                "取得 TZ 数据成功：来源 {}，{}目前场景，{}下一个场景",
                origin.describe(),
                known(picked.current.is_some()),
                known(picked.next.is_some()),
            ),
        );
    }

    fn log_once(&mut self, level: &str, message: String) {
        if self.logged.as_ref() != Some(&message) {
            super::log(level, &message);
            self.logged = Some(message);
        }
    }
}

/// Anything else cannot be sent in a header, or was meant as an address.
fn is_plausible_token(token: &str) -> bool {
    token.bytes().all(|byte| byte.is_ascii_graphic()) && !token.contains("://")
}

/// Outcome of the test button.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub(crate) struct TestResult {
    pub origin: Origin,
    pub token_problem: Option<TokenProblem>,
    pub error: Option<FetchError>,
    /// Whether the answer covers this moment.
    pub current: bool,
}

/// Asks exactly the source an entry stands for, without any fallback.
pub(crate) fn test_entry(transport: &dyn Transport, entry: &Entry, now: i64) -> TestResult {
    let (origin, url, token) = match entry {
        Entry::Empty => (Origin::Public, PUBLIC_URL, None),
        Entry::Url(url) => (Origin::Custom, url.as_str(), None),
        Entry::Token(token) => (Origin::Token, D2TZ_URL, Some(token.as_str())),
    };
    let mut result = TestResult {
        origin,
        token_problem: None,
        error: None,
        current: false,
    };
    match Fetcher::default().ask(transport, url, token) {
        Ok(zones) => result.current = zones::pick(&zones, now).current.is_some(),
        Err(Refused::Token(problem)) => result.token_problem = Some(problem),
        Err(Refused::Failed(failure)) => result.error = Some(failure.error),
    }
    result
}
