//! Skins from image URLs, signed by `MineSkin`. `MineSkin` downloads the image; the plugin never
//! does.

use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use super::{Http, Reply};
use crate::logic::gate::cap_pause;
use crate::logic::mineskin::{self, Job};
use crate::logic::skin::{Texture, Variant};
use crate::workers::Stop;

/// Longest time one image may take from the request to the signed skin.
const TOTAL: Duration = Duration::from_secs(60);
/// Longest time of a single request, which is also how long a shutdown may wait for one.
const REQUEST: Duration = Duration::from_secs(10);
/// A pause longer than this is told to the player instead of waited for.
const LONGEST_WAIT: Duration = Duration::from_secs(20);

#[derive(Debug)]
pub enum SignError {
    Limited(Duration),
    /// The image was refused, with `MineSkin`'s error code.
    Rejected(String),
    Unavailable(String),
}

pub struct MineSkin {
    url: String,
    api_key: String,
    secret: bool,
    poll: Duration,
    next_request: Mutex<Instant>,
}

impl MineSkin {
    pub fn new(url: &str, api_key: &str, secret: bool) -> MineSkin {
        MineSkin {
            url: url.trim_end_matches('/').to_owned(),
            api_key: api_key.to_owned(),
            secret,
            poll: Duration::from_secs(2),
            next_request: Mutex::new(Instant::now()),
        }
    }

    /// `MineSkin` asks plugins for an API key; without one the feature is off.
    pub fn enabled(&self) -> bool {
        !self.api_key.is_empty()
    }

    /// Blocks for up to a minute; for the plugin's image threads.
    pub fn generate(
        &self,
        http: &Http,
        image: &str,
        variant: Option<Variant>,
        stop: &Stop,
    ) -> Result<Texture, SignError> {
        let stopped = || SignError::Unavailable("the server is shutting down".to_owned());
        let next = *self
            .next_request
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let wait = next.saturating_duration_since(Instant::now());
        if wait > LONGEST_WAIT {
            return Err(SignError::Limited(wait));
        }
        if !stop.sleep(wait) {
            return Err(stopped());
        }
        let deadline = Instant::now() + TOTAL;
        let request = || deadline.min(Instant::now() + REQUEST);
        let body = mineskin::request(image, variant, self.secret);
        let url = format!("{}/v2/queue", self.url);
        let reply = http.post_json(&url, &body, request(), &self.api_key);
        let mut job = self.read(reply)?;
        loop {
            let id = match job {
                Job::Done(texture) => return Ok(texture),
                Job::Failed(code) => return Err(SignError::Rejected(code)),
                Job::Pending(id) => id,
            };
            if Instant::now() + self.poll >= deadline {
                return Err(SignError::Unavailable("the job took too long".to_owned()));
            }
            if !stop.sleep(self.poll) {
                return Err(stopped());
            }
            let url = format!("{}/v2/queue/{id}", self.url);
            job = self.read(http.get(&url, request(), Some(&self.api_key)))?;
        }
    }

    fn read(&self, reply: Result<Reply, String>) -> Result<Job, SignError> {
        let reply = reply.map_err(SignError::Unavailable)?;
        let pause = mineskin::pause(&reply.body)
            .or(reply.retry_after)
            .map(cap_pause);
        if let Some(pause) = pause {
            *self
                .next_request
                .lock()
                .unwrap_or_else(PoisonError::into_inner) = Instant::now() + pause;
        }
        match reply.status {
            429 => Err(SignError::Limited(pause.unwrap_or(Duration::from_secs(30)))),
            401 | 403 => Err(SignError::Unavailable(
                "MineSkin refused the API key".to_owned(),
            )),
            // Its error answers also say `success: false`; that is not the image's fault.
            status @ 500.. => Err(SignError::Unavailable(format!("HTTP {status}"))),
            status => mineskin::job(&reply.body)
                .ok_or_else(|| SignError::Unavailable(format!("HTTP {status}"))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::web::stub;

    fn client(base: &str) -> MineSkin {
        let mut mineskin = MineSkin::new(base, "key", true);
        mineskin.poll = Duration::from_millis(20);
        mineskin
    }

    #[test]
    fn queues_and_polls_until_the_skin_is_signed() {
        let base = stub::serve(|request| {
            assert!(request.contains("authorization: Bearer key"));
            Some(if request.starts_with("POST /v2/queue ") {
                (
                    "202 Accepted",
                    r#"{"job":{"id":"j1","status":"waiting"}}"#.into(),
                )
            } else {
                (
                    "200 OK",
                    r#"{"skin":{"texture":{"data":{"value":"v","signature":"s"}}}}"#.into(),
                )
            })
        });
        let skin = client(&base)
            .generate(&Http::new(), "https://a/b.png", None, &Stop::default())
            .unwrap();
        assert_eq!(skin.value, "v");
    }

    #[test]
    fn reports_refusals_and_long_pauses() {
        let base = stub::serve(|_| {
            let body = r#"{"success":false,"errors":[{"code":"invalid_image"}],
                "rateLimit":{"next":{"relative":60000}}}"#;
            Some(("400 Bad Request", body.into()))
        });
        let mineskin = client(&base);
        let http = Http::new();
        let stop = Stop::default();
        let first = mineskin.generate(&http, "https://a/b.png", None, &stop);
        assert!(matches!(first, Err(SignError::Rejected(code)) if code == "invalid_image"));
        let second = mineskin.generate(&http, "https://a/b.png", None, &stop);
        assert!(matches!(second, Err(SignError::Limited(_))));
    }

    #[test]
    fn a_server_error_is_not_a_bad_image() {
        let base = stub::serve(|_| Some(("503 Unavailable", r#"{"success":false}"#.into())));
        let skin = client(&base).generate(&Http::new(), "https://a/b.png", None, &Stop::default());
        assert!(matches!(skin, Err(SignError::Unavailable(_))));
    }

    #[test]
    fn is_off_without_a_key() {
        assert!(!MineSkin::new("http://x", "", false).enabled());
    }
}
