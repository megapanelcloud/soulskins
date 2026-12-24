//! Whether a message reports success or failure; it decides colour and sound.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Done,
    Failed,
    Plain,
}

pub fn of(key: &str) -> Tone {
    let Some(name) = key.strip_prefix("soulskins.") else {
        return Tone::Plain;
    };
    match name.split('.').next() {
        Some("error") => Tone::Failed,
        Some("set" | "cleared" | "updated") => Tone::Done,
        _ => Tone::Plain,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_tone_from_the_key() {
        assert_eq!(of("soulskins.set.image.other"), Tone::Done);
        assert_eq!(of("soulskins.cleared"), Tone::Done);
        assert_eq!(of("soulskins.error.busy"), Tone::Failed);
        assert_eq!(of("soulskins.working"), Tone::Plain);
        assert_eq!(of("soulskins.menu.own"), Tone::Plain);
        assert_eq!(of("other.error"), Tone::Plain);
    }
}
