//! Who a player may see. Skins and names of hidden players must not reach that player.

/// The entries whose player is none of the hidden ones, in their order.
pub fn seen<T>(entries: Vec<T>, id: impl Fn(&T) -> u128, hidden: &[u128]) -> Vec<T> {
    entries
        .into_iter()
        .filter(|entry| !hidden.contains(&id(entry)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leaves_out_only_the_hidden_and_keeps_the_order() {
        assert_eq!(seen(vec![3, 1, 2], |id| *id, &[1]), [3, 2]);
        assert_eq!(seen(vec![3, 1, 2], |id| *id, &[]), [3, 1, 2]);
        assert!(seen(vec![1], |id| *id, &[1, 2]).is_empty());
    }
}
