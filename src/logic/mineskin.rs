//! `MineSkin`'s queue: the job request, its answers and the pause it asks for.

use std::time::Duration;

use serde_json::{Value, json};

use super::skin::{Texture, Variant};

#[derive(Debug, PartialEq, Eq)]
pub enum Job {
    Done(Texture),
    /// Still waiting; ask again with this id.
    Pending(String),
    /// The service refused it, with its error code.
    Failed(String),
}

/// The body of `POST /v2/queue`.
pub fn request(url: &str, variant: Option<Variant>, secret: bool) -> String {
    json!({
        "url": url,
        "variant": variant.map_or("unknown", Variant::name),
        "visibility": if secret { "unlisted" } else { "public" },
    })
    .to_string()
}

fn text<'a>(value: &'a Value, path: &str) -> Option<&'a str> {
    value.pointer(path).and_then(Value::as_str)
}

/// A job id goes into the status URL, so only its plain characters are accepted.
fn job_id(value: &Value) -> Option<String> {
    let id = text(value, "/job/id")?;
    let plain = id
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    (plain && !id.is_empty() && id.len() <= 64).then(|| id.to_owned())
}

/// Reads the answer of a queued job or of its status.
pub fn job(body: &str) -> Option<Job> {
    let answer: Value = serde_json::from_str(body).ok()?;
    if let Some(value) = text(&answer, "/skin/texture/data/value") {
        return Some(Job::Done(Texture {
            value: value.to_owned(),
            signature: text(&answer, "/skin/texture/data/signature").map(str::to_owned),
        }));
    }
    let failed = text(&answer, "/job/status") == Some("failed")
        || answer.get("success").and_then(Value::as_bool) == Some(false);
    if failed {
        return Some(Job::Failed(
            text(&answer, "/errors/0/code")
                .unwrap_or("job_failed")
                .to_owned(),
        ));
    }
    job_id(&answer).map(Job::Pending)
}

/// How long to wait before the next request (`rateLimit.next.relative`, milliseconds).
pub fn pause(body: &str) -> Option<Duration> {
    let answer: Value = serde_json::from_str(body).ok()?;
    let millis = answer.pointer("/rateLimit/next/relative")?.as_u64()?;
    Some(Duration::from_millis(millis))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_the_request() {
        let body = request("https://a/b.png", Some(Variant::Slim), true);
        assert!(body.contains(r#""variant":"slim""#));
        assert!(body.contains(r#""visibility":"unlisted""#));
        assert!(request("u", None, false).contains(r#""visibility":"public""#));
    }

    #[test]
    fn reads_the_job_states() {
        let done = r#"{"success":true,"skin":{"texture":{"data":{"value":"v","signature":"s"}}}}"#;
        assert!(matches!(job(done), Some(Job::Done(t)) if t.value == "v"));
        let waiting = r#"{"success":true,"job":{"id":"abc-1","status":"waiting"}}"#;
        assert_eq!(job(waiting), Some(Job::Pending("abc-1".into())));
        let failed = r#"{"success":false,"errors":[{"code":"invalid_image"}]}"#;
        assert_eq!(job(failed), Some(Job::Failed("invalid_image".into())));
        assert_eq!(job(r#"{"job":{"id":"../x","status":"waiting"}}"#), None);
        assert_eq!(
            pause(r#"{"rateLimit":{"next":{"relative":250}}}"#),
            Some(Duration::from_millis(250))
        );
        assert_eq!(pause("{}"), None);
    }
}
