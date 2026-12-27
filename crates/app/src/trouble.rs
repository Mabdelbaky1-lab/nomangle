//! What the error numbers of Windows mean for a file of ours: is it worth another try, and which sentence does the person read?

use std::fmt;
use std::io;
use std::thread::sleep;
use std::time::{Duration, Instant};

use nomangle_flow::world::Trouble;

pub const FILE_NOT_FOUND: i32 = 2;
pub const PATH_NOT_FOUND: i32 = 3;
pub const ACCESS_DENIED: i32 = 5;
pub const SHARING_VIOLATION: i32 = 32;
pub const LOCK_VIOLATION: i32 = 33;
pub const USER_MAPPED_FILE: i32 = 1224;
pub const UNABLE_TO_REMOVE_REPLACED: i32 = 1175;
pub const UNABLE_TO_MOVE_REPLACEMENT: i32 = 1176;
/// The worst moment of a swap: the old CSV has its second name already, and the new one is not in its place yet.
pub const UNABLE_TO_MOVE_REPLACEMENT_2: i32 = 1177;
/// For the rare mistake that did not come from Windows. Its own words fit too: "An internal error occurred."
pub const INTERNAL_ERROR: i32 = 1359;

/// Why a swap was not even tried. No number of Windows says it, so it travels inside an `io::Error`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Loss {
    /// The CSV has rights of its own, and the new file would not get them.
    OwnRights,
    /// The file has a second name in another place, and that one would keep the old content.
    SecondName,
    /// We are a package, and Windows has put the new file where only this package sees it.
    Private,
}

impl fmt::Display for Loss {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Loss::OwnRights => "the new file would not get the permissions of the old one",
            Loss::SecondName => "the file has a second name",
            Loss::Private => "only this program would see the new file",
        })
    }
}

impl std::error::Error for Loss {}

impl From<Loss> for io::Error {
    fn from(loss: Loss) -> io::Error {
        io::Error::other(loss)
    }
}

pub fn loss_in(error: &io::Error) -> Option<Loss> {
    error.get_ref()?.downcast_ref().copied()
}

/// Another program has the file for a moment: a virus scanner, a backup, the preview of the Explorer.
pub fn is_held(number: i32) -> bool {
    matches!(
        number,
        SHARING_VIOLATION | LOCK_VIOLATION | USER_MAPPED_FILE
    )
}

/// The same for a new name, a swap or a deletion. There Windows says "access denied" too while somebody still holds the file.
pub fn is_in_the_way(number: i32) -> bool {
    is_held(number)
        || matches!(
            number,
            ACCESS_DENIED
                | UNABLE_TO_REMOVE_REPLACED
                | UNABLE_TO_MOVE_REPLACEMENT
                | UNABLE_TO_MOVE_REPLACEMENT_2
        )
}

/// Every step waits so long for other programs, and tries again so often.
const PATIENCE: Duration = Duration::from_secs(3);
const PAUSE: Duration = Duration::from_millis(100);

/// Does `step` again and again while its error is worth it.
pub fn patiently<T>(
    is_worth_it: fn(i32) -> bool,
    mut step: impl FnMut() -> io::Result<T>,
) -> io::Result<T> {
    let start = Instant::now();
    loop {
        match step() {
            Err(error)
                if error.raw_os_error().is_some_and(is_worth_it) && start.elapsed() < PATIENCE =>
            {
                sleep(PAUSE);
            }
            answer => return answer,
        }
    }
}

/// The first answer, from the number alone. "Gone" and "no right" have more than one reason, and only a look at the file tells which.
pub fn trouble_of(number: i32) -> Trouble {
    match number {
        FILE_NOT_FOUND | PATH_NOT_FOUND => Trouble::Gone,
        ACCESS_DENIED => Trouble::NoRight,
        19 => Trouble::ReadOnly, // the disk has a switch against writing
        SHARING_VIOLATION
        | LOCK_VIOLATION
        | USER_MAPPED_FILE
        | UNABLE_TO_REMOVE_REPLACED
        | UNABLE_TO_MOVE_REPLACEMENT
        | UNABLE_TO_MOVE_REPLACEMENT_2 => Trouble::InUse,
        39 | 112 | 1295 => Trouble::Full, // the last one: this person may not use more of the disk
        21 | 51 | 53 | 54 | 55 | 59 | 64 | 67 | 121 | 433 | 1167 | 1203 | 1222 | 1231 | 1232
        | 1236 => Trouble::Network,
        362 | 377 | 386 | 388..=398 | 404 | 426 => Trouble::Cloud,
        other => Trouble::Other(other),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_number_of_the_table_has_its_sentence() {
        for (numbers, trouble) in [
            (&[2, 3][..], Trouble::Gone),
            (&[5], Trouble::NoRight),
            (&[19], Trouble::ReadOnly),
            (&[32, 33, 1224, 1175, 1176, 1177], Trouble::InUse),
            (&[39, 112, 1295], Trouble::Full),
            (&[21, 53, 59, 64, 67, 121, 1231], Trouble::Network),
            (&[362, 377, 386, 388, 398, 404, 426], Trouble::Cloud),
        ] {
            for number in numbers {
                assert_eq!(trouble_of(*number), trouble, "{number}");
            }
        }
        // A virus scanner, and what nobody has thought of: Windows has the better words
        for number in [225, 226, 87, 399, 0] {
            assert_eq!(trouble_of(number), Trouble::Other(number));
        }
    }

    #[test]
    fn a_missing_file_and_a_full_disk_are_not_worth_a_second_try() {
        for number in [2, 3, 19, 39, 53, 64, 80, 87, 112, 183, 225] {
            assert!(!is_in_the_way(number), "{number}");
        }
        for number in [5, 32, 33, 1175, 1176, 1177, 1224] {
            assert!(is_in_the_way(number), "{number}");
        }
        assert!(!is_held(ACCESS_DENIED), "nobody waits for a right to read");
    }

    #[test]
    fn a_step_is_tried_again_while_somebody_is_in_the_way() {
        let tries = |answers: &[Result<i32, i32>]| {
            let mut left = answers.iter();
            let answer = patiently(is_in_the_way, || {
                let next = left.next().expect("one try too many");
                next.map_err(io::Error::from_raw_os_error)
            });
            (answer.map_err(|error| error.raw_os_error()), left.count())
        };
        assert_eq!(tries(&[Err(32), Err(5), Ok(7), Ok(8)]), (Ok(7), 1));
        assert_eq!(tries(&[Err(2), Ok(7)]), (Err(Some(2)), 1));
        let mut asked = 0;
        let own: io::Result<()> = patiently(is_in_the_way, || {
            asked += 1;
            Err(Loss::OwnRights.into())
        });
        assert_eq!(
            (loss_in(&own.unwrap_err()), asked),
            (Some(Loss::OwnRights), 1)
        );
    }

    #[test]
    fn a_loss_is_found_again() {
        for loss in [Loss::OwnRights, Loss::SecondName, Loss::Private] {
            assert_eq!(loss_in(&loss.into()), Some(loss));
        }
        assert_eq!(loss_in(&io::Error::from_raw_os_error(ACCESS_DENIED)), None);
        assert_eq!(loss_in(&io::Error::other("something else")), None);
    }
}
