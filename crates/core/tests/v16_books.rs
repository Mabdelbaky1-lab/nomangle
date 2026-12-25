//! Test file 16: random work in whole workbooks, many things at once, with random answers.

mod common;

#[test]
fn a_whole_workbook_comes_back_right() {
    let count = common::lines("16-books.jsonl.gz")
        .inspect(common::report::attack)
        .count();
    println!("{count} workbooks");
    assert!(count >= 150);
}
