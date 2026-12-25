//! The 15 digits that Excel keeps of a number, and what it shows of them. Chapter 4 of `docs/core.md`.

/// The value is `digits` with the point `decimals` places from the right: 13.5 is 135 and 1. No zeros at the end.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) struct Fifteen {
    minus: bool,
    digits: u64,
    decimals: i32,
}

impl Fifteen {
    /// 0.30000000000000004 becomes 0.3. An exact half goes to the even digit here, as in C and Python.
    pub(crate) fn of(value: f64) -> Fifteen {
        let text = format!("{:.14e}", value.abs());
        let (digits, power) = text.split_once('e').unwrap_or((&text, "0"));
        let mut digits: u64 = digits.replace('.', "").parse().unwrap_or(0);
        let mut decimals = 14 - power.parse().unwrap_or(0);
        if digits == 0 {
            return Fifteen {
                minus: false,
                digits,
                decimals: 0,
            };
        }
        while digits.is_multiple_of(10) {
            digits /= 10;
            decimals -= 1;
        }
        Fifteen {
            minus: value < 0.0,
            digits,
            decimals,
        }
    }

    pub(crate) fn places(self) -> usize {
        usize::try_from(self.decimals).unwrap_or(0)
    }

    /// Such a number has a tail that nobody typed, like 1/3.
    pub(crate) fn is_full(self) -> bool {
        self.digits >= 100_000_000_000_000
    }

    /// 0.05 is 5 %.
    pub(crate) fn times_100(self) -> Fifteen {
        Fifteen {
            decimals: if self.digits == 0 {
                0
            } else {
                self.decimals - 2
            },
            ..self
        }
    }

    /// At least `places` digits behind the point, and never fewer than the number has.
    pub(crate) fn text(self, places: usize) -> String {
        let places = places.max(self.places());
        let zeros = usize::try_from(places as i64 - i64::from(self.decimals)).unwrap_or(0);
        self.joined(self.digits.to_string() + &"0".repeat(zeros), places)
    }

    /// As Excel shows it: half goes away from zero.
    pub(crate) fn rounded(self, places: usize) -> String {
        if self.places() <= places {
            return self.text(places);
        }
        let digits = u32::try_from(self.places() - places)
            .ok()
            .and_then(|cut| 10_u64.checked_pow(cut))
            .map_or(0, |unit| {
                self.digits / unit + u64::from(self.digits % unit >= unit / 2)
            });
        self.joined(digits.to_string(), places)
    }

    fn joined(self, digits: String, places: usize) -> String {
        let minus = if self.minus && digits != "0" { "-" } else { "" };
        let digits = format!("{digits:0>width$}", width = places + 1);
        let (whole, rest) = digits.split_at(digits.len() - places);
        let point = if rest.is_empty() { "" } else { "." };
        format!("{minus}{whole}{point}{rest}")
    }
}

/// At least `decimals` digits behind the point, and never fewer than the number has: 13.5 with 2 is 13.50, 13.456 stays.
pub fn number_text(value: f64, decimals: usize) -> String {
    Fifteen::of(value).text(decimals)
}

/// As Excel shows it: half goes away from zero, counted in the 15 digits. 1.005 with 2 is 1.01, where `{:.2}` says 1.00.
pub fn rounded(value: f64, decimals: usize) -> String {
    Fifteen::of(value).rounded(decimals)
}

/// The value and its count of decimals, or `None` when Excel would not give this text back exactly.
pub fn as_number(text: &str) -> Option<(f64, usize)> {
    let plain = text.strip_prefix('-').unwrap_or(text);
    let (whole, rest) = match plain.split_once('.') {
        Some((_, "")) => return None,
        Some((whole, rest)) => (whole, rest),
        None => (plain, ""),
    };
    let is_digits = |part: &str| part.bytes().all(|byte| byte.is_ascii_digit());
    let is_whole =
        whole == "0" || !whole.is_empty() && !whole.starts_with('0') && whole.len() <= 11;
    if !is_whole || !is_digits(whole) || !is_digits(rest) || rest.len() > 15 {
        return None;
    }
    let mut digits = whole
        .bytes()
        .chain(rest.bytes())
        .skip_while(|digit| *digit == b'0');
    let is_minus_zero = text.starts_with('-') && digits.clone().next().is_none();
    if is_minus_zero || digits.nth(15).is_some() {
        return None;
    }
    let value: f64 = text.parse().ok()?;
    (format!("{:.*}", rest.len(), value) == text).then_some((value, rest.len()))
}
