//! Where the window stands on the screen. All numbers are those of the whole desktop, from left to right in both languages.

use super::layout::Area;

/// Who has chosen the place.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Chosen {
    /// Nobody yet: the middle of the screen.
    Nobody,
    /// The program, for the notice after a save: the lower corner beside the table.
    Corner,
    /// The person. It stays there, also when the window gets another size.
    Person,
}

/// How far the window stands from the edges of the screen in the corner, in points.
pub const GAP: i32 = 16;

pub fn in_the_middle(size: (i32, i32), work: Area) -> (i32, i32) {
    let at = (
        work.x + (work.w - size.0) / 2,
        work.y + (work.h - size.1) / 2,
    );
    inside(at, size, work)
}

/// On the right in English, on the left in Arabic: there the table of the person usually has its empty columns.
pub fn in_the_corner(
    size: (i32, i32),
    work: Area,
    from_right_to_left: bool,
    gap: i32,
) -> (i32, i32) {
    let x = if from_right_to_left {
        work.x + gap
    } else {
        work.end() - gap - size.0
    };
    inside((x, work.bottom() - gap - size.1), size, work)
}

/// The window has got another size where the person has put it. The upper corner where reading begins stays, as far as the screen allows it.
pub fn after_a_change(
    old: Area,
    size: (i32, i32),
    work: Area,
    from_right_to_left: bool,
) -> (i32, i32) {
    let x = if from_right_to_left {
        old.end() - size.0
    } else {
        old.x
    };
    inside((x, old.y), size, work)
}

/// Moved as little as possible, until everything can be seen. When the screen is too small, the upper left corner can: there is the X or the name of the file.
pub fn inside(at: (i32, i32), size: (i32, i32), work: Area) -> (i32, i32) {
    let one = |at: i32, size: i32, from: i32, to: i32| at.min(to - size).max(from);
    (
        one(at.0, size.0, work.x, work.end()),
        one(at.1, size.1, work.y, work.bottom()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Area = Area {
        x: 0,
        y: 0,
        w: 1920,
        h: 1040,
    };
    const SECOND: Area = Area {
        x: -1280,
        y: 200,
        w: 1280,
        h: 984,
    };

    #[test]
    fn the_notice_stands_in_the_lower_corner_beside_the_table() {
        assert_eq!(in_the_corner((660, 322), SCREEN, false, GAP), (1244, 702));
        assert_eq!(in_the_corner((660, 322), SCREEN, true, GAP), (16, 702));
        assert_eq!(in_the_corner((660, 322), SECOND, false, GAP), (-676, 846));
    }

    #[test]
    fn a_window_of_another_size_stays_where_the_person_has_put_it() {
        let old = Area::new(300, 100, 660, 322);
        assert_eq!(after_a_change(old, (470, 383), SCREEN, false), (300, 100));
        assert_eq!(after_a_change(old, (470, 383), SCREEN, true), (490, 100)); // the same distance to the right
        let low = Area::new(1500, 900, 400, 100);
        assert_eq!(after_a_change(low, (760, 474), SCREEN, false), (1160, 566)); // moved until it can be seen
    }

    #[test]
    fn a_window_larger_than_the_screen_shows_its_upper_corner() {
        assert_eq!(in_the_middle((1520, 1200), SECOND), (-1280, 200));
        assert_eq!(in_the_middle((560, 331), SCREEN), (680, 354));
    }
}
