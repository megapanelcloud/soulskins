//! Which skin a player gets, as `SkinsRestorer` decides it: the chosen one, else the account's
//! own login skin, else the skin of the account with the player's name, else a default.

use super::input::valid_name;
use super::skin::SkinRef;

/// The settings the decision needs.
#[derive(Debug, Default)]
pub struct Rules {
    /// Skins for players without one; empty when default skins are off.
    pub defaults: Vec<SkinRef>,
    pub default_for_premium: bool,
    /// Replace the skin a player logs in with (online mode, proxies).
    pub always_apply: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Plan {
    /// Leave the profile the player logs in with.
    Keep,
    /// The skin the player or the server picked.
    Use(SkinRef),
    /// The skin of the account with this name, else the fallback.
    Own {
        name: String,
        fallback: Option<SkinRef>,
    },
    /// Nothing to apply.
    Nothing,
}

impl Plan {
    /// The skin of the plan that is named or addressed by the settings or a choice.
    pub fn picked(&self) -> Option<&SkinRef> {
        match self {
            Plan::Use(skin) => Some(skin),
            Plan::Own { fallback, .. } => fallback.as_ref(),
            Plan::Keep | Plan::Nothing => None,
        }
    }
}

/// The default skin of a player: always the same one for the same `seed`.
fn pick(defaults: &[SkinRef], seed: u128) -> Option<SkinRef> {
    let length = u128::try_from(defaults.len()).ok().filter(|l| *l > 0)?;
    let index = usize::try_from((seed ^ (seed >> 64)) % length).ok()?;
    defaults.get(index).cloned()
}

/// `seed` is the player's UUID; `has_skin` whether it logs in with one already.
pub fn plan(
    chosen: Option<SkinRef>,
    name: &str,
    seed: u128,
    has_skin: bool,
    rules: &Rules,
) -> Plan {
    if let Some(chosen) = chosen {
        return Plan::Use(chosen);
    }
    if has_skin && !rules.always_apply {
        return Plan::Keep;
    }
    let default = pick(&rules.defaults, seed);
    if rules.default_for_premium
        && let Some(default) = default
    {
        return Plan::Use(default);
    }
    if valid_name(name) {
        return Plan::Own {
            name: name.to_owned(),
            fallback: default,
        };
    }
    default.map_or(Plan::Nothing, Plan::Use)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules() -> Rules {
        Rules {
            defaults: vec![SkinRef::name("a"), SkinRef::name("b")],
            default_for_premium: false,
            always_apply: false,
        }
    }

    #[test]
    fn a_chosen_skin_wins() {
        let chosen = SkinRef::name("x");
        assert_eq!(
            plan(Some(chosen.clone()), "n", 0, true, &rules()),
            Plan::Use(chosen)
        );
    }

    #[test]
    fn a_login_skin_is_kept_unless_told_otherwise() {
        assert_eq!(plan(None, "n", 0, true, &rules()), Plan::Keep);
        let mut rules = rules();
        rules.always_apply = true;
        assert!(matches!(plan(None, "n", 0, true, &rules), Plan::Own { .. }));
    }

    #[test]
    fn the_own_name_falls_back_to_a_stable_default() {
        let expected = Plan::Own {
            name: "n".into(),
            fallback: Some(SkinRef::name("b")),
        };
        assert_eq!(plan(None, "n", 1, false, &rules()), expected);
        assert_eq!(plan(None, "n", 1, false, &rules()), expected);
        let none = plan(None, "n", 1, false, &Rules::default());
        assert_eq!(
            none,
            Plan::Own {
                name: "n".into(),
                fallback: None
            }
        );
    }

    #[test]
    fn premium_default_and_odd_names_use_the_default() {
        let mut premium = rules();
        premium.default_for_premium = true;
        assert_eq!(
            plan(None, "n", 0, false, &premium),
            Plan::Use(SkinRef::name("a"))
        );
        assert_eq!(
            plan(None, ".bedrock", 0, false, &rules()),
            Plan::Use(SkinRef::name("a"))
        );
        assert_eq!(
            plan(None, ".bedrock", 0, false, &Rules::default()),
            Plan::Nothing
        );
    }
}
