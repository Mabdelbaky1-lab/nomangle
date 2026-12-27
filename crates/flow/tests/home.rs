//! Which folder of ours belongs to which CSV.

mod fake;

use std::path::PathBuf;

use nomangle_flow::home::Home;
use nomangle_flow::world::World;

use fake::{DOCUMENTS, Pc};

/// Linux on the same PC makes such folders. Two files that differ in one capital letter only are two files there, and the wrong one must not open.
#[test]
fn two_files_that_differ_in_capitals_stay_two_files() {
    let pc = Pc::new();
    pc.tells_capitals_apart(DOCUMENTS);
    let (large, small) = (
        PathBuf::from(format!("{DOCUMENTS}/List.csv")),
        PathBuf::from(format!("{DOCUMENTS}/list.csv")),
    );
    pc.write(&large, "a,b\r\n1,2\r\n");
    pc.write(&small, "a,b\r\n3,4\r\n");
    let (one, two) = (pc.start(), pc.start());
    let first = Home(&one).take(&large).unwrap().unwrap();
    one.make_folder(&first.path).unwrap();
    first.save(&one).unwrap();
    let second = Home(&two).take(&small).unwrap().expect("nobody has it");
    two.make_folder(&second.path).unwrap();
    second.save(&two).unwrap();
    assert_eq!([&first.card.csv, &second.card.csv], [&large, &small]);
    assert_ne!(first.path, second.path);
    for (csv, folder) in [(&large, &first), (&small, &second)] {
        let found = Home(&one).find(csv).unwrap().unwrap();
        assert_eq!(found.path, folder.path);
    }

    // The one is gone, and the other one is not taken for it. In every other folder of Windows both would be there or both gone
    pc.delete(&large);
    pc.delete_folder(&second.path);
    assert!(Home(&two).find(&small).unwrap().is_none());
    // and when none of them is there, the letters are enough, as everywhere
    pc.delete(&small);
    assert!(Home(&two).find(&small).unwrap().is_some());
}
