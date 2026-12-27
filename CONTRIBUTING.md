# Working on NoMangle

**The best help is a CSV that comes out wrong.** Please use [this form](https://github.com/Mabdelbaky1-lab/nomangle/issues/new?template=wrong-csv.yml) and invented values. It becomes a test, and then it can never happen again without somebody noticing.

For code, please open an issue first and say what you want to change. English or Arabic, both are fine.

## Where things are

| Folder | What | Runs on |
|---|---|---|
| `crates/core` | all rules: letters, rows, numbers, the Excel file, decisions, the list of changes, backups | every system |
| `crates/flow` | what happens after what: saved, asked, written, taken back; the texts of all windows | every system |
| `crates/app` | windows, files and the right-click menu, with the functions of Windows | Windows |
| `crates/menu`, `packaging/store` | the package for the Microsoft Store, and the library behind its entry in the right-click menu | Windows |
| `reference` | the same rules as Python programs. They came first | every system |
| `vectors` | the test files, and `check.mjs`: a third program, written from the text alone, in JavaScript | every system |
| `texts.csv` | every word that a person sees, in English and Arabic | |
| [`docs/core.md`](docs/core.md) | the rules in words | |

When two of them say different things, the test file is right.

How the parts work together stands at the beginning of [`crates/flow/src/lib.rs`](crates/flow/src/lib.rs) (events go in, acts come out) and of [`crates/app/src/run.rs`](crates/app/src/run.rs) (which thread does what).

## Why it is built like this

Three decisions, and what each of them costs:

- **A program of its own, and no add-in for Excel.** The damage happens while Excel opens the CSV, before an add-in could say a word. So the file has to be read by somebody else first. A program beside Excel also works with LibreOffice, and nothing of it can make Excel slower or stop it. The price: it sees only what was saved, and never what was typed. Where the two are not the same, it has to ask.
- **Windows made with the functions of Windows itself, and no toolkit and no web page.** The whole program is one file of less than 5 MB that needs nothing else, speaks to a screen reader like every other window, and runs from right to left as Windows does it. The price: the code that lays out and draws the windows is ours, and that is the longest part of `crates/app`.
- **An engine without Windows in it.** `crates/core` and `crates/flow` know no window, no clock and no disk, so every step of a writing can be broken off in a test, and all of that runs on any system. The price: a PC in memory that has to be as strict as the real one, and scripts on a real Windows for everything that it cannot know.

## Run the tests

```
cargo test --workspace
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- --deny warnings

python3 -I -B reference/test_reference.py      # the rules as Python programs
node vectors/check.mjs                         # the third program, with Node 22 or newer
python3 -I -B tests/vectors.py                 # the Python programs still make exactly the test files

python3 -I tools/make_texts.py --check         # every text in both languages, and nothing missing
python3 -I tools/check_pages.py                # links, pictures and right to left on all pages
python3 -I -B tests/words.py                   # the same words everywhere
python3 -I -B tests/page_numbers.py            # every number on the first page
python3 -I -B tests/examples.py                # every example on the page about the rules
python3 -I tests/licences.py                   # every crate and its licence
python3 -I packaging/store/check_listing.py    # the texts for the Store keep its limits
```

Without Windows, take `--package nomangle-core --package nomangle-flow` in the place of `--workspace`. The scripts in `tests/windows` try the finished program on Windows; each one says at its beginning what it does. None of them needs Excel.

## Before you send something

1. **A rule changes in the test files first.** Write the case, see it fail, then change the Python reference, the Rust code and `docs/core.md`.
2. **Not clear means: write nothing, or ask the person.** A wrong CSV that nobody notices is worse than no tool.
3. **Words stand only in `texts.csv`**, always in both languages.
4. **Everything in tests and samples is invented**: people, shops, numbers, addresses.
5. **Nothing in a file may stop the program with a panic.** So there is no `unwrap`, `expect` or bare index on what a file says, and `unsafe` stands only in `crates/app` and `crates/menu`, with a sentence why it is right.
6. **A new crate needs a good reason**, and one that goes online is never taken. After a change of `Cargo.lock`, `python3 -I tools/licences.py` writes `THIRD-PARTY.txt` again.

What you send is published under the [MIT licence](LICENSE), like the rest.
