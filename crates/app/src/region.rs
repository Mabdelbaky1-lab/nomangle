//! What this Windows says about its person: the language, the signs in numbers and days, the old alphabet, the clock.

use nomangle_core::DayOrder;

/// `dd/MM/yyyy`: the day stands first, and `/` stands between the parts. Some languages put words or signs for direction around them.
pub fn days_as_in(pattern: &str) -> (DayOrder, char) {
    let mut is_word = false;
    let mut parts = String::new(); // d, M and y in their order
    let mut sign = None;
    for letter in pattern.chars() {
        match letter {
            '\'' => is_word = !is_word,
            _ if is_word => {}
            'd' | 'M' | 'y' if !parts.ends_with(letter) => parts.push(letter),
            'd' | 'M' | 'y' => {}
            ' ' | '\u{200e}' | '\u{200f}' | '\u{a0}' => {}
            _ if parts.is_empty() || letter.is_alphabetic() => {}
            _ => sign = sign.or(Some(letter)),
        }
    }
    let order = match parts.chars().next() {
        Some('y') => DayOrder::YearMonth,
        Some('M') => DayOrder::MonthDay,
        _ => DayOrder::DayMonth,
    };
    (order, sign.unwrap_or('/'))
}

#[cfg(windows)]
pub use of_windows::{language, moment, now, region, system_alphabet};

#[cfg(windows)]
mod of_windows {
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    use nomangle_core::{Alphabet, OLD_ALPHABETS, Region};
    use nomangle_flow::world::{Lang, Moment};
    use windows::Win32::Foundation::{FILETIME, SYSTEMTIME};
    use windows::Win32::Globalization::*;
    use windows::core::{BOOL, PCWSTR, PWSTR};

    use super::days_as_in;

    // The crate has these two in parts that we do not use for anything else. The first argument of the second: null, the zone of this PC
    windows::core::link!("kernel32.dll" "system" fn FileTimeToSystemTime(time: *const FILETIME, parts: *mut SYSTEMTIME) -> BOOL);
    windows::core::link!("kernel32.dll" "system" fn SystemTimeToTzSpecificLocalTimeEx(zone: *const u8, world: *const SYSTEMTIME, here: *mut SYSTEMTIME) -> BOOL);

    /// Arabic for every Arabic, else English.
    pub fn language() -> Lang {
        let first = languages();
        if first == "ar" || first.starts_with("ar-") {
            Lang::Ar
        } else {
            Lang::En
        }
    }

    /// The first language of the list in the settings of this person: `ar-SA`.
    fn languages() -> String {
        let (mut count, mut size) = (0, 0);
        let mut letters: Vec<u16> = Vec::new();
        // SAFETY: the first call has no room and only asks for the size, the second one has as much as it says
        unsafe {
            let asked = GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut count, None, &mut size);
            letters.resize(size as usize, 0);
            let room = Some(PWSTR(letters.as_mut_ptr()));
            let answer = asked.and_then(|()| {
                GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut count, room, &mut size)
            });
            if answer.is_err() {
                return String::new();
            }
        }
        text_up_to_the_zero(&letters)
    }

    /// As Excel asks for it: with what the person has changed in the settings.
    pub fn region() -> Region {
        let sign = |kind, else_this| setting(kind).chars().next().unwrap_or(else_this);
        let (order, between) = days_as_in(&setting(LOCALE_SSHORTDATE));
        Region {
            decimal: sign(LOCALE_SDECIMAL, '.'),
            list: sign(LOCALE_SLIST, ','),
            order,
            sign: between,
            letters: alphabet_of_old_programs(),
        }
    }

    fn setting(kind: u32) -> String {
        let mut letters = [0_u16; 80]; // Windows has at most 80 for each of these
        // SAFETY: Windows gets the length of the room, and null means: the region of this person
        unsafe { GetLocaleInfoEx(PCWSTR::null(), kind, Some(&mut letters)) };
        text_up_to_the_zero(&letters)
    }

    fn text_up_to_the_zero(letters: &[u16]) -> String {
        let text = letters.split(|letter| *letter == 0).next();
        String::from_utf16_lossy(text.unwrap_or_default())
    }

    fn alphabet_of_old_programs() -> Alphabet {
        // SAFETY: takes nothing
        match unsafe { GetACP() } {
            65001 => Alphabet::Utf8,
            number => Alphabet::Windows(u16::try_from(number).unwrap_or(1252)),
        }
    }

    /// `None`: an alphabet that this program cannot read, as in Japan. Then the person chooses without a proposal.
    pub fn system_alphabet() -> Option<Alphabet> {
        let alphabet = alphabet_of_old_programs();
        let is_known = match alphabet {
            Alphabet::Windows(number) => OLD_ALPHABETS.contains(&number),
            _ => true,
        };
        is_known.then_some(alphabet)
    }

    pub fn now() -> Moment {
        const FROM_1601_TO_1970: Duration = Duration::from_secs(11_644_473_600);
        let time = SystemTime::now().duration_since(UNIX_EPOCH);
        let time = time.unwrap_or_default() + FROM_1601_TO_1970;
        moment(u64::try_from(time.as_nanos() / 100).unwrap_or(u64::MAX))
    }

    /// The time of a file, as the clock on the wall of this person showed it: with summer time only when there was summer time.
    pub fn moment(file_time: u64) -> Moment {
        let time = FILETIME {
            dwLowDateTime: file_time as u32,
            dwHighDateTime: (file_time >> 32) as u32,
        };
        let (mut world, mut here) = (SYSTEMTIME::default(), SYSTEMTIME::default());
        // SAFETY: each call reads one of these and fills the next one
        let answers = unsafe {
            let first = FileTimeToSystemTime(&time, &mut world);
            (
                first,
                SystemTimeToTzSpecificLocalTimeEx(std::ptr::null(), &world, &mut here),
            )
        };
        let time = if answers.1.as_bool() { here } else { world };
        let small = |number: u16| u8::try_from(number).unwrap_or_default();
        Moment {
            year: time.wYear,
            month: small(time.wMonth),
            day: small(time.wDay),
            hour: small(time.wHour),
            minute: small(time.wMinute),
            second: small(time.wSecond),
        }
    }

    #[cfg(test)]
    mod tests {
        use std::process::Command;

        use super::*;

        fn powershell(line: &str) -> String {
            let call = Command::new("powershell")
                .args(["-NoProfile", "-NonInteractive", "-Command", line])
                .output();
            String::from_utf8_lossy(&call.unwrap().stdout)
                .trim()
                .to_owned()
        }

        #[test]
        fn times_are_those_of_the_clock_on_the_wall() {
            // One in winter and one in summer, so one of them has another hour than the zone has today, where there is summer time
            for time in [134_114_460_005_000_000, 133_960_000_390_000_000] {
                let day = "[DateTime]::FromFileTime(TIME).ToString('yyyy-MM-ddTHH:mm:ss', [Globalization.CultureInfo]::InvariantCulture)";
                let said = powershell(&day.replace("TIME", &time.to_string()));
                assert_eq!(moment(time).to_string(), said);
            }
        }

        #[test]
        fn now_is_now() {
            let said = powershell(
                "(Get-Date).ToString('yyyy-MM-ddTHH:mm:ss', [Globalization.CultureInfo]::InvariantCulture)",
            );
            let (said, now): (Moment, Moment) = (said.parse().unwrap(), now());
            assert_eq!(said.day_number(), now.day_number());
            assert!(now >= said, "{now} is before {said}");
        }

        #[test]
        fn the_signs_are_those_of_the_settings() {
            let culture = "$c = [Globalization.CultureInfo]::CurrentCulture; ";
            let ask = |what: &str| powershell(&format!("{culture}{what}"));
            let region = region();
            assert_eq!(
                ask("$c.NumberFormat.NumberDecimalSeparator"),
                region.decimal.to_string()
            );
            assert_eq!(ask("$c.TextInfo.ListSeparator"), region.list.to_string());
            assert_eq!(
                ask("$c.DateTimeFormat.DateSeparator"),
                region.sign.to_string()
            );
            let alphabet = match ask("[Text.Encoding]::Default.CodePage").parse().unwrap() {
                65001 => Alphabet::Utf8,
                number => Alphabet::Windows(number),
            };
            assert_eq!(region.letters, alphabet);
            let speaks_arabic = ask("(Get-UICulture).Name").starts_with("ar");
            assert_eq!(language() == Lang::Ar, speaks_arabic);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_order_of_a_day_is_read_from_the_pattern_of_windows() {
        use DayOrder::*;
        for (pattern, order, sign) in [
            ("M/d/yyyy", MonthDay, '/'),
            ("dd/MM/yyyy", DayMonth, '/'),
            ("dd/MM/yy", DayMonth, '/'),
            ("dd\u{200f}/MM\u{200f}/yyyy", DayMonth, '/'),
            ("dd.MM.yyyy", DayMonth, '.'),
            ("d. M. yyyy", DayMonth, '.'),
            ("yyyy-MM-dd", YearMonth, '-'),
            ("yyyy. MM. dd.", YearMonth, '.'),
            ("yyyy年M月d日", YearMonth, '/'),
            ("d.M.yyyy 'г.'", DayMonth, '.'),
            ("'M' d-M-yyyy", DayMonth, '-'),
            ("d/M-yyyy", DayMonth, '/'),
            ("(dd.MM.yyyy)", DayMonth, '.'), // everybody can type a pattern of his own
            ("", DayMonth, '/'),
        ] {
            assert_eq!(days_as_in(pattern), (order, sign), "{pattern}");
        }
    }
}
