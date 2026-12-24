//! Tab completion of skin names.

use std::collections::HashSet;

const LIMIT: usize = 20;

/// The names that start with what was typed, ignoring case, each once and in their order.
pub fn matching(names: impl IntoIterator<Item = String>, typed: &str) -> Vec<String> {
    let typed = typed.to_ascii_lowercase();
    let mut seen = HashSet::new();
    names
        .into_iter()
        .filter(|name| {
            let lower = name.to_ascii_lowercase();
            lower.starts_with(&typed) && seen.insert(lower)
        })
        .take(LIMIT)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_order_and_drops_repeats() {
        let names = || ["Notch", "jeb_", "notch", "Nora"].map(str::to_owned);
        assert_eq!(matching(names(), "no"), ["Notch", "Nora"]);
        assert_eq!(matching(names(), "J"), ["jeb_"]);
        assert_eq!(matching(names(), "").len(), 3);
        assert!(matching(names(), "x").is_empty());
    }
}
