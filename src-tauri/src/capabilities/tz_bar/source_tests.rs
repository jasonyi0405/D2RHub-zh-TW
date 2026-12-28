use super::settings::{Entry, SourceChoice};
use super::source::*;
use super::zones::{TokenProblem, Zone};
use crate::capabilities::game_overlay::Language::{English, Simplified, Traditional};
use parking_lot::Mutex;

const TOKEN: &str = "made-up-test-token-0815";
const ROUND: i64 = 1800;

#[derive(Clone, Debug, PartialEq)]
struct Asked {
    url: String,
    token: Option<String>,
    etag: Option<String>,
}

type Answer = Box<dyn Fn(&Asked) -> Result<Reply, FetchError> + Send + Sync>;

/// A server that answers whatever the test wants.
struct Net {
    answer: Mutex<Answer>,
    cn: Mutex<Result<Vec<Zone>, FetchError>>,
    asked: Mutex<Vec<Asked>>,
}

impl Net {
    fn new(answer: impl Fn(&Asked) -> Result<Reply, FetchError> + Send + Sync + 'static) -> Self {
        Self {
            answer: Mutex::new(Box::new(answer)),
            cn: Mutex::new(Ok(Vec::new())),
            asked: Mutex::default(),
        }
    }

    fn answer(&self, answer: impl Fn(&Asked) -> Result<Reply, FetchError> + Send + Sync + 'static) {
        *self.answer.lock() = Box::new(answer);
    }

    fn asked(&self) -> Vec<Asked> {
        std::mem::take(&mut *self.asked.lock())
    }
}

impl Transport for Net {
    fn cn(&self) -> Result<Vec<Zone>, FetchError> {
        self.asked.lock().push(Asked {
            url: "cn".to_string(),
            token: None,
            etag: None,
        });
        self.cn.lock().clone()
    }

    fn get(&self, url: &str, token: Option<&str>, etag: Option<&str>) -> Result<Reply, FetchError> {
        let asked = Asked {
            url: url.to_string(),
            token: token.map(str::to_string),
            etag: etag.map(str::to_string),
        };
        self.asked.lock().push(asked.clone());
        (self.answer.lock())(&asked)
    }
}

fn reply(status: u16, body: &str) -> Result<Reply, FetchError> {
    Ok(Reply {
        status,
        body: body.to_string(),
        ..Reply::default()
    })
}

fn rounds(starts: &[i64]) -> String {
    let items: Vec<String> = starts
        .iter()
        .map(|start| {
            let end = start + ROUND;
            format!(r#"{{"time":{start},"zone_name":["Pit"],"end_time":{end}}}"#)
        })
        .collect();
    format!("[{}]", items.join(","))
}

fn token_error(message: &str) -> String {
    format!(r#"{{"status":"error","message":"{message}"}}"#)
}

fn token() -> Entry {
    Entry::Token(TOKEN.to_string())
}

fn international() -> Fetcher {
    let mut fetcher = Fetcher::default();
    assert!(fetcher.follow(Server::International, 1));
    fetcher
}

#[test]
fn the_source_follows_the_language_unless_it_was_chosen() {
    use SourceChoice::{Auto, Cn, International};
    for (choice, language, server) in [
        (Auto, Simplified, Server::Cn),
        (Auto, Traditional, Server::International),
        (Auto, English, Server::International),
        (Cn, Traditional, Server::Cn),
        (International, Simplified, Server::International),
    ] {
        assert_eq!(Server::choose(choice, language), server);
    }
}

#[test]
fn an_empty_field_asks_the_public_copy_and_remembers_its_version() {
    let net = Net::new(|_| {
        Ok(Reply {
            status: 200,
            body: rounds(&[ROUND, 0]),
            etag: Some("\"v1\"".to_string()),
            retry_after: None,
        })
    });
    let mut fetcher = international();
    fetcher.fetch(&net, &Entry::Empty, 10);
    let feed = fetcher.feed().clone();
    assert_eq!(feed.origin, Some(Origin::Public));
    assert_eq!(feed.pick(10).current.unwrap().start, 0);
    assert_eq!(feed.pick(10).next.unwrap().start, ROUND);
    let asked = net.asked();
    assert_eq!(asked.len(), 1);
    assert_eq!(
        (asked[0].url.as_str(), &asked[0].token, &asked[0].etag),
        (PUBLIC_URL, &None, &None)
    );

    net.answer(|_| reply(304, ""));
    fetcher.fetch(&net, &Entry::Empty, 100);
    assert_eq!(net.asked()[0].etag.as_deref(), Some("\"v1\""));
    assert_eq!(fetcher.feed().zones, feed.zones);
    assert_eq!(fetcher.feed().updated_at, Some(100));
}

#[test]
fn the_token_travels_only_in_its_header_and_only_to_its_server() {
    let net = Net::new(|_| reply(200, &rounds(&[0, ROUND])));
    let mut fetcher = international();
    fetcher.fetch(&net, &token(), 10);
    assert_eq!(fetcher.feed().origin, Some(Origin::Token));
    let asked = net.asked();
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].url, D2TZ_URL);
    assert_eq!(asked[0].token.as_deref(), Some(TOKEN));

    let url = Entry::Url("https://example.test/tz".to_string());
    fetcher.fetch(&net, &url, 20);
    assert_eq!(fetcher.feed().origin, Some(Origin::Custom));
    let asked = net.asked();
    assert_eq!(asked[0].url, "https://example.test/tz");
    assert_eq!(asked[0].token, None);
}

#[test]
fn a_refused_token_falls_back_to_the_public_copy_for_half_an_hour() {
    for (status, message, problem) in [
        (401, "Token has expired", TokenProblem::Expired),
        (403, "token is required", TokenProblem::Required),
        (403, "invalid token", TokenProblem::Invalid),
        (200, "invalid token", TokenProblem::Invalid),
        (401, "", TokenProblem::Invalid),
    ] {
        let net = Net::new(move |asked| {
            if asked.token.is_some() {
                reply(status, &token_error(message))
            } else {
                reply(200, &rounds(&[0]))
            }
        });
        let mut fetcher = international();
        fetcher.fetch(&net, &token(), 10);
        let feed = fetcher.feed();
        assert_eq!(feed.origin, Some(Origin::Public), "{status} {message}");
        assert_eq!(feed.token_problem, Some(problem));
        assert!(feed.pick(10).current.is_some());
        // While a zone is known nothing else is shown in its place.
        assert_eq!(feed.notice(10), None);
        assert_eq!(feed.notice(ROUND), Some(problem));

        net.asked();
        fetcher.fetch(&net, &token(), 10 + 29 * 60);
        assert!(net.asked().iter().all(|asked| asked.token.is_none()));
        fetcher.fetch(&net, &token(), 10 + 31 * 60);
        assert_eq!(net.asked()[0].token.as_deref(), Some(TOKEN));
        // A new Token is tried at once.
        fetcher.fetch(&net, &token(), 10 + 32 * 60);
        assert!(net.asked().iter().all(|asked| asked.token.is_none()));
        assert!(fetcher.follow(Server::International, 2));
        assert!(fetcher.is_due(10 + 32 * 60));
        assert_eq!(fetcher.feed().token_problem, None);
        fetcher.fetch(&net, &token(), 10 + 32 * 60);
        assert_eq!(net.asked()[0].token.as_deref(), Some(TOKEN));
    }
}

#[test]
fn something_that_cannot_be_a_token_is_never_sent() {
    for entry in ["兩個字", "two words", "http://example.test/tz"] {
        let net = Net::new(|_| reply(200, &rounds(&[0])));
        let mut fetcher = international();
        fetcher.fetch(&net, &Entry::parse(entry), 10);
        assert_eq!(fetcher.feed().token_problem, Some(TokenProblem::Invalid));
        let asked = net.asked();
        assert_eq!(asked.len(), 1);
        assert_eq!(asked[0].url, PUBLIC_URL);
    }
}

#[test]
fn a_public_copy_that_is_no_longer_updated_asks_for_a_token() {
    let net = Net::new(|_| reply(200, &rounds(&[0])));
    let mut fetcher = international();
    fetcher.fetch(&net, &Entry::Empty, 100 * ROUND);
    assert_eq!(
        fetcher.feed().notice(100 * ROUND),
        Some(TokenProblem::Required)
    );
    // An address of the user's own is not something a Token would help with.
    let url = Entry::Url("https://example.test/tz".to_string());
    fetcher.fetch(&net, &url, 100 * ROUND);
    assert_eq!(fetcher.feed().notice(100 * ROUND), None);
}

type Fails = fn(&Asked) -> Result<Reply, FetchError>;

#[test]
fn failures_keep_the_zones_and_are_retried_every_minute() {
    let failures: [(Fails, FetchError); 5] = [
        (|_| Err(FetchError::Network), FetchError::Network),
        (|_| reply(500, "oops"), FetchError::Status(500)),
        (|_| reply(200, "<html>"), FetchError::Format),
        (
            |_| reply(200, r#"{"message":"Internal server error"}"#),
            FetchError::Format,
        ),
        (|_| reply(403, "<html>"), FetchError::Status(403)),
    ];
    for (failure, error) in failures {
        let net = Net::new(|_| reply(200, &rounds(&[0, ROUND])));
        let mut fetcher = international();
        fetcher.fetch(&net, &Entry::Empty, 10);
        net.answer(failure);
        fetcher.fetch(&net, &Entry::Empty, 100);
        assert_eq!(fetcher.feed().error, Some(error));
        assert_eq!(fetcher.feed().origin, Some(Origin::Public));
        assert!(fetcher.feed().pick(100).next.is_some());
        assert!(!fetcher.is_due(159) && fetcher.is_due(160));

        net.answer(|_| reply(200, &rounds(&[0, ROUND])));
        fetcher.fetch(&net, &Entry::Empty, 160);
        assert_eq!(fetcher.feed().error, None);
        assert_eq!(fetcher.feed().updated_at, Some(160));
    }
}

#[test]
fn an_empty_answer_does_not_wipe_out_the_running_round() {
    let net = Net::new(|_| reply(200, &rounds(&[0])));
    let mut fetcher = international();
    fetcher.fetch(&net, &Entry::Empty, 10);
    net.answer(|_| reply(200, "[]"));
    fetcher.fetch(&net, &Entry::Empty, 70);
    assert!(fetcher.feed().pick(70).current.is_some());
}

#[test]
fn a_busy_server_says_when_to_come_back() {
    let net = Net::new(|_| {
        Ok(Reply {
            status: 503,
            retry_after: Some(25),
            ..Reply::default()
        })
    });
    let url = Entry::Url("https://example.test/tz".to_string());
    let mut fetcher = international();
    fetcher.fetch(&net, &url, 100);
    assert_eq!(fetcher.feed().error, Some(FetchError::NotReady));
    assert!(!fetcher.is_due(124) && fetcher.is_due(125));
}

#[test]
fn another_server_never_shows_the_zones_of_the_first() {
    let net = Net::new(|_| Err(FetchError::Network));
    *net.cn.lock() = Ok(vec![Zone::cn(vec!["鲜血荒地".to_string()], 0, ROUND - 1)]);
    let mut fetcher = Fetcher::default();
    fetcher.follow(Server::Cn, 1);
    fetcher.fetch(&net, &Entry::Empty, 10);
    assert_eq!(fetcher.feed().origin, Some(Origin::Cn));
    assert!(fetcher.feed().pick(10).current.is_some());

    assert!(fetcher.follow(Server::International, 1));
    assert!(fetcher.is_due(11));
    assert_eq!(*fetcher.feed(), Feed::default());
    fetcher.fetch(&net, &Entry::Empty, 11);
    // The other server failing never brings the China zones back.
    assert_eq!(fetcher.feed().zones, []);
    assert_eq!(net.asked().last().unwrap().url, PUBLIC_URL);
}

/// Plays through some hours, second by second, and counts the requests.
fn play(hours: i64, answer: impl Fn(i64) -> Result<Reply, FetchError>) -> Vec<i64> {
    let net = Net::new(|_| Err(FetchError::Network));
    let mut fetcher = international();
    let mut asked = Vec::new();
    for now in 0..hours * 3600 {
        if fetcher.is_due(now) {
            let answer = answer(now);
            net.answer(move |_| answer.clone());
            fetcher.fetch(&net, &token(), now);
            asked.push(now);
        }
    }
    asked
}

#[test]
fn an_ordinary_day_needs_one_request_a_round() {
    // The following round is published half a minute after each change.
    let asked = play(24, |now| {
        let round = (now - 30).div_euclid(ROUND);
        reply(200, &rounds(&[(round + 1) * ROUND, round * ROUND]))
    });
    assert!(asked.len() <= 50, "{}", asked.len());
    for at in &asked[1..] {
        assert_eq!(at % ROUND, 60);
    }
}

#[test]
fn even_the_worst_days_stay_far_below_the_daily_limit() {
    let event = format!(
        r#"[{{"time":0,"zone_name":["Tristram"],"end_time":{}}}]"#,
        30 * 24 * 3600
    );
    let during_event = play(24, |_| reply(200, &event));
    assert!(during_event.len() < 160, "{}", during_event.len());

    let never_a_next = play(24, |now| reply(200, &rounds(&[now - now % ROUND])));
    assert!(never_a_next.len() < 500, "{}", never_a_next.len());

    let offline = play(24, |_| Err(FetchError::Network));
    assert!(offline.len() <= 1440, "{}", offline.len());
}

#[test]
fn the_test_button_asks_exactly_what_was_typed() {
    let net = Net::new(|asked| {
        if asked.token.is_some() {
            reply(401, &token_error("Token has expired"))
        } else {
            reply(200, &rounds(&[0]))
        }
    });
    let result = test_entry(&net, &token(), 10);
    assert_eq!(result.origin, Origin::Token);
    assert_eq!(result.token_problem, Some(TokenProblem::Expired));
    assert_eq!(net.asked().len(), 1);
    let result = test_entry(&net, &Entry::Empty, 10);
    assert!(result.current && result.token_problem.is_none() && result.error.is_none());
    assert!(!test_entry(&net, &Entry::Empty, 100 * ROUND).current);
    net.answer(|_| Err(FetchError::Network));
    let result = test_entry(&net, &Entry::parse("https://example.test"), 10);
    assert_eq!(result.error, Some(FetchError::Network));
}

/// Nothing that is logged or handed to the settings page can name the Token
/// or an address.
#[test]
fn no_message_contains_the_token() {
    let net = Net::new(|_| reply(401, &token_error("invalid token")));
    let mut fetcher = international();
    fetcher.fetch(&net, &token(), 10);
    let shown = format!("{:?} {:?}", fetcher.feed(), token());
    let tested = serde_json::to_string(&test_entry(&net, &token(), 10)).unwrap();
    for text in [shown, tested] {
        assert!(!text.contains(TOKEN) && !text.contains("http"), "{text}");
    }
}
