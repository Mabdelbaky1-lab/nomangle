//! Texts in the XML of a workbook. Chapters 5 and 6 of `docs/core.md`.

/// The text for the XML, outside of an attribute. A sign that XML does not allow becomes `_x000D_` with its number,
/// and a text that looks like that already gets `_x005F` in front, or Excel would show another one.
pub fn xml_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for (place, sign) in text.char_indices() {
        match sign {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '_' if would_be_read(&text[place..]) => out.push_str("_x005F_"),
            _ if is_forbidden(sign) => out.push_str(&format!("_x{:04X}_", u32::from(sign))),
            _ => out.push(sign),
        }
    }
    out
}

/// XML has no way to write these. CR is allowed, but every reader makes a LF of it.
pub(crate) fn is_forbidden(sign: char) -> bool {
    matches!(sign, '\0'..='\u{8}' | '\u{b}'..='\u{1f}' | '\u{fffe}' | '\u{ffff}')
}

/// `_x0041_` at the beginning. Its last sign can also be the first one of a sign that is written as a number.
fn would_be_read(text: &str) -> bool {
    number_of(text)
        .is_some_and(|(_, behind)| behind.starts_with(|sign| sign == '_' || is_forbidden(sign)))
}

/// `_x000D_` becomes its sign, `_x005F_x000D_` the text `_x000D_`. Half a letter without its other half is U+FFFD.
pub fn plain_text(text: &str) -> String {
    if !text.contains("_x") {
        return text.to_owned();
    }
    let mut units = Vec::with_capacity(text.len());
    let mut rest = text;
    while let Some(sign) = rest.chars().next() {
        let number =
            number_of(rest).and_then(|(unit, behind)| Some((unit, behind.strip_prefix('_')?)));
        match number {
            Some((unit, behind)) => {
                units.push(unit);
                rest = behind;
            }
            None => {
                units.extend_from_slice(sign.encode_utf16(&mut [0; 2]));
                rest = &rest[sign.len_utf8()..];
            }
        }
    }
    String::from_utf16_lossy(&units)
}

/// The number in `_x000D` at the beginning, and what stands behind it.
fn number_of(text: &str) -> Option<(u16, &str)> {
    let (digits, behind) = text.strip_prefix("_x")?.split_at_checked(4)?;
    let is_number = digits.bytes().all(|digit| digit.is_ascii_hexdigit());
    Some((
        u16::from_str_radix(digits, 16).ok().filter(|_| is_number)?,
        behind,
    ))
}
