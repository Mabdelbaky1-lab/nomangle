//! Test file 18: two things are wrong with one value, or two accidents happened to one column.

mod common;

#[test]
fn an_answer_never_jumps_over_a_question() {
    let count = common::lines("18-two-doubts.jsonl.gz")
        .inspect(common::report::attack)
        .count();
    println!("{count} attacks");
    assert!(count >= 98);
}
