# Test files of NoMangle

These files say what the core must do. They have no Windows, no Rust and no Python inside: JSON, a few real workbooks, and texts. Any program in any language can run through them.
All people, shops, phone numbers and prices are invented.

They were made by a first version of the rules in Python, always with the same bytes. **When the text in `docs/core.md` and a file here say two different things, the file is right.**

## What each file proves

| File | Cases | Proves |
|---|---|---|
| `0-messages.json` | 26 | every refusal has a code and a plain sentence. `kinds`: the 32 questions in their order |
| `1-letters.json` | 32 | bytes to text: marks, UTF-8, UTF-16, ten old alphabets with all 256 letters each, and files that must be refused |
| `2-fields.json` | 54 | text to raw fields: separators, quotes, line breaks in fields, mixed line ends, empty lines, `sep=;` |
| `3-cells.json` | 55 | field to cell: number or text, why, the form of each cell, files without titles, right to left, names of sheets, the note |
| `4-numbers.json` | 1,182 | the small functions: number to text and back, rounding, days, forms of cells, texts in XML |
| `5-decide.json` | 3,384 in 67 blocks | what a changed cell becomes: 31 kinds of columns against 51 kinds of cells |
| `6-rows.json` | 492 | which new row is which old row: sorted, deleted, added, equal rows. The last 57 are small lists, one for each decision of the search |
| `7-reader.json` | 131 | workbooks that no Excel writes: broken XML, bombs, cells in the wrong place. Read right or refused, never guessed |
| `8-attacks.jsonl.gz` | 317 | every way we found to get a wrong value into the CSV without a word: the workbook, the question or the text that must come out, and why |
| `9-real-excel.json`, `real-excel/` | 28 | **what the real Excel saved** (Microsoft Excel 16.118.1 for Mac, 24 December 2026): 16 workbooks of five CSV files, each with the CSV and the changes that must come out |
| `10-generated.jsonl.gz` | 12,000 | random texts (5,200) and random work in random tables (6,800), seed 2026. The expected CSV comes from a simple model, not from the rules |
| `11-changes.json`, `11-many.*` | 7 | the list of changes as a person reads it, with 5 and with 5,000 changes |
| `12-damage.json` | 98 | what Excel alone would do to a text. **Calculated, not measured yet** |
| `13-commit.json` | 59 + 54 | writing breaks off at every step on the disk: the CSV is always the complete old or the complete new one |
| `14-layout.json` | 8 | widths, hidden columns and the fixed part come back in the next workbook |
| `15-answers.jsonl.gz` | 24 | answers are remembered by what they are about, after the next save and after sorting |
| `16-books.jsonl.gz` | 150 | random work in whole workbooks, many things at once, with random answers, seed 2026. The expected result is what the reference says, and the second program says the same |
| `17-second-save.jsonl.gz` | 584 | the save after a writing: what the list shows against the CSV on the disk, and when the button must be grey |
| `18-two-doubts.jsonl.gz` | 98 | a second round of attacks, in the form of file 8: two things are wrong with one value, two accidents happened to one column, or a barcode was read into the wrong cell |

About 5.1 MB together.

## How to read them

`.json`: one object with `proves` (what stands in this table, longer, with all fields), `rules` (the version of the rules) and `cases` or `groups`. `.jsonl.gz`: packed, one JSON object in each line; the first line has `proves` and `rules`.

The same things look the same everywhere:

| | |
|---|---|
| rows and columns | count from 1. `head` in `2-fields.json` counts from 0 |
| `csv`, `new` | the text of the file. With `csv64`, `new64`: the bytes, base64. `new: null`: nothing is written, because a question is open |
| `refused`, `facts` | the code of `0-messages.json`, and what fills the `{names}` in its sentence |
| a cell | `[kind, value, look, places, formula]`, the empty ones at the end are missing. Kinds: `n` number (as text, so that no digit is lost), `s` text, `b` true or false, `e` error (`null`: a formula without a result), `d` date as text |
| `parts` | the parts of the workbook. Pack them into a zip with *deflated*. Parts that are missing there come from `base` (`7-reader.json`). `null`: this part is not in the zip. A name with `\|64`: base64 |
| `sheet` | the sheet after the work, without a workbook. `5`: the old row 5 as NoMangle put it. `[5, {"3": cell}]`: the same with other cells, `null` is an emptied one. `[null, {...}]`: a new row |
| `answers` | missing: every question gets its suggested answer. `[]`: none is answered. Else `[kind, column, row or null, answer]`, and an answer is `keep`, `new`, `form`, `empty`, `out`, `in`, `top` or `{"text": "..."}` |
| `order` | missing: `old` |
| `rest` | missing: `wait`. `stay`: what is clear is written now |
| `allowed` | what may happen to columns. Missing: only `added` |
| `report` | the result: `changed` (row, old row, column, old, new, how, look), `added`, `removed`, `waiting`, `moved`, `questions`, `notes`, `warnings` |
| `now` in a question | what the person sees for it. For a cell, a row, a column and the titles: `docs/core.md`, 10.1 |
| `damaged` | only in files made with `books.py --damaged`: the part with the damage. There every refusal is as good as another one |

A test compares **the bytes of the new CSV, the questions with their answers, and the changes**. Bytes of an .xlsx are never compared: another zip library packs in another way. Compare the cells instead (`3-cells.json`, and `real-excel/N-same.xlsx`).

## A second program

    node check.mjs             # files 1 to 10, 16 and 18
    node check.mjs more.gz     # a file that was made as below

`check.mjs` (run with Node 26, no packages) does the rules a second time in JavaScript: chapters 2 to 4, 6 to 10 and 11.3 of `docs/core.md`. It was written from that text, and it shows how to read the files.

## More cases

    cd ../reference
    python3 make_vectors.py                            # all files here, the same bytes again
    python3 make_vectors.py --more 100000 7 more.gz    # 100,000 other random cases, seed 7, in the format of file 10
    python3 make_vectors.py --books folder             # the workbooks of 7 and 8 as .xlsx files, to look into
    python3 trips.py 20000 7                           # 20,000 random trips, without a file
    python3 accidents.py 8000 1                        # values that move without their row: what is asked and what is written, without a file
    python3 books.py 5000 7 more.gz                    # 5,000 workbooks with random work and random answers, as in file 16
    python3 books.py --damaged 5000 7 more.gz          # the same with small damage inside their XML: read right, or refused
    python3 second_save.py 6000 1                      # 6,000 days with many saves: the list against the CSV on the disk

## About `real-excel/`

`N-….csv` is the file, `N-same.xlsx` the workbook after *save* without a change, `N-changed.xlsx` after some work, `N-after.xlsx` after sorting and more, `N-sheets.xlsx` with a second sheet, `N-column.xlsx` with a new column. Names of people and folders that Excel writes into a workbook were taken out; cells, forms and texts are as Excel saved them.
`N-note.json` is the note of the trial, `N-….report.json` what the trial programs reported.
Number 5 has 20,000 rows. Its CSV is packed. `5-same.xlsx` is not here, because it is large and proves the same as the four small ones. `5-changed.patch.json` stands for `5-changed.xlsx`: take the parts of `5-after.xlsx`, and in each named part replace every old text by the new one (each stands there exactly once). `sha256.json` has the fingerprints of all CSV files.

Not here yet: workbooks from Excel for Windows.
