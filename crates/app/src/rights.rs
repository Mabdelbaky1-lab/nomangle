//! Who may do what with a file, as Windows writes it down: `D:AI(A;ID;FA;;;SY)(A;ID;0x1301bf;;;AU)`. Each pair of brackets is one entry.

/// Has everybody the same rights in both? `ID` says that an entry comes from the folder, and `AI` and `AR` how it came: that changes no right.
/// Everything else counts, the order and the `P` too: with a `P` the file does not follow its folder any more.
pub fn are_the_same(one: &str, other: &str) -> bool {
    one.starts_with("D:") && without_origin(one) == without_origin(other)
}

fn without_origin(list: &str) -> String {
    let (head, entries) = list.split_at(list.find('(').unwrap_or(list.len()));
    let mut out = head.replace("AI", "").replace("AR", "");
    let mut depth = 0;
    let mut rest = entries;
    while let Some(sign) = rest.chars().next() {
        let after = &rest[sign.len_utf8()..];
        out.push(sign);
        rest = after;
        match sign {
            '(' => depth += 1, // a condition inside an entry has brackets of its own
            ')' => depth -= 1,
            _ => {}
        }
        if sign == '(' && depth == 1 {
            // Kind; flags; rights; ...
            let mut fields = after.splitn(3, ';');
            if let (Some(kind), Some(flags), Some(behind)) =
                (fields.next(), fields.next(), fields.next())
            {
                out += kind;
                out.push(';');
                out += &without_id(flags);
                out.push(';');
                rest = behind;
            }
        }
    }
    out
}

/// The flags are words of two letters without a space between them.
fn without_id(flags: &str) -> String {
    let letters: Vec<char> = flags.chars().collect();
    let words = letters.chunks(2).filter(|word| *word != ['I', 'D']);
    words.flatten().collect()
}

#[cfg(test)]
mod tests {
    use super::are_the_same;

    const FROM_THE_FOLDER: &str =
        "D:AI(A;ID;FA;;;BA)(A;ID;FA;;;SY)(A;ID;0x1200a9;;;BU)(A;ID;0x1301bf;;;AU)";

    #[test]
    fn where_an_entry_comes_from_changes_no_right() {
        assert!(are_the_same(FROM_THE_FOLDER, FROM_THE_FOLDER));
        let own = "D:(A;;FA;;;BA)(A;;FA;;;SY)(A;;0x1200a9;;;BU)(A;;0x1301bf;;;AU)";
        assert!(are_the_same(FROM_THE_FOLDER, own));
        assert!(are_the_same("D:AR(A;OICIID;FA;;;BA)", "D:(A;OICI;FA;;;BA)"));
    }

    #[test]
    fn everything_else_does() {
        for other in [
            "D:AI(A;ID;FA;;;BA)(A;ID;FA;;;SY)(A;ID;0x1200a9;;;BU)", // somebody is missing
            "D:AI(A;ID;FA;;;BA)(A;ID;FA;;;SY)(A;ID;0x1200a9;;;BU)(A;ID;0x1200a9;;;AU)", // a smaller right
            "D:AI(A;ID;FA;;;SY)(A;ID;FA;;;BA)(A;ID;0x1200a9;;;BU)(A;ID;0x1301bf;;;AU)", // another order
            "D:PAI(A;ID;FA;;;BA)(A;ID;FA;;;SY)(A;ID;0x1200a9;;;BU)(A;ID;0x1301bf;;;AU)", // it does not follow its folder
            "D:AI(D;;FA;;;BG)(A;ID;FA;;;BA)(A;ID;FA;;;SY)(A;ID;0x1200a9;;;BU)(A;ID;0x1301bf;;;AU)",
            "D:NO_ACCESS_CONTROL", // everybody may do everything
            "D:",                  // nobody may do anything
            "",
        ] {
            assert!(!are_the_same(FROM_THE_FOLDER, other), "{other}");
            assert!(!are_the_same(other, FROM_THE_FOLDER), "{other}");
        }
    }

    #[test]
    fn what_cannot_be_read_is_never_the_same() {
        assert!(!are_the_same("", ""));
        assert!(!are_the_same("O:BAG:BA", "O:BAG:BA"));
    }

    #[test]
    fn a_name_or_a_condition_with_the_same_letters_stays() {
        let of = |condition: &str| format!("D:(XA;;FX;;;S-1-1-0;({condition}))(A;ID;FA;;;BA)");
        assert!(are_the_same(&of("@User.ID == 1"), &of("@User.ID == 1")));
        assert!(!are_the_same(&of("(A;ID;x)"), &of("(A;;x)")));
        assert!(!are_the_same("D:(A;;FA;;;ID)", "D:(A;;FA;;;)"));
    }
}
