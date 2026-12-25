//! One line for all changes of a column: how many, up or down, and the step or the words that they have in common.

use std::cmp::Reverse;
use std::collections::HashMap;
use std::mem::discriminant;

use crate::*;

/// From so many cells on it says something that they have a step or words in common.
const MANY: usize = 10;
/// So many different changes are named one by one.
const FEW_KINDS: usize = 3;
const EXAMPLES: usize = 3;
/// A percentage is taken from the highest numbers: 0.99 and 1.09 fit to 10 % and to 9.6 %, 1250 and 1375 only to one of them.
const HIGHEST: usize = 5;

/// The value of a text and its count of decimals.
type Number = (f64, usize);

/// `cells`: every change of this column, in the order of the sheet.
pub(super) fn sum_of(column: Col, cells: &[&(Named, Change)]) -> ColumnSummary {
    let pairs: Vec<(&str, &str)> = cells
        .iter()
        .map(|(_, change)| (change.old.as_str(), change.new.as_str()))
        .collect();
    let numbers: Vec<[Number; 2]> = pairs
        .iter()
        .filter_map(|(old, new)| Some([as_number(old)?, as_number(new)?]))
        .collect();
    let examples = cells.iter().take(EXAMPLES);
    ColumnSummary {
        column,
        count: pairs.len(),
        look: reasons(cells),
        filled: pairs.iter().filter(|(old, _)| old.is_empty()).count(),
        emptied: pairs.iter().filter(|(_, new)| new.is_empty()).count(),
        up: numbers.iter().filter(|[old, new]| new.0 > old.0).count(),
        down: numbers.iter().filter(|[old, new]| new.0 < old.0).count(),
        step: common_step(&numbers),
        same: few_kinds(&pairs),
        part: common_words(&pairs).filter(|_| numbers.is_empty()),
        examples: examples.map(|cell| (*cell).clone()).collect(),
    }
}

/// How many cells have which reason, in the order in which they come. The factor is the highest one.
fn reasons(cells: &[&(Named, Change)]) -> Vec<(LookAt, usize)> {
    let mut counts: Vec<(LookAt, usize)> = Vec::new();
    for reason in cells.iter().flat_map(|(_, change)| &change.look) {
        let mut known = counts.iter_mut();
        match known.find(|(known, _)| discriminant(known) == discriminant(reason)) {
            Some((known, count)) => {
                *known = higher(*known, *reason);
                *count += 1;
            }
            None => counts.push((*reason, 1)),
        }
    }
    counts
}

fn higher(one: LookAt, other: LookAt) -> LookAt {
    match (one, other) {
        (LookAt::High(one), LookAt::High(other)) => LookAt::High(one.max(other)),
        (LookAt::Low(one), LookAt::Low(other)) => LookAt::Low(one.max(other)),
        _ => one,
    }
}

/// More than half of the numbers went up or down by the same percentage, or by the same amount.
fn common_step(numbers: &[[Number; 2]]) -> Option<Step> {
    if numbers.len() < MANY {
        return None;
    }
    let cells = |step: &Step| match step {
        Step::Percent(_, cells) | Step::Amount(_, cells) => *cells,
    };
    let steps = percentages(numbers).into_iter().chain(amount(numbers));
    // of two that fit equally often the first one is said: 10 % rather than 1.35
    let best = steps.rev().max_by_key(cells)?;
    (cells(&best) * 2 > numbers.len()).then_some(best)
}

fn percentages(numbers: &[[Number; 2]]) -> Vec<Step> {
    let mut highest: Vec<_> = numbers.iter().filter(|[old, _]| old.0 != 0.0).collect();
    highest.sort_by(|[one, _], [other, _]| other.0.abs().total_cmp(&one.0.abs()));
    let mut percents: Vec<String> = Vec::new();
    for [old, new] in highest.into_iter().take(HIGHEST) {
        let percent = rounded((new.0 / old.0 - 1.0) * 100.0, 2);
        if !percents.contains(&percent) {
            percents.push(percent);
        }
    }
    let shown: Vec<String> = numbers
        .iter()
        .map(|[_, new]| rounded(new.0, new.1))
        .collect();
    let step = |percent: String| {
        let percent: f64 = percent.parse().ok()?;
        let fits = |([old, new], shown): &(&[Number; 2], &String)| {
            rounded(old.0 * (1.0 + percent / 100.0), new.1) == **shown
        };
        let cells = numbers.iter().zip(&shown).filter(fits).count();
        Some(Step::Percent(number_text(percent, 0), cells))
    };
    percents.into_iter().filter_map(step).collect()
}

/// The most frequent difference.
fn amount(numbers: &[[Number; 2]]) -> Option<Step> {
    let mut counts: HashMap<String, usize> = HashMap::new();
    for [old, new] in numbers {
        let amount: f64 = rounded(new.0 - old.0, old.1.max(new.1)).parse().ok()?;
        *counts.entry(number_text(amount, 0)).or_default() += 1;
    }
    let (amount, cells) = most(counts)?;
    Some(Step::Amount(amount, cells))
}

/// The column has only one, two or three different changes: open became sent, 212 times.
fn few_kinds(pairs: &[(&str, &str)]) -> Vec<(String, String, usize)> {
    if pairs.len() < MANY {
        return Vec::new();
    }
    let mut counts: HashMap<(&str, &str), usize> = HashMap::new();
    for pair in pairs {
        *counts.entry(*pair).or_default() += 1;
        if counts.len() > FEW_KINDS {
            return Vec::new();
        }
    }
    let mut kinds: Vec<_> = counts.into_iter().collect();
    kinds.sort_by_key(|(pair, count)| (Reverse(*count), *pair));
    let kinds = kinds.into_iter();
    kinds
        .map(|((old, new), count)| (old.to_owned(), new.to_owned(), count))
        .collect()
}

/// Find and replace: the same words became others in more than half of the texts.
fn common_words(pairs: &[(&str, &str)]) -> Option<(String, String, usize)> {
    if pairs.len() < MANY {
        return None;
    }
    let mut counts: HashMap<(&str, &str), usize> = HashMap::new();
    for (old, new) in pairs {
        *counts.entry(other_words(old, new)).or_default() += 1;
    }
    let ((old, new), count) = most(counts)?;
    (count * 2 > pairs.len() && !old.is_empty()).then(|| (old.to_owned(), new.to_owned(), count))
}

/// Of two that are equally frequent none has more than half, so nobody hears of them.
fn most<T>(counts: HashMap<T, usize>) -> Option<(T, usize)> {
    counts.into_iter().max_by_key(|(_, count)| *count)
}

/// Both texts without the words that they have in common in front and at the end.
fn other_words<'a>(old: &'a str, new: &'a str) -> (&'a str, &'a str) {
    let front = common(old.chars(), new.chars());
    let (old_front, old_rest) = old.split_at_checked(front).unwrap_or(("", old));
    let new_rest = new.get(front..).unwrap_or(new);
    let back = common(old_rest.chars().rev(), new_rest.chars().rev());
    let old_back = old_rest.get(old_rest.len() - back..).unwrap_or("");
    // whole words, not letters: Riyadh became Jeddah, not Riya became Jedda
    let front = old_front.trim_end_matches(char::is_alphanumeric).len();
    let back = old_back.trim_start_matches(char::is_alphanumeric).len();
    let inner = |text: &'a str| text.get(front..text.len() - back).unwrap_or(text);
    (inner(old), inner(new))
}

/// How many bytes are the same before the first difference.
fn common(one: impl Iterator<Item = char>, other: impl Iterator<Item = char>) -> usize {
    let same = one.zip(other).take_while(|(one, other)| one == other);
    same.map(|(sign, _)| sign.len_utf8()).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cell(old: &str, new: &str, look: &[LookAt]) -> (Named, Change) {
        let change = Change {
            row: 0,
            old_row: 0,
            column: Col::Old(2),
            old: old.into(),
            new: new.into(),
            how: Source::New,
            look: look.into(),
        };
        (Named::default(), change)
    }

    fn sum_of_all(cells: &[(Named, Change)]) -> ColumnSummary {
        sum_of(Col::Old(2), &cells.iter().collect::<Vec<_>>())
    }

    fn sum(pairs: &[(&str, &str)]) -> ColumnSummary {
        let cells = pairs.iter().map(|(old, new)| cell(old, new, &[]));
        sum_of_all(&cells.collect::<Vec<_>>())
    }

    /// `10 % 6`: six numbers went up by ten percent.
    fn step(groups: &[&[(&str, &str)]]) -> String {
        match sum(&groups.concat()).step {
            Some(Step::Percent(value, cells)) => format!("{value} % {cells}"),
            Some(Step::Amount(value, cells)) => format!("{value} {cells}"),
            None => String::new(),
        }
    }

    fn same(groups: &[&[(&str, &str)]]) -> Vec<String> {
        let same = sum(&groups.concat()).same.into_iter();
        same.map(|(old, new, cells)| format!("{old} > {new} {cells}"))
            .collect()
    }

    fn words(groups: &[&[(&str, &str)]]) -> String {
        let part = sum(&groups.concat()).part;
        part.map_or(String::new(), |(old, new, cells)| {
            format!("{old} > {new} {cells}")
        })
    }

    #[test]
    fn a_column_is_counted() {
        let sum = sum(&[
            ("5", "6"),
            ("5", "4"),
            ("", "7"),
            ("", "open"),
            ("7", ""),
            ("open", "sent"),
            ("-1", "-2"),
            ("3", "3.0"),
        ]);
        assert_eq!((sum.column, sum.count), (Col::Old(2), 8));
        assert_eq!((sum.up, sum.down, sum.filled, sum.emptied), (1, 2, 2, 1));
        let examples = sum.examples.iter().map(|(_, change)| change.new.as_str());
        assert_eq!(examples.collect::<Vec<_>>(), ["6", "4", "7"]);
    }

    #[test]
    fn a_reason_is_said_once_with_the_highest_factor() {
        let cells = [
            cell("1", "20", &[LookAt::High(20), LookAt::Hidden]),
            cell("1", "50", &[LookAt::High(50)]),
            cell("90", "3", &[LookAt::Low(30), LookAt::Hidden]),
            cell("90", "1", &[LookAt::Low(90)]),
            cell("90", "2", &[LookAt::Low(45), LookAt::High(12)]),
        ];
        let look = sum_of_all(&cells).look;
        assert_eq!(
            look,
            [
                (LookAt::High(50), 3),
                (LookAt::Hidden, 2),
                (LookAt::Low(90), 3)
            ]
        );
    }

    #[test]
    fn more_than_half_of_the_numbers_have_the_step() {
        let ten = ("100", "110");
        let others = [
            ("70", "3"),
            ("71", "9"),
            ("72", "1"),
            ("73", "8"),
            ("74", "2"),
        ];
        assert_eq!(step(&[&[ten; 10]]), "10 % 10");
        assert_eq!(step(&[&[ten; 9]]), "", "nine cells say nothing");
        assert_eq!(step(&[&[ten; 6], &others]), "10 % 6");
        assert_eq!(step(&[&[ten; 5], &others]), "", "half of them");
        assert_eq!(
            step(&[&[ten; 10], &[("open", "sent"); 10]]),
            "10 % 10",
            "a word has no step"
        );
    }

    #[test]
    fn a_percentage_comes_from_the_highest_numbers() {
        // 0.99 and 1.09 alone would say 10.1 %
        assert_eq!(
            step(&[&[("0.99", "1.09"); 9], &[("1250.00", "1375.00")]]),
            "10 % 10"
        );
        assert_eq!(
            step(&[&[("0.99", "1.09"); 9], &[("-1250.00", "-1375.00")]]),
            "10 % 10"
        );
        assert_eq!(step(&[&[("3.00", "2.98"); 10]]), "-0.67 % 10");
        assert_eq!(
            step(&[&[("3", "3.30"); 10]]),
            "10 % 10",
            "it counts what stands there now"
        );
        // only the five highest ones are tried
        let wrong = [
            ("900", "1"),
            ("800", "2"),
            ("700", "3"),
            ("600", "4"),
            ("500", "6"),
        ];
        let right = [
            ("20", "21"),
            ("40", "42"),
            ("60", "63"),
            ("80", "84"),
            ("100", "105"),
            ("120", "126"),
        ];
        assert_eq!(step(&[&wrong[..4], &right]), "5 % 6");
        assert_eq!(step(&[&wrong, &right]), "");
    }

    #[test]
    fn an_amount_is_the_most_frequent_difference() {
        let half = [
            ("1.00", "0.50"),
            ("2.5", "2"),
            ("3.75", "3.25"),
            ("100", "99.5"),
            ("7", "6.5"),
            ("8", "7.5"),
        ];
        let others = [("5", "9"), ("6", "1"), ("9", "20"), ("4", "40")];
        assert_eq!(step(&[&half, &others]), "-0.5 6");
        // for a computer 0.3 - 0.1 is not 0.4 - 0.2
        let fifth = [
            ("0.1", "0.3"),
            ("0.2", "0.4"),
            ("0.7", "0.9"),
            ("1.1", "1.3"),
            ("5", "5.2"),
        ];
        assert_eq!(step(&[&fifth, &fifth]), "0.2 10");
        assert_eq!(
            step(&[&[("10", "11"); 10]]),
            "10 % 10",
            "of two that say the same the percentage"
        );
        assert_eq!(
            step(&[&[("0", "5"); 10]]),
            "5 10",
            "nothing grows from 0 by a percentage"
        );
    }

    #[test]
    fn up_to_three_different_changes_are_named() {
        let (sent, a, b) = (("open", "sent"), ("a", "x"), ("b", "x"));
        assert_eq!(same(&[&[sent; 10]]), ["open > sent 10"]);
        assert_eq!(same(&[&[sent; 9]]), [""; 0]);
        assert_eq!(
            same(&[&[b; 3], &[a; 3], &[sent; 4]]),
            ["open > sent 4", "a > x 3", "b > x 3"]
        );
        assert_eq!(
            same(&[&[b; 3], &[a; 3], &[sent; 4], &[("c", "x")]]),
            [""; 0]
        );
    }

    #[test]
    fn the_same_words_were_replaced() {
        let street = ("1 Olaya Street, Riyadh", "1 Olaya Street, Jeddah");
        let boxes = ("Riyadh, Box 7", "Jeddah, Box 7");
        assert_eq!(words(&[&[street; 5], &[boxes; 5]]), "Riyadh > Jeddah 10");
        assert_eq!(
            words(&[&[street; 5], &[boxes; 4]]),
            "",
            "nine cells say nothing"
        );
        assert_eq!(
            words(&[&[street; 6], &[("a", "b"); 5]]),
            "Riyadh > Jeddah 6"
        );
        assert_eq!(words(&[&[street; 5], &[("a", "b"); 5]]), "", "half of them");
        assert_eq!(
            words(&[&[street; 10], &[("5", "6")]]),
            "",
            "numbers have a step"
        );
        assert_eq!(
            words(&[&[("Box:", "Box: blue"); 10]]),
            "",
            "something came in, and nothing was replaced"
        );
        assert_eq!(words(&[&[("Box: blue", "Box:"); 10]]), " blue >  10");
    }

    #[test]
    fn whole_words_and_not_letters() {
        for (old, new, part) in [
            ("is opened", "is sent", "opened > sent 10"),
            ("Straße 5", "Straßen 5", "Straße > Straßen 10"),
            ("شارع الرياض 5", "شارع جدة 5", "الرياض > جدة 10"),
            ("Shelf 12", "Shelf 13", "12 > 13 10"),
            ("A12, blue", "B12, blue", "A12 > B12 10"),
            ("two cafés", "two cofés", "cafés > cofés 10"),
            ("aé", "bé", "aé > bé 10"),
            ("aa", "aaa", "aa > aaa 10"),
        ] {
            assert_eq!(words(&[&[(old, new); 10]]), part);
        }
    }
}
