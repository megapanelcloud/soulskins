//! What players type: account names, image URLs and the restrictions on both.

use super::skin::{SkinRef, Variant};

const MAX_URL: usize = 2048;

#[derive(Debug, PartialEq, Eq)]
pub enum InputError {
    Name,
    Url,
}

/// Whether Minecraft accounts can be called like this.
pub fn valid_name(name: &str) -> bool {
    (1..=16).contains(&name.len()) && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Scheme and host (with port) of a web URL, both lowercase.
fn origin(url: &str) -> Option<(String, String)> {
    let (scheme, rest) = url.split_once("://")?;
    let scheme = scheme.to_ascii_lowercase();
    if scheme != "http" && scheme != "https" {
        return None;
    }
    let host = rest.split(['/', '?', '#']).next()?;
    // A user part (`https://allowed@other`) would hide the real host.
    if host.is_empty() || host.contains(['@', '\\']) {
        return None;
    }
    Some((scheme, host.to_ascii_lowercase()))
}

fn looks_like_url(input: &str) -> bool {
    let lower = input.to_ascii_lowercase();
    lower.starts_with("http://") || lower.starts_with("https://")
}

fn url_ref(url: &str, variant: Option<Variant>) -> Result<SkinRef, InputError> {
    let clean = url.len() <= MAX_URL && !url.chars().any(|c| c.is_whitespace() || c.is_control());
    if !clean || origin(url).is_none() {
        return Err(InputError::Url);
    }
    Ok(SkinRef::Url {
        url: url.to_owned(),
        variant,
    })
}

/// A skin argument: an account name or an image URL.
pub fn parse(input: &str) -> Result<SkinRef, InputError> {
    if looks_like_url(input) {
        url_ref(input, None)
    } else if valid_name(input) {
        Ok(SkinRef::name(input))
    } else {
        Err(InputError::Name)
    }
}

/// The argument of `/skin url`: `<url> [classic|slim]`.
pub fn parse_url(rest: &str) -> Result<SkinRef, InputError> {
    let mut words = rest.split_whitespace();
    let url = words.next().ok_or(InputError::Url)?;
    let variant = match words.next().map(str::to_ascii_lowercase).as_deref() {
        None => None,
        Some("classic" | "steve") => Some(Variant::Classic),
        Some("slim" | "alex") => Some(Variant::Slim),
        Some(_) => return Err(InputError::Url),
    };
    if words.next().is_some() || !looks_like_url(url) {
        return Err(InputError::Url);
    }
    url_ref(url, variant)
}

/// Whether the URL is on one of the allowed sites (same scheme and host).
pub fn url_allowed(url: &str, allowed: &[String]) -> bool {
    origin(url).is_some_and(|o| allowed.iter().any(|a| origin(a).as_ref() == Some(&o)))
}

/// Whether the name is in the list of disabled skins.
pub fn name_disabled(name: &str, disabled: &[String]) -> bool {
    disabled.iter().any(|d| d.eq_ignore_ascii_case(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_urls_are_told_apart() {
        assert_eq!(parse("jeb_"), Ok(SkinRef::name("jeb_")));
        assert_eq!(parse("no spaces"), Err(InputError::Name));
        assert_eq!(parse("a_name_that_is_too_long"), Err(InputError::Name));
        assert_eq!(parse(""), Err(InputError::Name));
        assert!(matches!(
            parse("HTTPS://a.example/s.png"),
            Ok(SkinRef::Url { .. })
        ));
        assert_eq!(parse("ftp://a.example/s.png"), Err(InputError::Name));
        assert_eq!(parse("https://"), Err(InputError::Url));
        assert_eq!(parse("https://a.example/s\u{7}.png"), Err(InputError::Url));
    }

    #[test]
    fn the_url_command_takes_a_variant() {
        let slim = parse_url("https://a.example/s.png slim").unwrap();
        assert_eq!(slim.key(), "url:slim:https://a.example/s.png");
        assert!(parse_url("https://a.example/s.png ALEX").is_ok());
        assert_eq!(
            parse_url("https://a.example/s.png wide"),
            Err(InputError::Url)
        );
        assert_eq!(parse_url("Notch"), Err(InputError::Url));
        assert_eq!(
            parse_url("https://a.example/s.png slim x"),
            Err(InputError::Url)
        );
    }

    #[test]
    fn allowed_sites_compare_the_whole_host() {
        let allowed = vec!["https://i.imgur.com".to_owned()];
        assert!(url_allowed("https://I.IMGUR.com/a.png", &allowed));
        assert!(!url_allowed(
            "https://i.imgur.com.evil.example/a.png",
            &allowed
        ));
        assert!(!url_allowed(
            "https://i.imgur.com@evil.example/a.png",
            &allowed
        ));
        assert!(!url_allowed("http://i.imgur.com/a.png", &allowed));
    }

    #[test]
    fn disabled_names_ignore_case() {
        let disabled = vec!["steve".to_owned()];
        assert!(name_disabled("Steve", &disabled));
        assert!(!name_disabled("Stevens", &disabled));
    }
}
