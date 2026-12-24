//! Web requests with a deadline. They block: only login and background threads make them.

pub mod mineskin;
pub mod mojang;
#[cfg(test)]
pub mod stub;

use std::time::{Duration, Instant};

const USER_AGENT: &str = concat!("SoulSkins/", env!("CARGO_PKG_VERSION"));
/// No answer of the used services is near this size.
const MAX_BODY: u64 = 256 * 1024;

pub struct Reply {
    pub status: u16,
    /// The `Retry-After` header in seconds.
    pub retry_after: Option<Duration>,
    pub body: String,
}

pub struct Http {
    agent: ureq::Agent,
}

impl Http {
    pub fn new() -> Http {
        let config = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .max_redirects(0)
            .max_redirects_will_error(false)
            .user_agent(USER_AGENT)
            .build();
        Http {
            agent: config.into(),
        }
    }

    pub fn get(&self, url: &str, deadline: Instant, bearer: Option<&str>) -> Result<Reply, String> {
        let mut request = self.agent.get(url);
        if let Some(key) = bearer {
            request = request.header("Authorization", format!("Bearer {key}"));
        }
        let request = request
            .config()
            .timeout_global(Some(time_left(deadline)?))
            .build();
        reply(request.call())
    }

    pub fn post_json(
        &self,
        url: &str,
        body: &str,
        deadline: Instant,
        bearer: &str,
    ) -> Result<Reply, String> {
        let request = self
            .agent
            .post(url)
            .header("Content-Type", "application/json")
            .header("Authorization", format!("Bearer {bearer}"));
        let request = request
            .config()
            .timeout_global(Some(time_left(deadline)?))
            .build();
        reply(request.send(body))
    }
}

fn time_left(deadline: Instant) -> Result<Duration, String> {
    deadline
        .checked_duration_since(Instant::now())
        .filter(|left| !left.is_zero())
        .ok_or_else(|| "timed out".to_owned())
}

fn reply(response: Result<ureq::http::Response<ureq::Body>, ureq::Error>) -> Result<Reply, String> {
    let mut response = response.map_err(|e| e.to_string())?;
    let retry_after = response
        .headers()
        .get("retry-after")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse().ok())
        .map(Duration::from_secs);
    let status = response.status().as_u16();
    let body = response
        .body_mut()
        .with_config()
        .limit(MAX_BODY)
        .read_to_string()
        .map_err(|e| e.to_string())?;
    Ok(Reply {
        status,
        retry_after,
        body,
    })
}
