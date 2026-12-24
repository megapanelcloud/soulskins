//! The skin of a Minecraft account by its name.

use std::time::{Duration, Instant};

use super::{Http, Reply};
use crate::logic::mojang;
use crate::logic::skin::Texture;
use crate::workers::Stop;

/// How long to pause when Mojang gives no `Retry-After`.
const LIMIT_PAUSE: Duration = Duration::from_secs(60);

#[derive(Debug)]
pub enum LookupError {
    RateLimited(Duration),
    Unavailable(String),
}

pub struct Endpoints {
    /// With `{name}`.
    pub name_url: String,
    /// With `{uuid}`.
    pub profile_url: String,
}

/// The body of a found account, `None` for one that does not exist.
fn found(reply: Reply) -> Result<Option<String>, LookupError> {
    match reply.status {
        200 => Ok(Some(reply.body)),
        204 | 404 => Ok(None),
        429 => Err(LookupError::RateLimited(
            reply.retry_after.unwrap_or(LIMIT_PAUSE),
        )),
        status => Err(LookupError::Unavailable(format!("HTTP {status}"))),
    }
}

/// `name` must be a valid account name; `None` when there is no such account. No further request
/// follows once the server is stopping.
pub fn skin(
    http: &Http,
    endpoints: &Endpoints,
    name: &str,
    deadline: Instant,
    stop: &Stop,
) -> Result<Option<Texture>, LookupError> {
    let get = |url: String| {
        http.get(&url, deadline, None)
            .map_err(LookupError::Unavailable)
            .and_then(found)
    };
    let unreadable = || LookupError::Unavailable("unreadable answer".to_owned());
    let Some(body) = get(mojang::url(&endpoints.name_url, "{name}", name))? else {
        return Ok(None);
    };
    let uuid = mojang::uuid(&body).ok_or_else(unreadable)?;
    if stop.is_set() {
        return Err(LookupError::Unavailable(
            "the server is shutting down".to_owned(),
        ));
    }
    let Some(body) = get(mojang::url(&endpoints.profile_url, "{uuid}", &uuid))? else {
        return Ok(None);
    };
    mojang::texture(&body).map(Some).ok_or_else(unreadable)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::web::stub;

    const ID: &str = "0123456789abcdef0123456789abcdef";

    fn endpoints(base: &str) -> Endpoints {
        Endpoints {
            name_url: format!("{base}/name/{{name}}"),
            profile_url: format!("{base}/profile/{{uuid}}"),
        }
    }

    fn lookup(base: &str, name: &str, wait: Duration) -> Result<Option<Texture>, LookupError> {
        let deadline = Instant::now() + wait;
        let stop = Stop::default();
        skin(&Http::new(), &endpoints(base), name, deadline, &stop)
    }

    #[test]
    fn follows_the_name_to_the_skin() {
        let base = stub::serve(|request| {
            let path = request.split(' ').nth(1).unwrap_or_default();
            Some(match path {
                "/name/bob" => ("200 OK", format!(r#"{{"id":"{ID}"}}"#)),
                "/name/busy" => ("429 Too Many Requests", String::new()),
                "/name/broken" => ("500 Error", String::new()),
                p if p == format!("/profile/{ID}") => (
                    "200 OK",
                    r#"{"properties":[{"name":"textures","value":"v","signature":"s"}]}"#.into(),
                ),
                _ => ("404 Not Found", String::new()),
            })
        });
        let wait = Duration::from_secs(5);
        assert_eq!(lookup(&base, "bob", wait).unwrap().unwrap().value, "v");
        assert!(lookup(&base, "nobody", wait).unwrap().is_none());
        assert!(matches!(
            lookup(&base, "busy", wait),
            Err(LookupError::RateLimited(_))
        ));
        assert!(matches!(
            lookup(&base, "broken", wait),
            Err(LookupError::Unavailable(_))
        ));
    }

    #[test]
    fn gives_up_at_the_deadline() {
        let base = stub::serve(|_| None);
        let start = Instant::now();
        let answer = lookup(&base, "bob", Duration::from_millis(300));
        assert!(matches!(answer, Err(LookupError::Unavailable(_))));
        assert!(start.elapsed() < Duration::from_secs(3));
    }
}
