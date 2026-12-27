//! Test file 8: every way that we found to get a wrong value into the CSV without a word.

mod common;

#[test]
fn no_attack_goes_through() {
    let count = common::lines("8-attacks.jsonl.gz")
        .inspect(common::report::attack)
        .count();
    println!("{count} attacks");
    assert!(count >= 317);
}
