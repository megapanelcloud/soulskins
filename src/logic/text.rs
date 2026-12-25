//! Text rules: the configured menu title and placeholders of other plugins.

/// The title `config.toml` of earlier versions was written with.
const SHIPPED_TITLE: &str = "Choose a skin";

/// The title the server's owner wrote; `None` when the translated one is meant.
pub fn custom_title(title: &str) -> Option<&str> {
    (!title.is_empty() && title != SHIPPED_TITLE).then_some(title)
}

/// Makes a value of another plugin harmless inside `MiniMessage`.
fn escape(text: &str) -> String {
    text.replace('\\', "\\\\").replace('<', "\\<")
}

/// The longest value another plugin's placeholder puts into a text, in characters.
const MAX_FOREIGN: usize = 256;

/// Replaces the placeholders `%<namespace>_<params>%` of other plugins one by one. `resolve`
/// gets each as written and answers `None` for one nobody knows, which stays. A value is shown
/// as written: it never becomes a tag, however a player words it.
pub fn foreign(markup: &str, resolve: impl Fn(&str) -> Option<String>) -> String {
    let mut out = String::with_capacity(markup.len());
    let mut rest = markup;
    while let Some((before, after)) = rest.split_once('%') {
        out.push_str(before);
        // A percent sign that opens no placeholder, as in `50% <gray>of %a_b%`.
        let token = after.split_once('%').filter(|(token, _)| {
            let namespace = token
                .split_once('_')
                .map_or(*token, |(namespace, _)| namespace);
            !namespace.is_empty()
                && namespace
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-.".contains(&b))
        });
        let Some((token, tail)) = token else {
            out.push('%');
            rest = after;
            continue;
        };
        let written = format!("%{token}%");
        match resolve(&written) {
            Some(value) => {
                let value: String = value.chars().take(MAX_FOREIGN).collect();
                out.push_str(&escape(&value));
            }
            None => out.push_str(&written),
        }
        rest = tail;
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_title_of_their_own_replaces_the_translated_one() {
        assert_eq!(custom_title(""), None);
        assert_eq!(custom_title("Choose a skin"), None);
        assert_eq!(custom_title("<gold>Skins"), Some("<gold>Skins"));
    }

    #[test]
    fn a_value_of_another_plugin_never_becomes_a_tag() {
        let resolve = |written: &str| match written {
            "%x_nick%" => Some("<click:run_command:'/op me'>Alex\\".to_owned()),
            "%x_long%" => Some("a".repeat(1000)),
            "%server%" => Some("3".to_owned()),
            _ => None,
        };
        assert_eq!(
            foreign("<gold>%x_nick%</gold>", resolve),
            "<gold>\\<click:run_command:'/op me'>Alex\\\\</gold>"
        );
        assert_eq!(foreign("%x_long%", resolve).len(), MAX_FOREIGN);
        assert_eq!(
            foreign("50% <red>off</red> %y_none% %server%", resolve),
            "50% <red>off</red> %y_none% 3"
        );
    }
}
