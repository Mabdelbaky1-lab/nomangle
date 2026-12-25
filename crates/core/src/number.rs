//! `CORE.md`, chapter 4. The number functions. They have run against `4-numbers.json`

/// 15 digits, as Excel keeps them: (minus, digits without zeros at the end, power). 0.30000000000000004 -> (false, "3", -1)
fn fifteen(value: f64) -> (bool, String, i32) {
    let text = format!("{:.14e}", value.abs());
    let (digits, power) = text.split_once('e').unwrap();
    let digits = digits.replace('.', "");
    let digits = digits.trim_end_matches('0');
    if digits.is_empty() {
        (false, "0".into(), 0)
    } else {
        (value < 0.0, digits.into(), power.parse().unwrap())
    }
}

/// The digits before and behind the point
fn halves(digits: &str, power: i32) -> (String, String) {
    let at = power + 1;
    if at <= 0 {
        return ("0".into(), "0".repeat(-at as usize) + digits);
    }
    let at = at as usize;
    if digits.len() <= at {
        (
            digits.to_owned() + &"0".repeat(at - digits.len()),
            String::new(),
        )
    } else {
        (digits[..at].into(), digits[at..].into())
    }
}

fn joined(minus: bool, whole: &str, rest: &str) -> String {
    format!(
        "{}{}{}{}",
        if minus { "-" } else { "" },
        whole,
        if rest.is_empty() { "" } else { "." },
        rest
    )
}

/// At least `decimals` digits behind the point, and never fewer than the number has. 13.5, 2 -> 13.50. 13.456, 2 -> 13.456
pub fn number_text(value: f64, decimals: usize) -> String {
    let (minus, digits, power) = fifteen(value);
    let (whole, mut rest) = halves(&digits, power);
    if digits == "0" {
        rest.clear();
    }
    while rest.len() < decimals {
        rest.push('0');
    }
    joined(minus, &whole, &rest)
}

/// As Excel shows it: half goes away from zero, counted in the 15 digits. 1.005, 2 -> 1.01, and format!("{:.2}") says 1.00
pub fn rounded(value: f64, decimals: usize) -> String {
    let (minus, digits, power) = fifteen(value);
    let (whole, rest) = halves(&digits, power);
    let up = rest.as_bytes().get(decimals).is_some_and(|d| *d >= b'5');
    let mut all: Vec<u8> = whole
        .bytes()
        .chain(rest.bytes().chain(std::iter::repeat(b'0')).take(decimals))
        .collect();
    if up {
        let mut at = all.len();
        loop {
            if at == 0 {
                all.insert(0, b'1');
                break;
            }
            at -= 1;
            if all[at] == b'9' {
                all[at] = b'0'
            } else {
                all[at] += 1;
                break;
            }
        }
    }
    let minus = minus && all.iter().any(|d| *d != b'0'); // never -0.00
    let all = String::from_utf8(all).unwrap();
    let point = all.len() - decimals;
    joined(minus, &all[..point], &all[point..])
}

/// (value, count of decimals), or None when the text would not come back exactly
pub fn as_number(text: &str) -> Option<(f64, usize)> {
    let plain = text.strip_prefix('-').unwrap_or(text);
    let (whole, rest) = plain
        .split_once('.')
        .map_or((plain, None), |(a, b)| (a, Some(b)));
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if !digits(whole)
        || whole.len() > 11
        || whole.len() > 1 && whole.starts_with('0')
        || rest.is_some_and(|r| !digits(r) || r.len() > 15)
    {
        return None;
    }
    let rest = rest.unwrap_or("");
    let all = format!("{whole}{rest}");
    let all = all.trim_start_matches('0');
    if all.len() > 15 || all.is_empty() && text.starts_with('-') {
        return None;
    }
    let value: f64 = text.parse().ok()?;
    (format!("{:.*}", rest.len(), value) == text).then_some((value, rest.len()))
}
