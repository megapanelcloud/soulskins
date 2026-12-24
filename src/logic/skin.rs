//! Skin data: the signed `textures` property and references to where a skin comes from.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// The `textures` property of a game profile: what a client draws as the skin.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Texture {
    pub value: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signature: Option<String>,
}

/// The arm width of a skin from an image.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Variant {
    Classic,
    Slim,
}

impl Variant {
    pub fn name(self) -> &'static str {
        match self {
            Variant::Classic => "classic",
            Variant::Slim => "slim",
        }
    }
}

/// Where a skin comes from: a Minecraft account or an image on the web.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum SkinRef {
    Name {
        name: String,
    },
    Url {
        url: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        variant: Option<Variant>,
    },
}

impl SkinRef {
    pub fn name(name: &str) -> SkinRef {
        SkinRef::Name {
            name: name.to_owned(),
        }
    }

    /// The key under which the skin is cached; names ignore case.
    pub fn key(&self) -> String {
        match self {
            SkinRef::Name { name } => format!("name:{}", name.to_ascii_lowercase()),
            SkinRef::Url { url, variant } => {
                format!("url:{}:{url}", variant.map_or("auto", Variant::name))
            }
        }
    }

    /// The account name, or `None` for an image.
    pub fn account(&self) -> Option<&str> {
        match self {
            SkinRef::Name { name } => Some(name),
            SkinRef::Url { .. } => None,
        }
    }
}

fn property_list(properties: &str) -> Vec<Value> {
    match serde_json::from_str(properties) {
        Ok(Value::Array(list)) => list,
        _ => Vec::new(),
    }
}

fn is_textures(property: &Value) -> bool {
    property.get("name").and_then(Value::as_str) == Some("textures")
}

/// The skin in a profile's property array, as the server gives it.
pub fn textures_of(properties: &str) -> Option<Texture> {
    let list = property_list(properties);
    let property = list.iter().find(|p| is_textures(p))?;
    Some(Texture {
        value: property.get("value")?.as_str()?.to_owned(),
        signature: property
            .get("signature")
            .and_then(Value::as_str)
            .map(str::to_owned),
    })
}

/// The property array with its skin replaced (or removed); other properties stay.
pub fn with_textures(properties: &str, texture: Option<&Texture>) -> String {
    let mut list = property_list(properties);
    list.retain(|p| !is_textures(p));
    if let Some(texture) = texture {
        let mut property = json!({"name": "textures", "value": texture.value});
        if let (Some(map), Some(signature)) = (property.as_object_mut(), &texture.signature) {
            map.insert("signature".to_owned(), Value::String(signature.clone()));
        }
        list.push(property);
    }
    Value::Array(list).to_string()
}

/// The profile object the pre-login event takes; id and name stay the player's.
pub fn login_profile(properties: &str) -> String {
    format!("{{\"properties\":{properties}}}")
}

#[cfg(test)]
mod tests {
    use super::*;

    const OTHER: &str =
        r#"[{"name":"a","value":"b"},{"name":"textures","value":"old","signature":"s"}]"#;

    #[test]
    fn reads_the_skin_of_a_profile() {
        let skin = textures_of(OTHER).unwrap();
        assert_eq!(skin.value, "old");
        assert_eq!(skin.signature.as_deref(), Some("s"));
        assert_eq!(textures_of("[]"), None);
        assert_eq!(textures_of(""), None);
        assert_eq!(textures_of("{"), None);
    }

    #[test]
    fn replacing_the_skin_keeps_other_properties() {
        let new = Texture {
            value: "new".into(),
            signature: None,
        };
        let changed = with_textures(OTHER, Some(&new));
        assert_eq!(textures_of(&changed), Some(new));
        assert!(changed.contains(r#""name":"a""#));
        let removed = with_textures(&changed, None);
        assert_eq!(textures_of(&removed), None);
        assert!(removed.contains(r#""name":"a""#));
    }

    #[test]
    fn keys_ignore_the_case_of_names_but_not_of_urls() {
        assert_eq!(SkinRef::name("Notch").key(), SkinRef::name("notch").key());
        let url = |url: &str| {
            SkinRef::Url {
                url: url.into(),
                variant: None,
            }
            .key()
        };
        assert_ne!(url("https://a/X.png"), url("https://a/x.png"));
    }
}
