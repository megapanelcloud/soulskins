//! Where things are in the `/skins` menu: skins inside a frame, buttons in the bottom row.

pub const ROWS: u32 = 6;
pub const SIZE: u32 = ROWS * 9;
const COLUMNS: usize = 7;
pub const PER_PAGE: usize = COLUMNS * 4;
/// The viewer's own skin, in the middle of the top row.
pub const OWN: u32 = 4;
/// The notice of an empty menu.
pub const EMPTY: u32 = 22;
pub const PREVIOUS: u32 = 45;
pub const RESET: u32 = 47;
pub const CLOSE: u32 = 49;
pub const NEXT: u32 = 53;

/// The slot of a page's entry.
pub fn slot_of(index: usize) -> Option<u32> {
    if index >= PER_PAGE {
        return None;
    }
    u32::try_from((index / COLUMNS + 1) * 9 + index % COLUMNS + 1).ok()
}

/// Which entry of a page a slot holds.
pub fn index_of(slot: u32) -> Option<usize> {
    (0..PER_PAGE).find(|&index| slot_of(index) == Some(slot))
}

/// An empty menu still has its one page.
pub fn pages(entries: usize) -> usize {
    entries.div_ceil(PER_PAGE).max(1)
}

/// Whether a slot belongs to the frame around the skins.
pub fn is_frame(slot: u32) -> bool {
    let inner = (9..SIZE - 9).contains(&slot) && (1..8).contains(&(slot % 9));
    slot < SIZE && !inner
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entries_fill_the_inside_of_the_frame() {
        assert_eq!(slot_of(0), Some(10));
        assert_eq!(slot_of(6), Some(16));
        assert_eq!(slot_of(7), Some(19));
        assert_eq!(slot_of(PER_PAGE - 1), Some(43));
        assert_eq!(slot_of(PER_PAGE), None);
        for slot in 0..SIZE {
            assert_eq!(index_of(slot).is_none(), is_frame(slot), "slot {slot}");
        }
    }

    #[test]
    fn pages_count_from_one() {
        assert_eq!(pages(0), 1);
        assert_eq!(pages(PER_PAGE), 1);
        assert_eq!(pages(PER_PAGE + 1), 2);
    }
}
