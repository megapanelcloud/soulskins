//! Mojang's answers: the UUID of a name and the profile of a UUID.

use serde_json::Value;

use super::skin::Texture;

/// The URL of a lookup, with `{name}` or `{uuid}` filled in.
pub fn url(template: &str, key: &str, value: &str) -> String {
    template.replace(key, value)
}

/// The account UUID of a name answer: 32 hex digits, nothing else goes into the next URL.
pub fn uuid(body: &str) -> Option<String> {
    let id = serde_json::from_str::<Value>(body).ok()?;
    let id = id.get("id")?.as_str()?.replace('-', "");
    (id.len() == 32 && id.chars().all(|c| c.is_ascii_hexdigit())).then_some(id)
}

/// The signed skin of a profile answer.
pub fn texture(body: &str) -> Option<Texture> {
    let profile = serde_json::from_str::<Value>(body).ok()?;
    let properties = profile.get("properties")?.to_string();
    super::skin::textures_of(&properties)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_both_answers() {
        let id = "0123456789abcdef0123456789abcdef";
        assert_eq!(
            uuid(&format!(r#"{{"id":"{id}","name":"x"}}"#)).as_deref(),
            Some(id)
        );
        assert_eq!(uuid(r#"{"id":"../../x"}"#), None);
        assert_eq!(uuid("<html>"), None);
        let profile =
            r#"{"id":"x","properties":[{"name":"textures","value":"v","signature":"s"}]}"#;
        assert_eq!(texture(profile).unwrap().value, "v");
        assert_eq!(texture(r#"{"errorMessage":"no"}"#), None);
        assert_eq!(url("a/{name}", "{name}", "bob"), "a/bob");
    }
}
