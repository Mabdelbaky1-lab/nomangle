# The rules of NoMangle, for programmers

This text says what NoMangle does with a CSV file, with the workbook that comes back from Excel, and with everything that is not clear.
It is for people who want to check the rules, or to use them in a program of their own. Everybody else needs one page only: [How NoMangle decides](RULES.md).

The same rules stand in three places: `crates/core` is the program (Rust, and nothing from Windows inside), `reference/` holds them as Python programs, and `vectors/check.mjs` is a third program in
JavaScript that was written from this text. The test files in `vectors/` hold all three to the same answers. When this text and a test file say two different things, the file is right and this text has a mistake. Then please [write to us](https://github.com/Mabdelbaky1-lab/nomangle/issues/new?template=wrong-csv.yml).

| Chapter | |
|---|---|
| [1](#1-the-promise) | The promise, and what was tested |
| [2](#2-bytes-and-letters), [3](#3-rows-and-fields), [4](#4-number-or-text), [5](#5-writing-the-workbook) | From the CSV to the workbook: letters, rows, number or text, the .xlsx |
| [6](#6-reading-the-workbook), [7](#7-which-column-is-which), [8](#8-which-row-is-which), [9](#9-what-a-changed-cell-becomes), [10](#10-the-result) | From the workbook to the new CSV: reading, columns, rows, decisions, the result |
| [11](#11-the-list-of-changes) | The list of changes |
| [12](#12-what-excel-alone-would-damage) | What Excel alone would damage |
| [13](#13-backup-writing-undo) | Backup, writing, undo |
| [14](#14-every-message) | Every message |
| [15](#15-every-attack) | Every attack, what comes out, and why |
| [16](#16-what-nobody-can-know) | What nobody can know |
| [17](#17-the-crates) | The crates, and what is not used on purpose |
| [18](#18-the-proof) | The proof: programs, test files, how to repeat it |

---

## 1. The promise

**The old text of a cell is used again only when the workbook holds exactly the value that we put there.** In every other case the
new value is written, or the person is asked. A wrong CSV that nobody notices is worse than no tool.

Every cell, row and file ends in one of three ways:

| | Meaning |
|---|---|
| **written** | We know what is meant. The change stands in the list |
| **asked** | We do not know. The person sees the old value, the new value and the answers that fit, at most four, or types another text. Without an answer it is not written |
| **refused** | The file or the workbook is not what we can read safely. Nothing is written at all, and one sentence says why |

Four rules hold for everything below:

1. **Always from the untouched CSV.** NoMangle keeps the bytes of the CSV as it was opened. Every save in Excel is compared with these
   bytes, never with the last result. So these rules have no memory: the same input gives the same output. What stands on the disk in the meantime is looked at separately (10.8).
2. **Half a row is a wrong row.** A new price beside the old currency is wrong, although both cells are right. While one cell of a row has an open question, the whole
   row stays as it was. And while a new row waits, no old row goes: it could be the same one, typed over (10.3).
3. **What nobody touched keeps its bytes**: quotes, line ends, spaces, everything.
4. **Not sure is a result.** No rule says "probably fine". When a rule does not fit, it asks.

The way of a file:

```
open    bytes -> letters (2) -> rows (3) -> number or text (4) -> workbook and note (5)
back    copy of the workbook -> cells (6) -> columns (7) -> rows (8) -> decisions (9) -> result with questions (10)
        -> list of changes (11) -> the person says yes -> backup and swap (13)
```

Rows and columns count from 1 in everything that goes out (messages, lists, vectors). `head` is the row with the titles. *White space* is what `char::is_whitespace` says. Only in XML and in the first bytes of a file it is less: spaces, tabs and line ends.

### What was tested with the real Excel

Microsoft Excel 16.118.1 for Mac, on 24 December 2026, with a first version of these rules in Python: 152 of 152 steps right, 25 saves, and 96,342 reads of the
workbook during these saves without one half-written copy. The rules in this text are stricter than that first version. They were run again with the 16 workbooks
that Excel saved then: all 16 CSV files come out the same, byte for byte (`9-real-excel.json`).

What the finished program was tested with stands in [TESTED.md](TESTED.md).

Facts about Excel that are known from documentation and experience, but were not seen in this test, have the mark **(K)**.

---

## 2. Bytes and letters

The rules in this order. The first one that fits decides.

| | Found | Then |
|---|---|---|
| 1 | more than 256 MB (268,435,456 bytes) | refused `too-big` |
| 2 | the first bytes are `50 4B 03 04` or `D0 CF 11 E0` | refused `not-csv`: an Excel workbook or another packed file |
| 3 | the first bytes are `%PDF-` | refused `not-csv`: a PDF |
| 4 | in the first 200 bytes, after a UTF-8 mark (or none), spaces, tabs and line ends: `<!doctype`, `<html`, `<?xml` or `<table`, small or big letters | refused `not-csv`: a web page or an XML file |
| 5 | the mark `EF BB BF`, `FF FE` or `FE FF` | UTF-8, UTF-16 little end first, UTF-16 big end first. The mark is kept and written again |
| 6 | a zero byte anywhere | refused `zero-bytes` |
| 7 | every byte is valid UTF-8 | UTF-8 without a mark |
| 8 | more than half of the bytes from 80 up belong to valid UTF-8 letters | refused `letters-mixed`, with the line of the first bad byte |
| 9 | the guess below | an old Windows alphabet |

Nothing at all, or nothing behind the mark: refused `empty`.

**The guess.** Look at the runs of bytes from 80 up. A run with a letter A to Z or a to z directly before or behind it counts as *beside*, with its
length. Any other run that is longer than one byte counts as *alone*; of these bytes also count those that are letters from U+0600 to U+06FF in windows-1256.
More *alone* than *beside*, and at least 9 of 10 *alone* bytes Arabic: **windows-1256**. Else the old alphabet of this Windows (`GetACP`), when it is one of the ten below; windows-1256 only when
nothing is *beside*. Else **windows-1252**. Why: Arabic words stand between spaces and separators, Western special letters stand inside words (Zürich).

A guess is told: `how = Guess`. The window shows one line of the file as several alphabets would read it, once for each file, and the person chooses. The bytes nobody touches are safe with any choice.
A wrong choice only harms new letters.

**The alphabets:** windows-1250 to windows-1258 and windows-874, exactly as in the WHATWG Encoding Standard and in `encoding_rs`: an unused byte from 80 to 9F is the control character with the same
number, any other unused byte is an error. All 2,560 entries stand in `1-letters.json`.

**The last word:** the bytes are decoded, encoded again and compared. A byte that is no letter: `letters-broken` with its line. Other bytes than before: `letters-not-exact`. A
character U+0000 in the text: `zero-bytes`. So a file that comes through can always be written back exactly.

**Writing a letter that the alphabet does not have** is an error with the letter (never `?`, never a similar one). Chapter 9 makes a question of it.

In the program: [`letters.rs`](../crates/core/src/letters.rs).

---

## 3. Rows and fields

**1. The line of Excel.** The text begins with `sep=` (any case), one of `,` `;` tab `|`, and a line end or the end of the file: this line decides the separator. It is kept as
it is (`prefix`), it is not a row and Excel does not show it.

**2. The separator.** Candidates in this order: tab, `;`, `,`, `|`. Read the first 200 rows with each of them, or the rows before a quote that is never closed. Empty lines (nothing at all in them; a line `""` counts) are left out. No row
is left: out. Take the most frequent number of fields (two are equally frequent: the higher one). One field: out. The best candidate has the highest share of rows with that number of fields; when equal: tab first, then more fields, then the order above. No candidate: `,`.
A candidate that leaves something behind a closing quote in more than one row of ten comes after all others that do not: `"a"|"1,50"|"x"` read with a comma has the field `"a"|"1`. This helps when the rows do not all have the same number of fields.
A candidate with a quote that is never closed comes after all others that have none. When it is the best all the same, the file is refused with the line of this quote (point 3), and does not open as one column without a word.

*Decimal commas:* the comma is out when another candidate has at least the same share, or stands in the first row and in nine of ten rows (some rows of a list with semicolons can be shorter, and then its commas look more even), and in the first 200 lines every comma stands directly between two digits 0 to 9 (`12,50;13,20`). Commas between two quotes of the same line are not looked at.

**3. The fields.** A field is everything up to the next separator, line end or end of the file. When it begins with `"`, it goes to its closing quote first (`""` is always a quote inside), and then up to the separator or line end.
No closing quote (`"abc""` at the end of a file has none): refused `open-quote` with the line where the field begins. Line ends are CR LF, LF and CR, each row keeps its own. A file that ends with a separator has one more empty field. After
the last line end there is no further row. An empty line is a row with one empty field.

All raw fields with their quotes, all separators and all line ends, put together after mark and prefix, are the file again. This is a test for every file.

**4. What a field says.** It begins and ends with `"`, has at least two characters, and inside every `"` stands doubled: the inside, with `""` as `"`. Everything else is no legal quoting (`"x"y`, `5" pipe`) and says what stands there, with its quotes.

**5. Limits:** 1,048,576 rows, 16,384 fields in the widest row, 30,000,000 fields. One text: 32,767 UTF-16 units and 253 line breaks (Excel's own limits). Beyond: refused, never cut.

In the program: [`fields.rs`](../crates/core/src/fields.rs).

---

## 4. Number or text

A cell becomes a number in Excel only when nothing can be lost. Everything else goes in as text.

**A plain number** is a text that fits `-?(0|[1-9][0-9]{0,10})(\.[0-9]{1,15})?` with the digits 0 to 9 only, is not `-0` or `-0.00`, has at most 15 digits without the zeros in front, and comes back exactly
when the number is written with the same count of decimals. So 007, +5, 1E5, 12,50, 5 %, ` 5` and 123456789012 are none.

**The form of a column.** Look at all texts of the column below the titles that are not empty, from top to bottom:

1. A text that is no plain number and has a digit (any character of the Unicode category N, `char::is_numeric`): the column is **text**. Why: `zeros` (only digits, 0 in front), `long` (only digits), `digits` (all others). This text is the reason that is told
   ("because of 007 in line 2"). `-0` counts as a word here.
2. No number at all: text. Why: `words`, or `empty`.
3. Two different counts of decimals above zero, and a number with a 0 at its end has more decimals than the shortest one (1.1 and 1.10): text, `spelling`. These are versions, not amounts.
4. Fewer than 80 percent numbers: text, `words`.
5. Else a **number** column. Its decimals: the most frequent count (tie: the higher one). It is `mixed` when there are several counts, and either no number with decimals ends with 0, or the most frequent count among the whole numbers is not the one of the column. Then the
   column gets the form General and not 0.00, because 6 must not look like 6.00 between 1.5 and 2.25.

**Titles.** `head` is the first row in which any field is not empty. Is it really a row of titles? Ask every column that has a first text and texts below:

- Number column: the first text is a plain number: "data". It is a word: "title". A whole number from 1900 to 2100 says nothing, a year can be a title.
- Text column: all texts below are days like 2026-12-24, or all days like 24.12.2026 (`/` `.` `-`, the same sign twice), or all codes (`+` or `0` in front of digits, or five digits and more): the first text is one too: "data". It is none: "title".
- Everything else says nothing.

At least one "data" and no "title": the file has **no titles**. Then `head` is the row before (or none), and the forms are found again with all rows. Nothing is bold, nothing stays in place while scrolling, and sorting asks nothing about titles.

A title of digits only that begins with 0 (and is not `0` itself) or has more than 15 digits counts as a text of its column, and makes it a text column. Else somebody who types this title again would lose its zeros. This counts already when the columns are asked: `02` above
`32, 49, 28` says nothing about titles.

**The value of a cell** (`Put`): empty for an empty text, a number in a number column when the text is a plain number, else the text, with CR LF as LF (Excel's own line break in a cell).

**The note** is what the way back needs. It is kept beside the untouched CSV. The forms are frozen in it: a newer version with better rules still understands an old workbook. A note from a newer version (`rules` higher than ours): refused `newer-rules`. The CSV does not have the
fingerprint of the note: refused `csv-changed`. A note that cannot be read, or that has another number of forms than the file has columns, is thrown away and made again from the untouched CSV.

**Three small functions** do all the arithmetic, on the text of a number and never on the binary fraction:

| | | Example |
|---|---|---|
| `as_number` | value and count of decimals of a plain number, or nothing when the text would not come back exactly | 13.50 → 13.5 with two decimals. 007 → nothing |
| `number_text` | at least so many decimals, and never fewer than the number has | 13.5 with 2 → 13.50. 13.456 with 2 → 13.456 |
| `rounded` | as Excel shows it: a half goes away from zero, counted in the 15 digits | 1.005 with 2 → 1.01, where most languages say 1.00 |

15 digits means: as `{:.14e}` of Rust (and `%.14e` of C and Python) rounds. An exact half goes to the even digit there, 12345678901234.25 is 12345678901234.2. JavaScript rounds it up.

In the program: [`table.rs`](../crates/core/src/table.rs), [`number.rs`](../crates/core/src/number.rs).

---

## 5. Writing the workbook

One sheet, seven parts, the same bytes for the same CSV. No clock, no author, no program name inside.

**Rows and columns.** Row 7 of the CSV is row 7 of the sheet, empty lines included. An empty field gets no cell at all.

**Forms.** Every column gets one form for its empty cells, and that is what makes a new `0501234567` keep its zero:

| | Column | Its filled cells below the titles |
|---|---|---|
| text column | `@` | texts: `@` |
| number column | `0`, `0.0`, `0.00` ... with the decimals of the column. `mixed`: General | numbers: with their own decimals, so 2.5 is shown as 2.5 and 2.25 as 2.25. Words: `@` |

The titles have the form of their column, and they are bold. A title that is a number has its own decimals like every other number, so the year 2025 above prices is not shown as 2025.00. Without titles nothing is bold.

**Values.** Numbers go in as the shortest text that is this number, never with an exponent: `13.5`, `100001`. (`{}` of Rust gives exactly this for an `f64`.) Texts go into
`xl/sharedStrings.xml` in the order of their first use, each only once. `xml:space="preserve"` when there is white space at an end, a line feed or two spaces.

**Texts in XML.** `&` `<` `>` as always (`"` too in an attribute). A character that XML 1.0 does not allow, and CR, becomes `_x000D_` with its number. A text that looks like that already gets `_x005F` in front: `_x0041_` is written as
`_x005F_x0041_`, or Excel would show an A. It counts too when only the sign that we write behind it makes it look like that: `_x0041` and a CR are written as `_x005F_x0041_x000D_`.

**The marks.** One hidden defined name for each column that is as wide as the whole column: `_nm_3fa2b1c4_c00003` = `'orders'!$C:$C`. The eight digits are the beginning of the SHA-256 of the CSV, the number
is the column in the CSV. Excel moves these names along when a column is inserted, moved or deleted. So we always know which column is which, and from which CSV the workbook comes.
An early version wrote them without the eight digits. Such workbooks are still read, and it is this form that was seen with the real Excel.

**What a person sees.** The titles stay in place. Right to left when more than half of the titles with letters have Arabic ones, or when the whole file has more Arabic letters than A to Z. Widths from the longest line
in the first 200 rows plus 2, at least 8, at most 45. No green corners (`ignoredErrors`, `numberStoredAsText`, for the columns of the CSV in all 1,048,576 rows).

**The name of the sheet** is the file name without its ending. `[ ] : * ? / \ '` and control characters become a space, at most 31 UTF-16 units, no white space at the ends. Empty or `History` (Excel keeps that name for itself): `CSV`.

**The layout from last time.** When the CSV has titles, `layout_key` = SHA-256 of all titles with U+001F between them. Under this key NoMangle keeps what the person changed in the sheet: widths, hidden columns, how many columns and rows stay in place.
Only differences to our own layout are kept. The next export of a file with the same titles gets them. If all columns were hidden, none is. A layout never holds or changes a value.

**The exact parts** stand in `7-reader.json` under `base`, for a small CSV. The real Excel opened this form without a word. Newer than that test are the eight digits in the names, the form General of mixed columns, files without titles, and layouts.

In the program: [`xlsx/write.rs`](../crates/core/src/xlsx/write.rs), [`layout.rs`](../crates/core/src/layout.rs).

---

## 6. Reading the workbook

**First a complete copy.** Excel replaces the file when it saves. Read size and time, read all bytes, read size and time again: the same, and the packed file has its end. Else try again. `not-complete` and `broken` are tried
for about 10 seconds before anybody hears of them. Everything below works on this copy in memory.

The reader has one principle: **a form that Excel does not write is refused, never guessed.** A text with the index -1, a number like `1_000`, the same cell twice: a reader that takes them brings a wrong value into the file, and nobody hears of it.

| Found | Then |
|---|---|
| begins with `D0 CF 11 E0 A1 B1 1A E1` (a password, or the old .xls) | `not-xlsx` |
| no complete zip | `not-complete` |
| no `[Content_Types].xml` or no `xl/workbook.xml` (.ods and .xlsb end here) | `not-xlsx` |
| an encrypted part | `not-xlsx` |
| more than 10,000 parts; more than 2 GB unpacked, counted while unpacking and not believed; one text over 1,048,576 characters; more than 30,000,000 filled cells, or cells in merged areas or in areas of formulas | `too-large` |
| two parts with the same name, big and small letters are the same; another name in front of a part than in the list at the end; packed in another way than stored or deflated; a wrong checksum | `broken` |
| a part that is not UTF-8; `<!` (DOCTYPE, comment, CDATA) or a second `<?`; XML that is not well formed: also an attribute twice, a prefix that nobody declared, and a sign that XML does not allow, written as itself or as a number (`&#0;`); a part whose root is in another namespace than the two for spreadsheets (transitional, strict) | `broken` |
| in an element where every child counts: another child than the ones in the list below, or a text between them | `broken` |
| a sheet without a name; an element inside a defined name | `broken` |
| two lists of texts, or two of forms, in the relations of the workbook | `broken`: which one counts would be a guess |
| a row or cell that comes twice or out of order; a row outside of 1 to 1,048,576, a column outside of A to XFD; a cell in the wrong row; two `sheetData` | `broken` |
| in a cell two `f`, two `v` or two `is`; an element inside a value; a place that is none, also an empty one (`r=""`); a text index that does not exist; a number that is none or is infinite; a form number that does not exist; an unknown kind of cell; a formula for a place that is none | `broken` |

A row or a cell without its place stands behind the one before it (allowed, but Excel always writes the place). Missing parts for texts or forms are fine as long as no cell needs them. Accidents on the disk do not come this far: every part has its checksum in the zip.

**The programs are not equally strict about XML.** `books.py --damaged 6000` has shown it, on 27 December 2026. The Rust program lets three things pass that are not well formed, and no value depends on them: other words than XML allows in the first line (`<?xml ... standalone="s"?>`), no space between two attributes, and a strange sign in the name of an element that it does not
know. And it refuses two relations with one name, which the two others read.

**The program stops earlier in a few places**, so that a small file cannot ask for more memory than there is. No workbook that Excel makes from a CSV comes near them:

- `too-large`: the texts of all cells are longer than 256 MB and four times the CSV together (a packed file of 16 KB can say one text of a million letters in a thousand cells); a start tag is longer than 4 MB; there are more than 131,072 forms; the new CSV and its questions would hold more than 60,000,000 texts; or the rows of the CSV and of the sheet together, times
  the longest row, are more than 300,000,000 cells;
- `broken`: the name of an element, of an attribute or of a namespace has more than 1,000 letters;
- `too-many-cells`, when a CSV is opened: its rows, times the longest one, are more than 120,000,000. One row with 16,384 fields makes a wide sheet of a million short ones.

**Where every child counts.** An unknown element here would be a value that is lost without a word, or it would move all texts or forms behind it:

| Element | Its children |
|---|---|
| `sheetData` | `row` |
| `row` | `c`, `extLst` |
| `c` | `f`, `v`, `is`, `extLst`, each only once |
| `sst` | `si`, `extLst` |
| `si`, `is` | one `t` or any number of `r`, not both; `rPh`, `phoneticPr` |
| `r` | `rPr`, one `t` |
| `cellXfs` | `xf` |

Everywhere else an unknown element is passed over, and an unknown number form is `other` (below), so it is asked. **An element counts only in the namespace of its part**: `<x:c>` of somebody else is an unknown element and no cell.

**What a cell becomes:**

| In the file | Cell |
|---|---|
| no `t`, or `t="n"` | number. The form of the cell gives `look` and `places` |
| `t="s"`, `t="inlineStr"` | text. Several runs with their own fonts are one text. Reading aids (`rPh`) are left out. An empty text is an empty cell |
| `t="str"` | text, the result of a formula. Empty: an empty cell |
| `t="b"` | TRUE or FALSE |
| `t="e"` | an error. Images in cells and stock or map data types come like this too **(K)** |
| `t="d"` | a date as text **(K)** |
| a formula without a value | an error without a name (`no-result`) |
| a cell without a formula inside the `ref` of a formula with `t="array"` or `t="dataTable"` | a result of that formula, and it gets its text. `=SORT(...)` or `{=A1:A9*2}` fills many cells, and only the first one names the formula: the others look typed |
| anything else without a value | an empty cell |

`_x000D_` becomes its character, `_x005F_x000D_` the text `_x000D_`. Two halves of one letter (`_xD83D__xDE00_`) become the letter, a half without the other one U+FFFD. `-0` is 0.

**The look of a number**, from the first part of its form (before `;`), without colours, `_x`, `*x` and `[$...]`. The first line that is true counts:

| | |
|---|---|
| `other` | General with something beside it, or a condition like `[<100]` |
| `date` | one of `d m y h s b` outside of quotes, or an elapsed time like `[h]` |
| `percent` | `%` |
| plain, without a count | General, `@` |
| `other` | a text in quotes or behind `\` with more than signs, brackets, spaces and the currency signs `$ £ ¥ € ﷼`, U+20C0, U+20C1. These do not count in the lines below, with or without quotes |
| `pad` | only zeros, two or more: `00000`, with the count |
| plain, with its count of decimals | `0`, or one or more `#` with or without one `0` behind them (`#`, `##0`), or `#,##0`, `#,###`, `#,#`. Each of them also with a point and some `0` or `#` behind it: that many decimals (`0.00` and `#,##0.##` have 2) |
| `other` | everything else: `0.00E+00`, `# ?/?`, `0 "pieces"`, `#,##0,`, `;;;` |

Forms that have only a number in the file are in `4-numbers.json`; 27 to 36, 50 to 58 and 71 to 81 are dates in East Asian and Thai versions **(K)**. A text in a cell whose form says `quotePrefix="1"` has the look `mark`: somebody typed an apostrophe in front, and Excel took it away **(K)**.

**From the sheet** also: hidden rows and columns, widths set by hand, the fixed part, merged areas, `tableParts`. **From the workbook**: `date1904` (days + 1462), `by_hand` (`calcMode` is there and is not `auto`, or `calcCompleted="0"`: results can be old), the names, the sheets of the kind *worksheet*. The `localSheetId` of a name
counts all sheets, also those that hold only a chart.

**What the two crates leave to us** (`zip` for the packed file, `quick-xml` for its parts):

- `zip` checks the checksum only when a read returns 0. So a part is always read to its end, and the bytes are counted on the way.
- `ZipArchive` keeps the parts by name: of two parts with the same name only the last one is left, without a word. `has_duplicate_names()` tells. Names that differ only in big and small letters are a test of our own. And it believes the list at the end of the file, so every part is read with
  `enforce_header_consistency(true)`, which compares the name in front of the data too.
- `quick-xml` gives `&lt;` and `&#65;` as events of their own (`Event::GeneralRef`), so **one text comes in several pieces** and is collected until the end tag. The five known names and the numbers are fine, anything else is `broken`.
- **`quick-xml` lets things pass that are no XML**, and they are refused here: a file that ends while elements are open (a sheet that ends behind row 2 would lose all others without a word), an attribute twice, a prefix that nobody declared, something behind the last end, control characters, `]]>` in a text, `<` in an attribute. `7-reader.json` has a workbook for each of these.
- Line ends: XML says that CR LF and CR inside a text become LF. Excel for Mac writes a line break in a cell as CR LF into the XML. So this happens in both places, texts and formulas, or an untouched cell with two lines would look changed.

In the program: [`xlsx/read.rs`](../crates/core/src/xlsx/read.rs).

---

## 7. Which column is which

Read the names `_nm_<8 digits of the fingerprint>_c<5 digits>` (and `_nm_c<5 digits>` from an early version), big and small letters are the same. A name with `localSheetId` belongs to a copy of the sheet and does not count.
Each one must say **one whole column**: `'orders'!$C:$C`, or `$C$1:$C$1048576`. The name of the sheet stands in quotes, with `''` for one quote, or without quotes when it has no `'`, `!` or `#`. So a sheet may even be called `#REF!`. Big and small letters of a sheet name are the same.

| Found | Then |
|---|---|
| the eight digits of another file | `other-file`: somebody saved another workbook over this one, or the CSV was opened again in the meantime |
| no names at all | only when exactly one sheet has in the same row exactly the values that we put there as titles, all filled and all different: that sheet, with nothing moved. Else `sheet-unknown` |
| some names are missing, twice, on two sheets or in one column, or say something else than one whole column | `marks-broken` |
| not a whole column, and `#REF!` in it: this column is gone. All of them are gone, or no sheet has the name | `sheet-gone` |
| some of them are gone | `column-deleted`, with the titles |
| the columns stand in another order | `column-moved` |
| else | the sheet of the names. It may have another name now |

**Deleted and moved columns are refused in this version**, and Ctrl+Z in Excel is the way back. A column that is missing in an export is noticed weeks later, by another program, so nobody should lose one with a slip of the mouse. The rules for writing them, after a question, are ready and tested
(`allowed` in the test files, `Allowed` in the program). They stay switched off until it was seen what the real Excel saves after it.

**Columns that the CSV does not have.** An empty one between the others is no question: nothing is written. A filled one is asked once (`column`), and *left out* is suggested, because every line would get one more field and
many programs that import the file do not expect that. *In* is offered when the column touches the others (only filled new columns between it and them) and at least one of its cells stands beside something in the old columns. A remark far away can only be left out. The question shows the title as the sheet shows it, and the count of filled cells with the title.
When a column goes in, all its cells go through the rules of chapter 9 like cells of an empty column, in which nothing is strange. What is known about it: no `maybe-date` there; zeros are added up to the most frequent count of decimals that its number cells show (none: 0); `most_places` is the highest of these counts (none: 2).

**A value that stands only in a new column**, in a row that is empty in all old ones: while the column stays out, this is an empty row like any other, and below the last row it is none. When the column goes in, the row is asked like a remark (`total-row` or `loose-row`, 10.1), and *left out* is suggested.

**A copy of the sheet** whose values are others than those of our sheet: a warning (`copy-differs`). The person may have worked in the wrong one.

In the program: [`columns.rs`](../crates/core/src/columns.rs).

---

## 8. Which row is which

A row has no mark. Every new row gets the old row that it probably was, and whether that is **sure**. This decides which old bytes can be used again, how a change is told, and, when rows were moved, **at which place of the file a row goes**, because the file keeps its old order (10.2).
What is written always comes from the workbook, and a row always stays whole, so no pair can bring a wrong value into a row. "Sure" decides whether the old text may be offered as an answer.

But a wrong pair can put a row at a wrong place, and equal rows make that easy:

```
kind,what,amount
invoice,Example One,
line,Pen,2              somebody types 5 here
invoice,Example Two,
line,Pen,2
```

Who looks for `line,Pen,2` from the top finds it in the last line of the sheet, and so the changed line has to be the other one: "rows were moved". In the file the 5 would come below invoice Two, and the list would say "row 3 (Pen), amount: 2 → 5". Nobody would notice. The same happens when all prices of a list go up by one: then every row looks like another old one. So steps 1, 7 and 8 look at the neighbours first.

One thought decides every doubt here: **a wrong "nothing was moved" is harmless, a wrong "rows were moved" is not.** In the first case the file gets the rows in the order in which they stand in Excel. In the second one a change goes to a place that nobody touched.

Before it starts: rows behind the last filled one are cut off on both sides. Empty lines at the end of the CSV cannot be seen in Excel, so they stay. A sheet with nothing in it, while the CSV has something: `sheet-empty`.

Two cells are equal when kind and value are equal (texts by letters, numbers by all bits, errors with their name). A row is a list of cells in the columns of the CSV.
One thing comes before: "Convert to number" and the form Text change a whole column, and the rows are still the same. So, only for finding the row, a text that is a plain number counts as this number in a number column. In a text column a number counts as the only
text of the column that is this number (07700900123 for 7700900123), when there is only one.

**The name column** is the first column in which every old row below the titles that is not empty has a different text or whole number, and none has nothing: an order number, a product code. A list with one row has none. What stands there is the *name* of a row.

1. **The same row.** Sure. In this order:
   - from the top as long as rows are equal, and from the bottom the same;
   - *fixed points*: rows, not the empty ones, that stand exactly once in what is left of the old list and exactly once in what is left of the new one. Of these the most that stand in the same order on both sides (`longest_rise` of their old numbers). Between two fixed points the same again from the start, at most 32 times
     deep. So a row finds its equal one in its own neighbourhood;
   - rows that were moved: what stands only once among all free old rows and only once among all free new ones. Then, from every pair, the next rows below as long as they are free and equal, empty ones too (going through the sheet from the top), and the next ones above (going from the bottom), because a block that was moved keeps its rows together;
   - what is left, anywhere: each free old row once, equal rows in their order. Empty rows wait until step 5.
2. **By the name.** Only for old rows below the titles. There are two ways:
   - *the same name*: it stands in the sheet only once, its old row is still free, and at least half of the old row is still the same (cells that are errors now do not count). Sure.
   - *all but the name*: everything else in the row is the same, and at least one other cell is filled. Each old row once, in their order. Not sure.

   The same name goes first, then all but the name. But when the second way finds more pairs, or as many whose rows stand nearer to their old place (a smaller sum of |new row - old row|), then the names were sorted alone or typed anew, and the second way goes first.
3. **Between two known neighbours.** The rows without a partner between two new rows that have one; the beginning and the end of both lists count as neighbours too. Between the two old partners stand as many old rows, and all of them are free: the first belongs to the first, and so on. Condition: at least half of the filled old cells are equal and at least one is (as in step 2), or both rows have at most one filled cell, or
   the new row is empty. (Empty or one cell: sure.) Else sure when, in a gap of at most 64 rows, no other old row in it has as many equal cells, and one of these is true: only one cell is different, that is, at most one of the filled old cells, and at least two are equal (a cell that was empty and is filled now does not count); the
   file has no name column; the name is the same.
4. **The most equal cells.** For what is left, and not for empty rows. Candidates are the free old rows that share a value in the same column. A value in more than 64 free old rows counts only when no rarer one gave a candidate: then only
   the rarest of them (of equally rare ones the one further left), and of its rows only the last 100 before the number of the new row and the first 100 from there on. The eight best of each new row (more equal cells, then the shorter way, then the upper one) are offers when at least half of the filled cells of the new row are equal, and at least half of the old row as in step 2. All offers together: more equal cells win, then the shorter
   way, then the upper new row, then the upper old row. Sure only without a name column, and only the best offer of a new row, when no other old row has as many equal cells.
5. **The same name, though most of the row is new.** It stands in the sheet only once, and its old row below the titles is still free. Not sure. After that the empty rows: each one gets the first free empty old row between its neighbours, that is, between the old numbers of the next rows above and below it in the `longest_rise`. Sure. An empty row never makes a move alone: free empty old rows from elsewhere
   are used, in their order, only when other rows were moved.
6. **Nothing was typed.** Both sides have the same number of rows, and every column still has exactly its old values, only elsewhere: parts of the rows were moved. Then what is left belongs together in its order. Not sure.
7. **Were rows moved, or were only cells typed?** Asked when some pairs are outside of the `longest_rise` of all old numbers. These are the *moved* rows. Five words first:
   - *The price* of a result: the different cells in its pairs, plus the weight of the new rows without a partner or of the old rows without one, whichever is more. The weight of a row is the number of its filled cells, at least 1.
   - *The price in one step*: a whole column can get new values at once (all prices plus ten percent; 1, 2, 3 filled down). So here the column with the most different cells counts for three cells at the most. This price only counts when *it was one column*: more than three different cells stand there, and at least two of three of all different cells. When there is a
     name column, it must be this one, because else the names tell which row is which.
   - *Sorted*: only without a name column and with four or more moved rows. The old rows below the titles stand in the order of a column now, and did not before (10.2). Then equal old rows that all have a partner get these partners in the order of the sheet, because Excel keeps equal rows in their order. *Sure* stays with the row of the sheet.
   - *The limit*: the price `p` so far. When the rows are not sorted and no column names them, more is added: 2 for each of the first three moved rows, and 1 for each other one, but for these others not more than `p`. So `p + 2 * min(moved, 3) + min(max(moved - 3, 0), p)`.
   - *The limit in one step*: the same sum, with the price in one step so far as `p`, and with a name column too. There is none when the rows are sorted, or when the price so far is 0, because then nothing was typed.

   Then, in this order:
   - Every row with the old row of the same number: was it one column, and is its price in one step not above the limit in one step? Then this is the result, sure as in the condition of step 3, and the end.
   - Exactly one pair is not sure, and the old numbers of all others rise: this pair is dissolved. In the limit, the price without it takes the place of the price so far; what was added, and the limit in one step, stay as they are. One guess alone does not move a row. The old row went, and a new one came at another place.
   - *The cheapest way in order*: from the old list to the new one without moving a row (dynamic programming, from the bottom). A pair costs its different cells, an old row that goes and a new row that comes cost their weight. A pair is allowed when the rows are equal, or under the condition of step 3, or when both have the same name, and only when it costs less than its two rows alone.
     Of equally cheap ways the one with fewer different cells in its pairs, and then, seen from the top: the pair, then the row that goes, then the row that comes.
     First the equal rows at the top of both lists belong together, then the equal ones at the bottom. Between them `m` old and `n` new rows are left. Only ways near the straight line count: old row `i` and new row `j` of these, with `j - i` from `min(0, n - m) - w` to `max(0, n - m) + w`. `w` is the *bound*, but not more than 64.
     The bound is the limit. With a limit in one step it is the higher one of the two, plus the number of rows in the sheet: `max(limit, limit in one step) + rows`. When `m` times the width of this strip is more than 4,000,000, this point is left out.
   - This way is taken, and all its pairs are sure, when its price is not above the limit, or when it was one column and its price in one step is not above the limit in one step. Nothing was moved. One exception: a row with two filled cells or more that would go here and come there was moved, and the result stays as it was before this point.
8. **Or does every row stand where it stood?** The result is compared with the simplest one: every row belongs to the old row with the same number, sure as in the condition of step 3. The simplest one wins only when its price is lower. Why: a column that slid down by one looks to the other steps like many new rows.

Everything else is a new row, and old rows without a partner are gone.

**What this can do.** `trips.py --equal 20000 1` makes the hardest files: two to five columns with only a few different values, no name column, 8 to 60 rows, and one to six changes. Is every row at the right place of the file?

| 20,000 files each | Right |
|---|---|
| cells typed | 19,998 |
| cells typed, rows added | 19,986 |
| cells typed, rows deleted | 19,990 |
| a row deleted here, and its double added there. That is what a moved row looks like | 19,629 |
| all numbers of a column raised | 20,000 |
| the same, and two other cells typed | 19,999 |
| the same, and a row added | 19,994 |
| the same, and a row deleted | 19,999 |

When such a file is sorted, or some of its rows are moved, and then up to three cells are typed, nine of ten come out right (18,114 sorted, 18,428 with a block of rows moved, 17,760 with one row moved). Of the others some follow the sheet, because the program believes that nothing was moved, and
some have a change at a row that was equal, or nearly equal, to the right one. Nobody can know better: a row that had a double says nothing about which of the two it was. A warning says so (`equal-rows`, 10.6).

With a name column, 219,918 of 220,000 such files are right. In the others every row is whole and right, and one or two stand at another place.

In the program: [`rows.rs`](../crates/core/src/rows.rs).

---

## 9. What a changed cell becomes

**First the safety rule.** Is the value in the workbook exactly the value that we put there (same kind, same value)? Then the old field goes into the new file, byte for byte, with its quotes. The form of the cell does not count: a cell that somebody made bold,
or yellow, or shows with three decimals, is not changed.

Else the cell goes through the lists below, from the top. The first line that fits decides. When a text comes out that is the old text, the old field stays.
What 9.2 to 9.4 suggest goes through the same lists once more (9.7). Then come the points of 9.5.

### 9.1 What we know about the column

From all old texts of the column below the titles that are not empty:

| Fact | Meaning |
|---|---|
| `decimals` | for numbers with a fraction. Look at the plain numbers that are written with a point (7.00 is one): their most frequent count of decimals, when all have the same count or one of them ends with 0. Else 0: no zeros are added. No such number: the decimals of the form (chapter 4) |
| `whole` | 1250.00 or 1250? For whole numbers: the most frequent count of decimals among the numbers without a fraction. No such number: the decimals of the form |
| `most_places`, `biggest` | the most decimals, and the highest number without its sign |
| `holds_days` | a whole number from 18264 to 73415 stands in at least one of ten numbers (text column: of ten texts). These are the days from 1950 to 2100, as Excel counts them |
| `length`, `zeros` | codes with a fixed length. `zeros`: a text of digits begins with 0 and is longer than one sign. Without such a text: all texts of digits have the same length of five or more, and there are at least two of them (in a number column: ten, and no other numbers). Then `length` is the most frequent length of the texts of digits |
| `plus` | texts like `+447700900123` are there. *All*: no text of digits stands there without the sign. *Some*: one does |
| `mark`, `some_mark` | all texts begin with an apostrophe, or some |
| `plain`, `point`, `minus` | is there a text of digits or a plain number at all, a plain number with a point, a text that begins with `-` or `(`? In an empty column nothing is strange: all three are true |
| `brackets` | there are amounts like `(13.00)`, and no text begins with `-` |
| `comma`, `grouped` | amounts like `12,50` or `1.120,00`, and like `1,234.50`: the most frequent count of their decimals. `comma` only in text columns, and when these are more than the numbers with a point. `grouped` only without `comma`, and when no plain number is 1000 or more |
| `true_words` | the first of these pairs that the column has a word of: TRUE and FALSE, true and false, True and False |
| `date` | nine of ten texts look like days (month 1 to 12, day 1 to 31), all in one form: `2026-12-24`, `20261224` (from 1900 to 2099), or day and month with `.` `/` `-` and four digits of the year. Of the last kind also: do all have two digits for day and month? Of the last kind only when one of the two numbers is above 12 somewhere, and the other never |
| `years` | the first and the last year of these days |
| `western` | digits 0 to 9, and no Arabic or Persian ones |
| `equals` | a text begins with `=` |
| `hidden`, `edges` | at least one text in ten holds a sign that nobody sees, or begins or ends with white space |
| `usual` | the length that nine of ten codes have. A code is digits, with or without a `+` in front, or it is made of A to Z, digits and `: _ / . -`, with at least one digit and one letter or colon (`SKU-0014`, `08:30`). At least three, at least half of the texts, five signs or more. Only for the list (11.3) |
| `quoted`, `empty_quoted` | more than half of the fields that do not need quotes have them; more than half of the empty fields are `""` |

*The most frequent* always means, when two are equally frequent, the higher one.

### 9.2 A number

| | The number | Then | Why |
|---|---|---|---|
| 1 | 10^15 or more, or smaller than 10^-15 | asked `long` | Excel keeps 15 digits. The others are lost already |
| 2 | the cell shows a date | a whole day in a column of days like 2026-12-24, at most ten years before the first or behind the last one, and no title: **written**. Else asked `date` | Excel makes dates of `1-2`, `3/4`, `MARCH1`. Of `5/1/30` it makes 1930. And in a column with 1447-07-05 a day in 2026 is wrong, although it is the same day. The number itself is offered too when it is no day from 1950 to 2100 and the column has no days. In a number column it is even suggested when it is 1 or more: a price typed into a cell that was a date before |
| 3 | the cell shows a percentage | asked `percent`: 5% or 0.05 | |
| 4 | the cell is a **title** | another look: asked `form`. The old title could be this number (line 6): `twin`. A day from 1950 to 2100: `maybe-date`. Else **written** as it is: 2027, never 2027.00 | |
| 5 | in a text column: written plainly it is the old text | the old field | 42 is 42 |
| 6 | in a text column: the old text could be this number: without white space, hidden signs, currency signs and an apostrophe in front, with Arabic digits as 0 to 9, `(5)` as -5, `5 %` as 0.05, and then read twice, with the comma and with the point as the sign between thousands (007, 1E5, 1.10, +5, 1,234.50) | asked `twin`, the old text is suggested, also when the row is not sure | This is what "Convert to number" does to a whole column. One question for all cells of the column |
| 7 | the cell shows zeros in front (`00000`) | asked `form`, 00042 is suggested | |
| 8 | the cell shows something else than the number: a power, a fraction, a unit, nothing | asked `form` | The person sees `1.00E+05` and we would write 100000 |
| 9 | a whole number from 18264 to 73415 in a column without `holds_days`, and the old text is no number of this size (at most three times as high or low) | asked `maybe-date` | A date typed into a cell with a number form is only a number: 46380.00 |
| 10 | `mark` | asked `apostrophe`, `'0457` is suggested | |
| 11 | above zero, whole, and the column has `plus` | asked `plus`, +44... is suggested when all have it | Excel drops the sign |
| 12 | whole, not below zero, and shorter than `length` | asked `zeros`. With zeros is suggested when the column has them, else the number | Excel drops zeros in front |
| 13 | the column has `comma` | asked `comma`: 12,75 is suggested | |
| 14 | below zero with `brackets`; 1000 and more (without its sign) with `grouped` | asked `word`, (80.00) is suggested; asked `comma`, 3,950.50 is suggested | |
| 15 | 1.1 and 1.10 are two things here (`spelling`) | asked `spelling` | |
| 16 | a column of days with signs between the numbers (not like 20261224); or a text column without any plain number; or with none that has a decimal point or is below zero, while this one is | asked `word` | The dash of a phone number is gone, and only Excel knows it |
| 17 | more decimals than `most_places` (a column that goes in: its own, chapter 7; text column: than the cell shows; General: 15), or a fraction with 15 digits | asked `decimals`. Typed: all digits are suggested. A formula: the number rounded to `most_places`. Rounding to whole numbers, or as a cell in a text column shows it, is offered, never suggested. In a column with `decimals` 0 the rounded number has no zeros at its end | |
| 18 | in a number column with decimals: a whole number, more than ten times the highest | asked `far` | The point was forgotten: 1250 for 12.50. Also 1E5 |
| 19 | everything else | **written**: whole numbers with `whole` decimals, others with at least `decimals`, never fewer than the number has. In a text column with the decimals that the cell shows | |

Rounding is always done on the 15 digits, half goes away from zero (chapter 4, `rounded`). Of a formula, or of a number with 15 digits, lines 13 and 14 write only as many decimals as the column has.

### 9.3 A text

**A plain number as text in a number column is this number**, and goes through 9.2. That happens to a whole column when somebody gives it the form Text or uses "Text to Columns": the text 13.5 in the place of 13.50 is no change. When the number is the old one, but its text would be another one: asked `twin`.

| | The text | Then |
|---|---|---|
| 1 | holds a sign that nobody sees (direction marks, zero-width spaces, control characters, a hard space at an end), and neither the old text nor the column (`hidden`) has such signs | asked `hidden`, the text without them is suggested. In a number column at once in its form: 13.5 becomes 13.50 |
| 2 | Arabic or Persian digits and no letters, in a `western` column, and no title | asked `digits`, 0 to 9 is suggested |
| 3 | does not begin with an apostrophe, and the old text does, or all others do, or some do and the cell has the look `mark` (for a title only its old text counts) | asked `apostrophe`, with it is suggested |
| 4 | a title; or in a number column a word that the column has already, or `-0` | **written** |
| 5 | anything else in a number column | asked `word`. When it is a number after all (`12,50`, `1 250.00`), its plain form is offered, never suggested. `1,250` can be two things: nothing is offered |
| 6 | a number with a decimal point, the column has `comma`, and this text does not stand there already | asked `comma`, with the comma is suggested |
| 7 | the column holds days with signs between them (`date`, not like 20261224), and this text is none (2026-02-30 is none), or not in the order of the column, or a zero is missing, and it is no word that stands there already | asked `word`. The day in the form of the column is offered: 5.1.2026 becomes 05.01.2026 |
| 8 | begins with `=`, something stands behind it, and no other text begins so | asked `equals`: other programs could calculate it |
| 9 | everything else | **written** |

### 9.4 Everything else

| The cell | Then |
|---|---|
| empty | **written** as empty |
| TRUE or FALSE | in a column with these words, and no title: **written** in its spelling. Else asked `truth` |
| an error | asked `error`. The old text is suggested, a new row gets nothing |
| a formula without a result | asked `no-result`. LibreOffice and programs that write .xlsx themselves can do that **(K)** |
| a date as text (`t="d"`) | like line 2, without a number to offer |

### 9.5 After that

A text that would be written is looked at once more:

| | Then |
|---|---|
| the alphabet of the file does not have one of its letters (U+0000 is in none, or nobody could open the file again) | asked `letters`. The Persian yeh in an Arabic file: the Arabic one is offered. Never a question mark, never another letter without a word |
| the cell is empty now and lies in a merged area, but not in its first cell (top left) | asked `merged` |
| a title, and the sheet has a table ("Format as Table" fills empty titles and changes double ones) | asked `titles` |
| the result of a formula, and Excel calculates only by hand (`by_hand`) | asked `stale`. Always, because nobody can see whether F9 was pressed. **An old result is an old result, whatever else is wrong with it**: when the lists above have asked something else already, the question becomes `stale` all the same, their texts `new` and `form` stay as answers, and `keep` is suggested. Only questions without any text (`error`, `no-result`, `long`) stay what they are. The same in a new column that goes in |

**Values that moved without their row.** Somebody sorts one column without the others, or deletes a cell with "Shift cells up" **(K)**. No value is wrong, and still every price stands beside another order now. Nothing looks strange in any single cell, so whole columns are looked at.
A list in which only one column has something is left out: there a value is the whole row. For each column take the changed cells of the rows that have a partner, without the titles and without rows that are asked as a whole (10.1).

**Made to numbers and then sorted alone is still sorted alone.** Excel offers "Convert to Number" with a green triangle, and after it no value of the column is the same as before. So the values are compared *as they were*, on both sides, in the way chapter 8 does it for the rows: in a number column a text that is a plain number counts as this number, and in a text column a number
counts as the only text of the column that is this number. A cell that has only become a number, or a text, did not move and is not counted.

With three or more changed cells, all of them are asked `alone` when one of these is true:

| | | Example |
|---|---|---|
| a | the old and the new values are the same, only in another order | one column sorted |
| b | at least 4 of 5, and at least three, are not empty and hold the old value from the same number of rows above or below, 1 to 20 | cells inserted, all others pushed down |
| c | of the changed cells that are not empty now, at least 4 of 5, and at least three, hold a value that stood in one of the changed cells before (each as often as it was there), and at least half of these values are different | pushed at two places |
| d | at most ten deleted or inserted cells explain more than twice as many changed ones (`steps`) | one cell deleted among many equal words |
| e | some column has at least three changed cells, and every column of the whole list still has exactly its old values. Then all changed cells of all columns are asked, also with fewer than three | everything sorted but one column |

For **d** compare two lists: the old values of this column in the rows with a partner (except the titles and rows asked as a whole), in the old order, and what stands there now. The empty cells at the end of both do not count. `steps` is the smallest number of values that must be taken out or put in to make one list of the other, so a typed value costs two.
What stands in this column below the last row with a partner is added to the new list, once without it and once with it. The limit is `min((changed + added - 1) / 2, 10)`, rounded down.

*The old values* are suggested. So `keep` is offered for these rows also when the row was not sure, if at least half of its filled old cells are untouched. Four more things follow from it:

- a new row in which only such columns have something is a rest that was pushed below the list: `loose-row`;
- an emptied row that had only such values gets *the old row* as its suggestion (10.1);
- the answer `new` is what would have been written, or suggested, without this question: `0501234567` for 501234567 in a column of phone numbers, else the value as it is;
- old rows at the end of the list that had only such values, and are not in the sheet any more, are asked the same way. `Item::row` is then a number behind the last row of the sheet, so a window without a name for the row shows `old_row`.

`accidents.py` makes such accidents by chance: one column sorted, all but one sorted, cells deleted or inserted. Nine of ten were asked, and the suggested answers gave the old file back, byte for byte (the numbers are in 18.1). Written without a question were nearly only accidents that change one to four cells. They stand in the list.

### 9.6 The answers

| Answer | Writes |
|---|---|
| `keep` | the old text. Offered only when the row is **sure** (or for a `twin`, because the old text is the same number). Else a price of another order could come back |
| `new` | what stands in the workbook, plainly |
| `form` | the same in the form of its column, or what was probably meant |
| `empty` | nothing. Offered when `keep` is not |
| a text of the person | that text, when the alphabet has it |

An answer that the alphabet cannot write is not offered. The suggested answer stands first. In general it is `keep`, the harmless one. Where the list above says "is suggested", it is that one. When neither can be offered, nothing is suggested, and the person must choose. An error in a new row has only one answer, so `empty` is suggested.

After the suggested one they stand in the order `keep`, `new`, `form`, `empty`. A text that stands there already is left out. What `new` and `form` write:

| Kind | `new` | `form` |
|---|---|---|
| `error`, `no-result`, `long` | not offered: nobody wants it, or the digits are lost | |
| `truth` | TRUE or FALSE | |
| `date` | the number in the form of its column, only when line 2 says so | the day in the form of the column (`date`), else 2026-12-24. With a time: `2026-12-24 12:00`, seconds only when they are not 0. A time alone: `12:30` |
| `maybe-date` | the number in the form of its column | the day, as in `date` |
| `percent` | 0.05 | 5% |
| `twin`, `far`, `form` | the number in the form of its column; `twin` and `00000` as it is, without added zeros | `00000`: 00042, when it is whole and not below zero |
| `apostrophe` | without | with it |
| `plus`, `zeros`, `comma`, `word` for brackets | the number as it is | +44..., with zeros in front, 12,75 or 3,950.50, (80.00) with the decimals that the cell shows |
| `spelling` | the number as it is | with `most_places` decimals: 3.00 |
| `decimals` | all digits | rounded, line 17 |
| `word`, a number | the number in the form of its column | |
| `word`, a text | the text | in a number column: the number without spaces and hidden signs, a comma as a point (not before exactly three digits), in the form of the column. In a column of days: the day in its form, when the text is one in the order of the column or like 2026-1-5 |
| `hidden`, `digits` | the text | without the hidden signs, or with 0 to 9; a number in a number column in its form |
| `equals` | the text | |

**A day that exists:** the real calendar from the year 1700 on. Before that it is a Hijri year, and every month can have 30 days.

**The text of a day number:** rounded to whole seconds. From 61 (1 March 1900) on: that many days after 30 December 1899. 0 with a time: only the time. 1 to 60: none, because Excel counts a 29 February 1900 that never was.

*In the form of its column:* `whole` or `decimals` places, and never fewer than the number has. In a text column: the decimals that the cell shows.

One question for each kind and column. The person can answer all its cells at once, or one by one.

### 9.7 An answer never jumps over a question

Two things can be wrong at once. An invisible sign before `46380` in a column of prices: without the sign it is the number 46380, but typed like that it would have been asked about, because it is also the day 2026-12-24. So every text that 9.2 to 9.4 suggest goes through these lists once more, as if a person had typed it:

```text
first = the result of 9.2 to 9.4 for this cell
    written at once, or `keep` is suggested, or nothing: this is the result
text = the suggested text of first
up to 4 times:
    text is the old text: it stands
    then = the result of 9.2 to 9.4 for this text, typed (a cell with the look `mark` keeps it)
    then is a question that suggests no text:
        first, but with `keep` as the suggestion. When `form` was suggested, `form` becomes
        the `form` of then, if then is a `word` and has one, else text. End
    next = the text of then, or its suggested text
    next is text: it stands
    text = next
it did not stand after 4 times: first, but with `keep` as the suggestion. End
it stands:
    `form` was suggested: form = text
    `new` was suggested: it stays when text is still `new`, else `keep` is the suggestion
```

The kind of the question stays the first one. An invisible sign before `٠٥٠١٢٣٤٥٦٧` among phone numbers gives `0501234567` in one step, and an invisible sign before `12,75` among prices suggests nothing but the old value.

**The button always says what will be written.** For `hidden` it may say "without them" only when the text is the text of the cell without its invisible signs, and nothing else. In every other case the new text itself stands on it.

`5-decide.json` has 31 kinds of columns against 51 kinds of cells: 3,384 decisions, with their answers. `18-two-doubts.jsonl.gz` has 98 cases in which two things went wrong with one value or one column.

In the program: [`decide.rs`](../crates/core/src/decide.rs).

---

## 10. The result

### 10.1 Rows

| | Then |
|---|---|
| an old row that is still there | its fields, changed or not. It keeps its number of fields: a short row stays short, and gets longer only when something was typed behind it. It never gets empty fields at its end |
| an old row that was too long (it had a text behind the usual width), and now nothing stands there | the fields behind the usual width go too (not when a new column goes in). That is how a row with a comma without quotes is repaired in Excel: delete the cell, and the others move back into their columns |
| a new row | as many fields as most rows below the titles have, or more when something was typed behind them |
| an old row without a partner | gone, and named in the list |
| a new empty row between the others, or before a remark | asked `blank-row`, *left out* is suggested. Several together are one question |
| an old row in which every cell is empty now, and at least one of them was not | asked `emptied-row`: *left out* is suggested, an empty line, or the old row (this one only when the row is sure). When it had only a value that moved away (9.5): *the old row* is suggested |
| an old row in which one cell was deleted or inserted, and all cells behind it moved with it (`moved_by`, below) | asked `shifted-row`: *the old row* is suggested, or the row as it stands |
| a new row with a formula over an area: it has `:` or `[` in it (`=SUM(G2:G15)`, `[price]`). Or it was filled by such a formula that stands in a new row too (`=UNIQUE(C2:C15)` below the table) | asked `total-row`, *left out* is suggested |
| a new row below an empty one that stands behind the last old row; or above the titles; or exactly the titles once more, because another list was pasted with them; or with only values that were pushed out of their column (9.5); or nearly empty: one or two cells, and every old row below the titles has at least three times as many | asked `loose-row`, *left out* is suggested |
| a row that has something only in a new column, when this column goes in | as for a new row: `total-row` when one of these cells has a formula with `:` or `[`, else `loose-row`. While the column stays out: an empty row. Below the last row it is none, and no question |
| the titles do not stand on top any more: deleted, or sorted away | asked `head`: *back to the top* is suggested, that is, above the first line that is not empty. With the old order of the rows this question comes only when they are gone |

**One order of columns for the whole file** (`places`): the columns of the sheet from left to right, the old ones that are still there and the new ones that go in. Every field of every row stands at the place of its own column, below its own title. A row ends with its last field, and with the new columns that stand directly behind it.
What is missing before the end is an empty field. So a complete row gets one more field for a new column, a short row stays short, and gets longer only when it has a value further on. A new field that was left empty in an answer is no value. An empty line stays an empty line.

**`moved_by`.** Compare the old and the new values of the row, in the columns of the CSV, one by one. At least three cells must be different. Then for 1, 2, 3 columns to the left, and after that to the right: every cell behind the first changed one holds the old value of the cell that many columns further, and at least two of these cells are changed and not empty.
The first number that fits is the result. The row has no partner (its first cell moved too, so nothing stands where it stood)? Then the 20 old rows behind the partner of the row above are tried in the same way, those that are free, without the titles. The first that fits is its partner, sure.
No question when it repairs a row: the row had `n` fields more than usual, and the cells moved 1 to `n` columns to the left; or `n` fewer, and they moved 1 to `n` to the right.

**What a question shows as "now"** (`Item::now`): a cell as a person sees it, a day as a day, a percentage below 10^15 as a percentage, TRUE, an error by its name, every other number with all its digits. A whole row: its cells in the columns of the CSV with the separator between them, and behind them the filled ones of new columns that go in. An empty row: nothing. For an old row, `Item::old` is its old fields with the separator between them.
For `column`: `title (count)`. For `head`: `gone` or `moved`.

### 10.2 The order

`order = Old` is the normal case: **sorting in Excel does not touch the file.** Every row that the file has stays where it stands in the file: an old row, and also one that was added in Excel and written before (10.8). The list says "sorted by price. The file keeps its old order". `order = New` writes the rows as they
stand in the sheet. A person must ask for it.

**A new row goes directly behind the row below which it stands in the sheet.** In a list of invoices the row above says to which invoice a line belongs, and at the end of the file it would belong to another one. In two kinds of sheets the row above can be any other one: when they were
sorted by a column (below), or when more than half of the rows of the file have moved, which no single block can do. There the row above counts only when one of these is true, and else the new row goes to the end of the file, before the empty lines there, and its line in the list says so:

- the next row of the file below the new one in the sheet is the one that follows the row above in the file too. So the two still stand together, and the new one was put between them;
- the sheet was sorted by a column, and the new row and the row directly above it in the sheet, also when that is a new one, have the same value there (a number as a number, a text in small letters, and an empty cell is equal to none).

When the titles were sorted away and nothing stands above the new row, it goes to the end too. The added rows of the result stand in the order of the new file, and empty ones that stand together are one entry.

Moved are the rows outside of the longest rising part of the places that the rows have in the file (the fewest rows that somebody must have moved). An old row has its number as its place, and one that was written before stands behind the old row above it on the disk.

*Sorted by price* is said for the first column in which the old rows below the titles stand in order now, from low to high or from high to low, and did not before. The order: numbers by value, then texts in small letters by the numbers of their characters, then empty cells; from high to low the other way round. And in both directions an empty cell below any other one is in order, because Excel puts empty cells last.
The words of the list use it (there a text that is a plain number counts as a number, in every column), and one step of chapter 8 (step 7, *Sorted*; there the values count as we put them into the workbook). It never decides what is written in a cell.

### 10.3 While a question is open

`rest = Wait`: there is no new CSV at all. `rest = Stay`: everything clear is written, and

- **a row with an open question stays as it was, as a whole.** Its other changes wait too;
- a new row with an open question is not in the file yet. An emptied or shifted row (`emptied-row`, `shifted-row`) without an answer stays as it was, and nothing else waits for it;
- **while a new row waits, or an old one in doubt, no row is added and none is removed**, and every other row in doubt waits too. An old row is *in doubt* when it is not sure, or when none of its filled cells is still the old one, or, in a file with a name column (chapter 8), when it has another name now (the titles need no name).
  All this only when an old row is gone, or when a changed one is in doubt, also the waiting one. Else nothing can be mixed up, and the rest goes on.
  Why: somebody types a new code and a new price over one product, and the price becomes a date. For us that is one row less and one row more. If the old one went at once and the new one waited, the product would be missing in the file, and nobody would have decided that.
  Why the name: a sorted list of names with little else in it can look as if the names were typed anew. The old row 100006 is called 100002 then, the row 100006 further up counts as new and waits, and until the last answer 100006 would be missing in the file.
  Each of the rows that are not removed yet stands behind the old row that was before it;
- everything that waits is named in `waiting`.

After the last answer both ways give the same file.

### 10.4 Fields and line ends

- **Quotes** are needed when the text holds the separator, a quote, CR or LF, begins or ends with a space, or begins with `sep=`. In a file with one column all four separators count, or the next program finds two columns, and an empty field is written as `""`, or it is an empty line. The same for a row that has no field left, because its only column was deleted. An old empty line stays an empty line. Everywhere else: as most
  fields of the column that do not need quotes have it; when there are none, as in most columns. An empty field: as most empty fields of its column. Has it none: with quotes only when most columns have quotes, and this one has them too or says nothing.
- **A line break in a cell** is LF or CR LF: written as in the old text, in a new one as in most cells of the file that have one, else LF. A CR alone is no line break here but a sign that nobody sees: it is asked (9.3, line 1), and when the person keeps it, it stays a CR.
- **Line ends:** every old row keeps its own. New rows get the most frequent one (tie: CR LF, then CR, then LF). The old file has no line end at its end: the new one has none either, unless its last row is empty.
- A line `sep=;` stays.

### 10.5 The last check

Three questions, asked again about the finished file. It shares no code with the decisions, so a mistake there does not pass it. Anything wrong: `check-failed`, and nothing is written.

1. **Is something missing?** Every filled cell of the sheet, in a column that belongs to the file, is in its line, or its row was left out by an answer, or it waits. Every old row is in the new file exactly once, or in the list of removed rows. This comes first, also when the new file is the old one. (An empty text, and a field that
   an answer left empty, are no loss.)
2. **Is something wrong, or below the wrong title?** The new file is read again with chapters 2 and 3. Every row must have the texts that were meant, and every text that came from the workbook without an answer must be the value of its cell (the `0501234567` that `alone` offers counts as an answer): numbers in 15 digits, texts by letters, days counted back to their number, empty as empty.
   Which column the first field of a line belongs to, which the second, and so on, is counted here once more, for the whole file and not line by line.
3. **Does the list of changes tell the whole truth?** The new file is compared with the old one, field by field:
   - a different text stands in the list with exactly this new text, and every cell in the list is a different text. No cell twice;
   - an equal text has equal bytes too, quotes included (the only other case: a row that is now one empty field);
   - a row has more fields only when the last of them has a text, and fewer only when one of the lost ones had a text (and then it stands in the list);
   - the added rows are the lines without an old row, in their order. Rows answered *empty* are empty lines and are named as emptied rows;
   - with the old order the old rows stand in their old order;
   - when the list is completely empty and no column moved, the new file is byte for byte the old one.

`test_the_last_check_finds_mistakes` breaks the program on purpose in thirteen places, one at a time (a digit more, the next day, a lost quote, a lost letter, a lost new row, a lost value of a new column, an old row twice, an old row lost, a change that is not in the list, an empty field more, the last field lost, a field in the middle lost, two fields in each
other's place), and every one of these files is stopped.

What this check cannot see: whether a row of the sheet got its right old row (chapter 8). That is what the random trips are for (18.1).

### 10.6 Told without a question

| Notes | |
|---|---|
| `formulas` | n cells have formulas. The CSV gets their results |
| `hidden-rows` | n rows are hidden. They are in the file |
| `other-sheets` | n other sheets do not go into the CSV |
| `first-quotes`, `first-breaks`, `first-letters` | n fields are the first ones in this file with quotes, a line break, or letters beyond A to Z. Some programs cannot read that |

| Warnings | |
|---|---|
| `many-removed` | three rows and more than half of the table are gone, or ten rows and more than a fifth |
| `most-changed` | ten rows, more than half of the rows and more than half of the columns changed: perhaps another list was pasted over this one |
| `equal-rows` | rows were moved, the file keeps its old order, and n of the changed or removed rows had an exact double in the file (the same values in all columns, titles and empty rows do not count). Nobody can see which of the two it was |
| `copy-differs` | chapter 7 |

### 10.7 Answers after the next save

A person answers, works on, and saves again. Nothing is asked twice, and nothing old is used by mistake. An answer is kept with what it is about, and not with a place in the sheet: kind, column, number of the old row, and what the cell showed. For a new row: everything that stands in it, formulas as formulas. Only the cell of the question itself has its result too (behind the formula and U+0000): "leave it empty" was said about 13.3333 and not about the 7.13 that the same formula shows an hour later. A new column, and every question inside of it: the title of this column.
It counts again only for the same question about the same content, and only when it would write the same text. Two different answers about equal rows, or two new columns with the same title: asked again.

**The number of a column** (`Col`). The columns of the CSV have the numbers 1, 2, 3 in the vectors. A new column has the number of its place in the sheet, with a minus: -4 stands in D. With one kind of number for both, one answer would count for two cells: one in a new column B and one in column 2 of the CSV.

### 10.8 The save after a writing

The rules until here always compare the workbook with the CSV that was *opened*, because only for that one is it known which value was put into which cell. But after the first writing another CSV stands on the disk. A program that forgets this says "nothing changed" when somebody takes a change back, and with an open question it puts a row back to how it was opened, and with it a
change that is written already. So these rules lie on top (`17-second-save.jsonl.gz`):

1. **"Nothing changed" is only said when the new CSV has the same bytes as the one on the disk.** An empty list with other bytes is right in one case only: something stands in another order, the rows or the new columns. This is looked at each time. If it is something else, it is `check-failed`, and nothing is written.
2. **The list, the numbers and the button come from the comparison of the disk with the new CSV** (`since`). An old row is known by its number in the opened CSV, a row that was added in Excel by its contents, an old column by its number, a new one by its title, and the second new column with the same title by title and number.
   A change that was taken back in Excel is a change like every other.
3. With an open question the clear changes may be written (`rest = Stay`, 10.3), **but only when nothing goes back by itself.** Nothing at all is written while a question is open and one of these is true (`takes_back`):
   - a row that stands there only because a question is open would be another one than on the disk;
   - a row that was added and written before would be missing;
   - a column that was added and written before would be missing.
4. **"Keep" means what stands in the CSV now**, and the button shows this text. For a question about a whole row, "keep" is not offered when the row on the disk is not the opened one.
5. With every writing the numbers of the rows are kept, so that the comparison also works after a new start and after an undo. They belong to the CSV that was opened for this workbook. When they are missing or do not fit, nothing is guessed: the CSV counts as changed by somebody else.
6. **The order of the rows is read from the disk, not remembered.** Once the new order was written, the file has it, and the next save does not put the old one back.
7. **A row that was added in Excel and written keeps its place in the file**, like every old one (10.2). It is known by its contents. Of equal ones first those that stand below the same old row as on the disk, then the others in their order. So `since` also knows whether rows of the file change their places (`moves_rows`). With the old order they never do,
   and if they did, it would be `check-failed`. With the new order the window says it, and also with "Always write" nothing is written before somebody has seen it.

`csv` is `None` only with `Rest::Wait` and an open question. The CSV on the disk is not read by the rules of 10.1 to 10.7: they work with the untouched copy from the day when the workbook was made.

In the program: [`review.rs`](../crates/core/src/review.rs), [`answers.rs`](../crates/core/src/answers.rs), [`again.rs`](../crates/core/src/again.rs).

---

## 11. The list of changes

A person must see in ten seconds whether the list says what was done. So the list is about **things that the person knows** (the price of Example Two), not about cells (H3), and it puts first what nobody would expect.

### 11.1 The order

| | Group | Holds |
|---|---|---|
| 1 | Headline | `orders.csv: 3 cells changed, 1 row added, 1 row removed, 2 values are not clear`. Only what is not zero. Nothing at all: `nothing changed`, or `only the order of the rows is new` |
| 2 | Not clear, please decide | the open questions, one block for each kind and column. Then *Decided*: questions with an answer, and what the answer does |
| 3 | Wait for these answers | clear changes in rows with an open question, new rows that wait, old rows that a waiting row may replace |
| 4 | Look at these first | changes with something unusual (11.3) |
| 5 | Changed | all other cells |
| 6 | Added, Removed | whole rows |
| 7 | Order | `sorted by price, highest first. The file keeps its old order`, or how many rows stand in another place |
| 8 | Notes and warnings | 10.6 |

In the window the decided ones stand behind a link below the list ("Your answers: 3"), with what the CSV has, what Excel shows and what was answered. Each one can be asked again there. That is so too when nothing else is new: as long as an answer keeps something out of the CSV, the window never says "nothing changed".

### 11.2 How a row is called

Never only by its number, because the number changes with every sorting. Two columns are looked for:

- **the exact name**: the name column of chapter 8, in which every row is different: `order 100002`, `sku 0104`;
- **the name that a person knows**: the column of words with the most letters (at most 40 count for each text) in which at least 8 of 10 rows have a text, and 8 of 10 are different. More than half of the text must be letters, three on average, and no mail or web address: `Example Two`, `Cardamom coffee 250 g`. In a tie the first column counts.

Both are shown when they are two different columns: `order 100002 (Example Two), price: 0.99 → 13.50`. No such column: `row 3`. A column is called by its title (`Review::title`). When the title is empty or stands there twice, it is `column D`, with the letter that it has in Excel now. New columns that go in follow the same rule.

### 11.3 What comes first

| Reason | When |
|---|---|
| `title` | a title was changed |
| `empty` | the cell is empty now |
| `twice` | in the name column, or in a new row there: this name stands in two rows now. In a file without a name column and without equal rows: a new row is equal to another one |
| `zero` | a number is 0 now |
| `sign` | plus and minus changed |
| `high`, `low` | at least ten times as high, or a tenth or less, with the factor. Not for codes (`length`) |
| `length` | a code is longer or shorter than nine of ten others: a digit too much in a phone number or a barcode, `SKU-12` among `SKU-0014`, `8:45` among `08:30`. **Or it is a barcode where none belongs**: the scanner was read with the cursor in the wrong cell, and the stock 5 became `6281000012345`. This is a new text of 12 digits or more and nothing else (also with a minus in front), in a column of numbers, or in one that has at least three texts and none like this |
| `year` | a day more than ten years away from all others: 2206-01-05 |
| `space` | only white space is different |
| `edge` | begins or ends with white space, and the others here do not |
| `break` | a line break came in |
| `hidden` | the row or the column is hidden in Excel, so nobody saw the change |

These are no questions. They are written like the others. New rows have the reasons `twice`, `length`, `year` and `edge` too, and the window names the column of each: "Supplier phone: longer or shorter than the others here".

### 11.4 With 5 and with 5,000 changes

Up to 30 changed cells every one has its own line. From 31 on the list has **one line for each column**, and three examples below it. Nothing is hidden: the window still has all of them, with a search box.

What such a line can say, and when (at least 10 cells for the last three):

| | |
|---|---|
| `4,998 up, 0 down` | numbers |
| `41 were empty`, `2 are empty now` | |
| `all by 10 %`, `most by -0.50` | more than half of the numbers have the same step, as a percentage or as an amount. *All* only when it is true for every changed cell of the column |
| `open → sent, 212 times` | the column has at most three different changes |
| `"Riyadh" became "Jeddah", 40 times` | find and replace: the same whole words changed in more than half of the texts |

**The same step.** Only the pairs in which both texts are numbers count. A percentage is tried for each of the five highest old numbers (without their sign, not 0): `(new / old - 1) * 100`, rounded to two decimals. It fits a pair when `old * (1 + p / 100)`, rounded to the decimals of the new text, is the new number.
The amount is the most frequent `new - old`, rounded to the decimals of the longer one of the two. The one that fits more pairs is said, the percentage in a tie, and only when it fits more than half of them.

**The same words.** Only when no pair has two numbers. Leave out what is equal at the beginning and at the end of both texts, then put letters and digits back on both sides until whole words stand there. The most frequent pair is said when more than half of the texts have it and its old words are not empty.

A column with up to three changes needs no summary. Of new and removed rows 30 are shown, from 31 on the first three and the count. White space is made visible: `·` for a space at an end, `⏎` for a line break, `→` for a tab, and a sign that nobody sees stands there with its number, `<U+200F>`. So do the other line breaks of Unicode, U+0085, U+2028 and U+2029, because Excel shows nothing for them. A text with more than 60 characters is cut after 57, with `...` behind it. Would the old and the new text look the same then, both are cut in front instead, 20 characters before the first difference.

**Five changes**, as the program prints it (`11-changes.json`):

```text
orders.csv: 3 cells changed, 1 row added, 1 row removed
Look at these first:
    order 100002 (Example Two), price: 0.99 → 13.50   (14 times as high)
    order 100006 (Example Six), price: 19.90 → (empty)   (empty now)
Changed:
    order 100004, customer: Example Four → Example Nine
Added:
    row 9: 100020 | (empty) | Example New | (empty) | (empty) | (empty) | (empty) | (empty)
Removed:
    row 4: 100003 | 2026-02-11 | Example Three | 01632960103 | MARCH1 | 1 | 1250.00 | 8712345678903
```

**Five thousand changes.** All prices up by 10 percent, and three small accidents in between. All three stand on top:

```text
orders.csv: 5,000 cells changed
Decided:
  More than 10 times as high as any other number here
    order_no 100007, price: Excel has 12500   (177.15 stays)
Look at these first:
    order_no 100008, price: 160.36 → (empty)   (empty now)
Changed:
    order_no 100009, customer: Sample Three → Example Four
  price: 4,998 cells (4,998 up, 0 down, all by 10 %)
    order_no 100001, price: 194.89 → 214.38
    order_no 100002, price: 77.40 → 85.14
    order_no 100003, price: 176.21 → 193.83
```

**Two open questions, and "write what is clear":**

```text
orders.csv: 1 cell changed, 2 values are not clear
Not clear, please decide:
  Shorter than all others, perhaps a zero in front is lost
    order 100009 (Example Nine), phone: Excel has 7700900109   (open)
  Excel made a date of it
    order 100004 (Example Four), price: Excel has 2026-12-24   (open)
Wait for these answers, because half a row is a wrong row:
    order 100004 (Example Four), code: 1E5 → 1-4
    order 100009 (Example Nine): new row
Look at these first:
    order 100002 (Example Two), price: 0.99 → 99.00   (100 times as high)
```

The engine gives facts (`Groups`), never sentences. The window, the command line and the saved report make their own words from the same facts, in English and in Arabic.

In the program: [`changes.rs`](../crates/core/src/changes.rs).

---

## 12. What Excel alone would damage

Before Excel opens, the first window can say what a double click would have done to this file: `13 numbers would lose their zeros, 2 codes would become dates`. That is the one sentence that explains the tool, and it is about the file of the person who reads it.

`damage(table, region)` looks at every field alone and says what Excel would make of it when it opens the CSV itself and saves it again:

| Kind | Example, with an English (US) region |
|---|---|
| `zeros` | 007 becomes 7 |
| `plus` | +5 becomes 5 |
| `long` | 123456789012 becomes 1.23457E+11 |
| `date` | 1-2 becomes 2-Jan, MARCH1 becomes 1-Mar |
| `power` | 1E5 becomes 1.00E+05 |
| `trail` | 2.50 becomes 2.5 |
| `formula` | begins with `=` and would be calculated |
| `spaces` | ` 5` becomes 5 |
| for the whole file | `letters` (UTF-8 without a mark), `sep` (another separator than this Windows has, and no line `sep=`), `quotes` (some would go), `lines` (LF would become CR LF) |

The exact steps stand in `reference/damage.py` (110 lines: `general`, `alone`, `_date`), and `12-damage.json` holds what must come out.

**With `sep` no cell is counted**, and nothing is said about quotes. Excel splits the lines of a CSV only at the list separator of the region. With another one each line stands in one cell, and the 0104 at its beginning is no number any more. A list with commas on a PC with the region Germany is such a file.

The region (decimal sign, list separator, order of a date, its sign, the old alphabet) comes from Windows. There is no default: a list for the wrong region would be wrong.

**This list is calculated, not measured.** It knows the behaviour of Excel only from documentation and from experience. When it is not sure it says nothing, so the window writes "at least". Everybody with Excel for Windows can measure it:

1. Put the texts of `12-damage.json` into one CSV, one text in each line, with a number in front.
2. Open it in Excel with a double click, save it, close it.
3. Compare line by line. Every line where the list says something that Excel did not do is a mistake of the list, and we would like to [hear of it](https://github.com/Mabdelbaky1-lab/nomangle/issues/new?template=wrong-csv.yml).

In the program: [`damage.rs`](../crates/core/src/damage.rs).

---

## 13. Backup, writing, undo

Everything until here happens in memory. This chapter is the only one that changes a file, and its rule is an order of steps. Wherever it breaks off (error, power cut, end of the program):

1. the CSV is the complete old file or the complete new one, never half of one;
2. a complete copy of the old file exists before the new one gets its name;
3. what another program wrote into the CSV is never lost, also when it came in the last moment.

**Nothing is ever written into the CSV itself.** Always into a new file beside it, and then that one gets the name.

### 13.1 One writing

`desk` is the folder that NoMangle has for this CSV. `state.json` holds `last` (the SHA-256 that the CSV must have), `next` (what is being written now) and the list of backups.

| | Step | When it fails |
|---|---|---|
| 1 | Read the CSV. It must be `last`. (Is it `next`? Then the last writing was right after all: step 9 for that one, and go on.) The same as the new one: nothing to do. Else tidy up beside it, as at the next start | `csv-changed`; `csv-in-use` (it is there and cannot be read. When the last try has written exactly this: `not-read-again`); `csv-gone`. The name for the old file cannot be made free: `cannot-write` |
| 2 | Write `backup-0007.csv.tmp`, down to the disk, read it again, compare. Then it gets its name | `no-backup` |
| 3 | `state.json`: this backup, and `next`. Written the same way: new file, read again, then the name | `no-backup` |
| 4 | Write `<csv>.nomangle.tmp` beside the CSV, down to the disk, read it again, compare | `cannot-write` |
| 5 | Read the CSV once more: still the same? | `csv-changed`. It cannot be read: as in step 6 |
| 6 | **Swap**: the new file gets the name, the old one is called `<csv>.nomangle-old.tmp` | `csv-in-use`, after the old file has its name back. (An error, and the new one is there all the same: go on) |
| 7 | Read the CSV. Is it the new one? | `check-after`. It cannot be read: `not-read-again`, and `next` stays, so the same writing once more, or the next start, finds that all is well |
| 8 | Read the old file. Is it what step 5 has seen? If not, another program wrote in the last moment: its file gets the name back | `csv-changed`. It cannot be read: `not-read-again` |
| 9 | Remove the old file. `state.json`: `last` is the new one, `next` is empty | nothing: the CSV is right, and the next start tidies up |

What a break left under the name of a new file (`….tmp`) is removed before that file is written. After `cannot-write`, `csv-changed` and `csv-in-use` both names beside the CSV are free again,
and `next` is empty in `state.json`: this writing is over. Else the next start would take it for one that broke off, and a CSV that somebody has moved or deleted in the meantime would stand in its old place again, with its old content. `next` stays only after `csv-lost`, `check-after`, `not-read-again`, after a real break, and when a swap has failed and the CSV cannot be read behind it.

A swap that fails half way (on Windows: error 1177) leaves no file under the name of the CSV. The old file gets its name back **at once**, with its rights and its date. Only when that file is gone too, our copy is written, and it gets the name when it is complete. When neither works: `csv-lost`, with the path of the backup.

**The next start** looks at `next`. The CSV is `next`: we were finished, only the note was missing. The CSV is `last`: nothing has happened. There is no CSV: as above. It is something else: another program wrote it, and it is not touched. Files with `.nomangle` in the name are removed; when the old one holds something that is in no backup, it
becomes one first.

### 13.2 Backups and undo

- One backup before every writing. A file `backup-….csv` is always complete, and none is ever written over: the number is one more than the highest in `state.json`, and one that is taken all the same (the state was lost once) is skipped.
- **The very first one stays for ever, and the newest 20.** The first one is the file as it was before NoMangle touched it.
- Trying again after a failure makes no second copy: when the newest backup holds the same bytes as the CSV, it is this one, with a new `about`.
- Every backup is stored with its SHA-256. A backup that somebody has changed since is not brought back: `backup-changed`.
- **Undo** is a writing like every other, with all nine steps. So the undone file becomes a backup too, and undo a second time brings it back. The list of versions, the newest first, leaves out those that are the same as the CSV now. Without a number the first one of them comes back.
- After `check-after` nobody knows what stands there. The person can ask to put the old file back (`put_back`: the backup that is `last`). What stands there now becomes a backup first. When this is stopped too, for example because another program has the CSV open, `last` stays what it was: who asks again means the same file.
- *Remove all copies* deletes the folder of this CSV. Only on request.

### 13.3 On Windows

| Step | Call |
|---|---|
| new file | `CREATE_NEW`, write, `FlushFileBuffers` |
| swap | `ReplaceFileW(csv, new, old, 0)`, **always with a name for the old file**. It keeps the rights, the date of birth and the additional streams, also the mark of a download. Errors 1175 and 1176: nothing is renamed. 1177: the CSV is called `old` now |
| a name that must be free | `MoveFileExW` without `MOVEFILE_REPLACE_EXISTING` |
| `state.json` | `MoveFileExW` with `MOVEFILE_REPLACE_EXISTING` |

Errors 5, 32, 33, 1175, 1176 and 1224 are tried again every 100 ms for 3 seconds, because a virus scanner often holds a new file for a moment. After 1177 the old file gets its name back first, at once, and then it is tried again too. Both names beside the CSV end with `.tmp`, because OneDrive leaves such files alone.

**A CSV with a second name** (a hard link) is not swapped: the other name would keep the old content, and nobody would notice. The window says so and offers to save a second file.

**A network folder where a person may change files but not their rights** answers the swap with error 5. Windows would do it when it is told to ignore the rights, but then rights that only this CSV has would be lost without a word. So the list of rights of the CSV is compared with that of the new file beside it. Both are the same: nothing can be lost, and the swap is done like that.
They are different: nothing is swapped, and the window offers to save a second file.

**A folder that Windows keeps private.** The program from the Microsoft Store is a package. A file that a package makes below `AppData` goes to a place that only this package sees, and Windows deletes it together with the package. The CSV would be right for NoMangle, and for every other program it would be the old one. So the package asks Windows where the
new file beside the CSV really lies (`GetFinalPathNameByHandle`), before the swap. When that is another folder, the new file is taken away again, nothing is swapped, and a second file goes into the folder of NoMangle.

**Large and small letters.** For Windows `List.csv` and `list.csv` are one file nearly everywhere, and NoMangle compares paths like that. Linux makes folders on the same PC in which they are two. Then both are there, or only one of them, and that cannot be when they are one: so the disk decides, and each of them gets its own folder and its own lock.

**While Excel saves.** The workbook is read with all three permissions for other programs (read, write, delete). On a local disk Excel can then replace it at any moment, also while it is read.

**How it is tested:** the disk is a trait, so a test disk can break off before, in the middle of, or after each of its 17 steps, give an error there, lose the file in the swap, or let another program write in the last moment. `commit.py` does this for all 59 + 64 cases, and for every one of them it breaks the *next start* at every
step too. The program must give the same end, the same CSV and the same number of backups (`13-commit.json`).

In the program: [`desk.rs`](../crates/core/src/desk.rs).

---

## 14. Every message

The rules give codes and facts. The English sentences here are for the tests (`0-messages.json` has those of 14.1 and 14.2, and the kinds of 14.4 in their order). What a person reads in the window and in the terminal stands in `texts.csv`, in both languages: `no.` and the code, `note.` and the name, `why.` and the reason.

Every message says three things: what happened, that nothing was damaged, and what to do now.

### 14.1 The CSV cannot be opened

| Code | Message | What helps |
|---|---|---|
| `empty` | The file is empty. | Nothing. There is nothing to show |
| `too-big` | The file is bigger than 256 MB. | Split the file. Excel would not be fast enough either |
| `not-csv` | This is not a CSV file. It is {what} with the name of a CSV file. | Open it with its own program, or export the list again |
| `zero-bytes` | The file holds zero bytes, so it is not plain text. Or it is UTF-16 without the mark that says so. | Export it again as UTF-8 |
| `letters-broken` | The file says that it is {letters}, but line {line} is not. | Export it again, or choose the letters by hand |
| `letters-mixed` | The file mixes two kinds of letters. Most of it is UTF-8, line {line} is not. | Repair the line, or choose the letters by hand. Often two files were put together |
| `letters-not-exact` | With the letters {letters} the file would not come back byte for byte. Please choose other letters. | Choose other letters |
| `open-quote` | In line {line} a quote is opened and never closed. | Correct the line in a text editor, or export again. After an open quote nobody can say where a field ends |
| `too-many-rows` | The file has {rows} rows. A sheet in Excel holds 1,048,576. | Split the file. The other rows would not be shown, and they would be lost with the first save |
| `too-many-columns` | The file has {columns} columns. A sheet in Excel holds 16,384. | Split the file |
| `too-many-cells` | The file has {cells} cells. NoMangle stops at 30,000,000. | Split the file |
| `text-too-long` | The text in row {row}, column {column} is too long for one cell in Excel. | Shorten the text. Excel would cut it |

### 14.2 The workbook cannot be used

The CSV is not touched, and the work is still in the workbook.

| Code | Message | What helps |
|---|---|---|
| `newer-rules` | This file was opened with a newer version of NoMangle. Please use that version. | Use the newer version of NoMangle |
| `csv-changed` | Another program changed the CSV after it was opened. It is not touched. | Save your version as a second file, or open the CSV again |
| `not-xlsx` | The workbook has a password, or it was saved in another format than .xlsx. | In Excel: Save As, .xlsx, no password |
| `not-complete` | Excel has not finished saving the workbook. | It is tried again for 10 seconds without a word. Then: save again in Excel |
| `broken` | The workbook has a form that Excel does not write ({detail}). | Tried again like this too. Then: please report it, with the detail |
| `too-large` | The workbook is far larger than a table can be ({detail}). | Look for cells far away from the table that were filled by mistake |
| `other-file` | This workbook was made from another CSV file, or from an older state of this one. | Open the CSV again, and copy the changes over |
| `sheet-gone` | The sheet with the CSV was deleted from the workbook. | Ctrl+Z in Excel, then save again |
| `sheet-empty` | The sheet with the CSV is empty. | Ctrl+Z in Excel, then save again |
| `sheet-unknown` | The workbook lost the marks of NoMangle, and no sheet has exactly the titles of the CSV. | Open the CSV again, and copy the changes over |
| `marks-broken` | The marks of NoMangle in the workbook do not fit together ({detail}). | Ctrl+Z in Excel, then save again |
| `column-deleted` | A column was deleted: {columns}. | Ctrl+Z in Excel. Hide the column if it is in the way |
| `column-moved` | Columns stand in another order now. | Ctrl+Z in Excel, or move it back |
| `check-failed` | The finished CSV did not pass its own check ({detail}). This is a mistake in NoMangle. | Please report it. The file on the disk was not touched |

### 14.3 Writing stops

| Code | Message | What helps |
|---|---|---|
| `csv-changed` | Another program changed the CSV after it was opened. It is not touched. | Open the CSV again. The other version stays as it is |
| `csv-in-use` | Another program has the CSV open. The CSV is not touched. | Close the CSV in the other program, then try again |
| `csv-gone` | The CSV is not there any more. | Look where it went. The workbook and the backups are still there |
| `no-backup` | The backup could not be made, and without a backup nothing is written. | Is the disk full? |
| `cannot-write` | The new file could not be written into the folder of the CSV. The CSV is not touched. | Is the folder write-protected, or the disk full? |
| `csv-lost` | The CSV could not be put back in its place. The complete old file is in the backup. | *Put the old file back* tries it again. The file is in the folder of the backups |
| `check-after` | The CSV does not hold what was written. The backup has the old file. | *Bring back the version from before* (`put_back`) |
| `not-read-again` | The new CSV has its name, but it could not be read again just now. | *Try again* (`write` with the same bytes) looks once more |
| `nothing-to-undo` | There is nothing to undo. |  |
| `backup-changed` | This version was changed or removed after it was kept. It is not brought back. | Choose another version. The changed file is still in the folder |

In the program: [`refused.rs`](../crates/core/src/refused.rs).

### 14.4 The questions

In the order in which the window shows them. The suggested answer is only a suggestion: nothing is written before the person says yes to the whole list.

| Kind | Sentence | Suggested |
|---|---|---|
| `head` | The titles do not stand at the top any more | back to the top |
| `alone` | Only this column was sorted or pushed down, so its values stand beside other rows now | the old values |
| `column` | The CSV does not have this column | left out |
| `error` | Excel shows an error | the old text. In a new row: nothing |
| `no-result` | A formula without a result | the old text. In a new row: nothing |
| `stale` | Excel did not calculate again, so the result can be old | the old text |
| `long` | More than 15 digits: Excel has changed the last ones | the old text |
| `twin` | The same number, written in another way | the old text |
| `zeros` | Shorter than all others, perhaps a zero in front is lost | with zeros, when other codes have them. Else the number |
| `plus` | Other numbers here begin with +, and Excel drops this sign | with +, when all have it. Else nothing is suggested |
| `apostrophe` | Other values here begin with ', and Excel takes this sign away | with ' |
| `date` | Excel made a date of it | the old text. A price in a cell that was a date before: the price |
| `maybe-date` | This number looks like a date | the old text |
| `percent` | A percentage | the old text |
| `truth` | Excel made TRUE or FALSE of it | the old text |
| `form` | Excel shows something else than the number in the cell | the old text. 00042 when the cell shows it like that |
| `decimals` | More digits after the point than this column has | what was typed. Of a formula: rounded, as Excel shows it |
| `comma` | This column writes numbers with commas | with commas |
| `spelling` | 1.1 and 1.10 are two different things in this column | the old text |
| `digits` | Arabic digits, but this column has 0 to 9 | 0 to 9 |
| `far` | More than 10 times as high as any other number here | the old text |
| `word` | This does not fit to the column | the old text. (80.00) in a column with brackets |
| `hidden` | Holds a character that nobody sees | without the character |
| `equals` | Starts with =, and other programs could take it for a formula | the old text |
| `letters` | The alphabet of this file does not have one of these letters | the old text |
| `merged` | Cells were merged, and Excel keeps only the first value | the old text |
| `titles` | "Format as Table" changed the title | the old title |
| `shifted-row` | The cells of this row moved to the left or right, so its values stand below other titles now | the old row |
| `emptied-row` | Every cell of this row is empty now | left out. The old row, when only its one value moved away |
| `blank-row` | An empty row between the others | left out |
| `total-row` | This looks like a row with totals | left out |
| `loose-row` | This does not look like a row of the list | left out |

---

## 15. Every attack

258 attacks: a CSV, something that a person does in Excel, and what must come out. The expected result, *written*, *same*, *refused* or the kind of the question, was written by hand before the program ran, and so were the new files of the 60 whole ones. For 23 attacks the new text of the cell was written by hand too (`TEXTS` in `cases.py`).
The other new texts in the test file come from the Python program, and the two others have to agree with them. `reference/cases.py` holds them, and they are the test file `8-attacks.jsonl.gz`, together with 60 whole files that were written by hand too.

*Written* means: without a question, and the change stands in the list. *Same*: the file does not change. Where a question is asked, its kind stands behind it, and chapter 9 has the rule.

A second round has 98 more: two things are wrong with one value, two accidents happened to one column, or a barcode was read into the wrong cell. They stand in `reference/two_doubts.py` and in `18-two-doubts.jsonl.gz`.

### Typed into a column of numbers

| | What comes out | Why |
|---|---|---|
| a price | written (first in the list: high) | gets the two decimals of its column |
| the same price again | same | the value is the one that we put there, so the old bytes stay |
| a date | **asked** `date` | the cell shows 24-Dec or 12/24/26. Only a column of days like 2026-12-24 takes it |
| a date, the cell keeps its form | **asked** `maybe-date` | the sheet shows 46380.00 |
| a time | **asked** `date` | the cell shows 12:30 |
| a time, the cell keeps its form | **asked** `decimals` | 0.520833333333333 |
| a percentage with 17 zeros | **asked** `long` | more digits than Excel keeps |
| noon, the cell keeps its form | written | cannot be known: it is the number 0.5, and the sheet shows 0.50 too |
| 1-2 | **asked** `date` | Excel made 2 January of it |
| 1-2, the cell keeps its form | **asked** `maybe-date` | the sheet shows 46024.00, and no price here is like that |
| 1/2 | **asked** `date` | Excel made 2 January of it, or 1 February with another region |
| a price typed into a cell that Excel made a date before | **asked** `date` | 5.25 is suggested, though the cell shows 5-Jan |
| a price in cents there | **asked** `date` (first in the list: high) | 605.00 is suggested: nobody means the year 1901 |
| a high price among prices of this size | written | no question, though 46500 would also be a day in 2027 |
| a high price a little higher | written | 18900 stood there |
| the same number where 300 stood | **asked** `maybe-date` | far above the old price, and for Excel it is a day in 1954 |
| a date in whole numbers | **asked** `maybe-date` | 10 stood there, and 46380 is a day in 2026 |
| a percentage | **asked** `percent` | 5% or 0.05: both can be meant |
| a percentage, the cell keeps its form | written (first in the list: low) | the sheet shows 0.05 too |
| a currency | written | 5.00: the sign is only a form of the cell |
| TRUE | **asked** `truth` | no word that this column has |
| 1e5 | **asked** `form` | the cell shows 1.00E+05 |
| 1e5, the cell keeps its form | **asked** `far` | more than ten times the highest price |
| 00123 | written (first in the list: high) | a price has no zeros in front |
| 16 digits | **asked** `long` | Excel made the last digit 0 |
| more decimals than Excel keeps | **asked** `decimals` (first in the list: high) | 15 digits are there, the others are lost. All of the 15 are suggested, the number with two decimals is offered |
| three decimals | **asked** `decimals` (first in the list: high) | all digits are suggested, as they were typed |
| a decimal in whole numbers | **asked** `decimals` | every number here is whole. 2.5 or 3? |
| thousands separators | written (first in the list: high) | typed as 1,234.50, Excel makes the number 1234.5 of it |
| a decimal comma | **asked** `word` | Excel keeps it as text |
| spaces around it | written (first in the list: high) | Excel makes the number 13.5 of it |
| with a currency word | **asked** `word` | a text now. Every other value is a number |
| an error | **asked** `error` | nobody wants #N/A in a file |
| an Arabic digit | **asked** `digits` | 5 is suggested |
| pasted from a web page, with a hard space | **asked** `hidden` (first in the list: high) | 13.5 is suggested |
| a new word | **asked** `word` | perhaps a remark that belongs somewhere else |
| a word that the column has | written | "free" stands in another row already |
| the point was forgotten | **asked** `far` | 1250 where 12.50 was, and nothing else is above 20 |
| a whole number where 1.5, 2.25 and 3 stand | written | 6 and not 6.00 |
| a decimal there | written | 6.5 and not 6.50 |
| a whole number where 1.50, 2 and 3.25 stand | written | 6 and not 6.00 |
| emptied | written (first in the list: empty) | an empty cell is clear. It stands at the top of the list |
| zero | written (first in the list: zero) | a clear number. It stands at the top of the list |
| below zero | written (first in the list: sign) | a clear number. It stands at the top of the list |
| the column was made to Text, and 13.50 is the text 13.5 now | same | the same number, and in the form of the column it is the old text |
| a new price typed as text | written | 5.00, as if it was typed as a number |
| a day number typed as text | **asked** `maybe-date` | a text in a column of numbers goes through the same questions |
| the old price as text | same | the text 13.50 is the old text |
| a form with a unit | **asked** `form` | the cell shows 21.5 kg, and we would write 21.50 |
| a form with a currency | written (first in the list: high) | the sign is only a form of the cell |
| colours and brackets | written (first in the list: high) | only a form of the cell |
| a form that hides the number | **asked** `form` | the cell looks empty |
| a number like a date, where all are like that | written | 45000 km beside 45231 and 45800 |
| a zip code with a zero in front | **asked** `zeros` (first in the list: length) | all others have 5 digits. Excel made 2134 of it |
| a shorter number, only a few rows | written (first in the list: length) | eight rows are not enough for a question. It stands at the top of the list |
| a code with letters, and two of its digits are missing | written (first in the list: length) | a clear text. All others are longer, and the list says it |
| a time without its zero | written (first in the list: length) | what was typed is a clear time. All others are longer, and the list says it |

### Typed into a column of texts

| | What comes out | Why |
|---|---|---|
| 007 became 7 | **asked** `twin` | the same number in another form. 007 is suggested |
| 1E5 became 100000 | **asked** `twin` | the same number in another form. 1E5 is suggested |
| 1.10 became 1.1 | **asked** `twin` | the same number in another form. 1.10 is suggested |
| a phone column converted to numbers | **asked** `twin` | one question for the whole column |
| a new phone number, pasted as a number | **asked** `zeros` | 07700900199 is suggested |
| the same in a new row | **asked** `zeros` | there is no old text, but all others have 11 digits |
| a phone number that lost its plus sign | **asked** `plus` | +447700900199 is suggested |
| the same where some have no plus sign | **asked** `plus` | nothing is suggested |
| phones with a plus sign converted to numbers | **asked** `twin` | one question for the whole column, the old texts are suggested |
| a number where every text has a dash | **asked** `word` | Excel dropped the dash |
| a formula out of a phone number | **asked** `word` (note formulas) | pasted into a plain cell, Excel calculates it |
| a code typed again where every code begins with ' | **asked** `apostrophe` | Excel takes the first ' for itself. '0457 is suggested |
| a number pasted there | **asked** `apostrophe` | every code here begins with ' |
| the same number there | **asked** `twin` | '0456 is the same number, and it is suggested |
| 's-Hertogenbosch typed in another row | **asked** `apostrophe` | the form of the cell says that ' was typed |
| another city | written | a text among texts |
| an amount among amounts with thousands separators | **asked** `comma` | 3,950.50 is suggested |
| a small amount among them | written (first in the list: low) | 85.50 |
| a decimal among phone numbers | **asked** `word` | no other text there has a decimal point |
| an amount below zero where they stand in brackets | **asked** `word` | (80.00) is suggested |
| amounts in brackets converted to numbers | **asked** `twin` | (80.00) is -80. The old text is suggested |
| typed as text | written | typed into a cell with the form Text: exactly these letters |
| Arabic digits | **asked** `digits` | the keyboard of a Mac or phone writes them |
| a mark that nobody sees | **asked** `hidden` | comes along when a number is copied from a contact |
| the same, and one of twenty has such a mark already | **asked** `hidden` | one other does not make it right |
| a text with such a mark, changed a little | written | the old text has the mark already |
| a phone number with a digit too much | written (first in the list: length) | a clear text. It stands at the top of the list |
| 13 digits as a number | written | Excel keeps 15 digits, and all others here have 13 |
| 19 digits as a number | **asked** `long` | Excel made the last four digits 0 |
| a real date | written | this column has only dates like 2026-01-05 |
| a real date that the cell shows in the Hijri calendar | written | the same day, 2027-01-05 |
| a real date in a column with Hijri years | **asked** `date` | the column has days like 1447-07-05 |
| a Hijri day typed there | written | a day like the others |
| a year with two digits, 5/1/30 | **asked** `date` | Excel takes the last century from 30 on |
| a day far away, typed as text | written (first in the list: year) | a clear text. It stands at the top of the list |
| a date with a time | **asked** `date` | the column has days without a time |
| a date in another form, as text | **asked** `word` | every other text here is a day like 2026-01-05 |
| a real date in a day/month column | **asked** `date` | 05/01/2027 is offered |
| day and month in the wrong order | **asked** `word` | the column says month/day/year |
| the zeros of a day are missing | **asked** `word` | 05.01.2026 is offered |
| a day that does not exist, 2026-02-30 | **asked** `word` | Excel keeps it as text. A slip of the finger |
| the last day of a Hijri month | written | before the year 1700 every month can have 30 days |
| the zeros of a day are missing, 2026-1-5 | **asked** `word` | 2026-01-05 is offered |
| day and month in the wrong order, and one day is "unknown" | **asked** `word` | nine of ten days are enough to know the form |
| "unknown" typed once more | written | the column has this word already |
| day and month in the right order | written | the form of the column |
| a number among days | **asked** `word` | every other text there is a day |
| a price in a text column | written | 13.50, as the sheet shows it |
| more digits than the sheet shows | **asked** `decimals` | the sheet shows 13.46 |
| a real date among days like 20261224 | **asked** `date` | 20270105 is offered |
| a real date, nobody can tell day and month | **asked** `date` | offered as 2027-01-05 only |
| a code became a date | **asked** `date` | the cell shows 3-Jan where 1-3 was typed |
| a code became a date, in a plain cell | **asked** `maybe-date` | the cell shows 46025 where 1-3 was typed |
| a formula with VALUE() | **asked** `twin` (note formulas) | the result is the same number in another form |
| text that begins with = | **asked** `equals` | other programs would calculate it |
| quotes, separator and line break | written (first in the list: break) (note first-quotes, first-breaks) | a clear text. The field gets quotes |
| only a space | written (first in the list: space) (note first-quotes) | a space at the end is a clear text. Nobody sees it in the sheet, so the list shows a dot |
| a new text with a space at its end | written (first in the list: edge) (note first-quotes) | a clear text. The list shows the space as a dot |
| a decimal in a column with decimal commas | **asked** `comma` | 12,75 is suggested |
| a decimal point among decimal commas, typed as text | **asked** `comma` | 12.75 where all others have a comma. 12,75 is suggested |
| a formula in a column with decimal commas | **asked** `comma` (note formulas) | 1,45 is suggested |
| a number among versions | **asked** `spelling` | 3, 3.0 or 3.00? These are three different versions here |
| a percentage among percentages | **asked** `percent` | 50% is offered |
| TRUE among TRUE and FALSE | written | a word of this column |
| TRUE among true and false | written | written as true |
| TRUE among yes and no | **asked** `truth` | not a word of this column |
| a form with zeros in front | **asked** `form` | 00042 is suggested |
| a form with a power | **asked** `form` | the cell shows 1.23E+05 |
| half of the old text is bold now | same | the letters are the same |
| new text, half of it bold | written | both parts together are the text |
| a zero character | **asked** `hidden` | only the text without it is offered |
| a return sign alone | **asked** `hidden` | it is no line break here, and nobody sees it |
| a text that looks like an escape of Excel | written | \_x0041_ typed by a person stays \_x0041_ |

### Formulas

| | What comes out | Why |
|---|---|---|
| a result | written (first in the list: high) (note formulas) | the number, with the two decimals of its column |
| a result with more decimals | **asked** `decimals` (first in the list: high) (note formulas) | 14.45 is suggested, as Excel shows it |
| a result with decimals among whole numbers | **asked** `decimals` (note formulas) | the rounded 3 is offered, not suggested |
| an error | **asked** `error` (note formulas) | #DIV/0! does not belong into a file |
| no result | **asked** `no-result` (note formulas) | other programs save it like this |
| nothing | written (first in the list: empty) | the result is an empty text |
| a text | written (note formulas) | the text of the result |
| the same value as before | same (note formulas) | the old bytes stay |
| Excel calculates only by hand | **asked** `stale` (note formulas) | the result can be old |
| one formula fills a column | written (first in the list: high, low) (note formulas) | eight results |
| one formula fills a column, calculated by hand | **asked** `stale` (note formulas) | all eight can be old, not only the first |
| a new column with formulas, calculated by hand | **asked** `column`, `stale` | the results can be old there too |

### Rows

| | What comes out | Why |
|---|---|---|
| a row below | written | written below the old ones, in the forms of the columns |
| a second list pasted below, with its titles | **asked** `loose-row` | the titles once more. Left out is suggested |
| a row pasted twice, in a file without a name column | written (first in the list: twice) | no two rows were equal before |
| a row below, and its barcode has a digit less | written (first in the list: length) | a clear text. The list says it beside the row |
| a row in the middle | written | written where it stands in the sheet, because no old row has moved |
| a row deleted | written | named in the list |
| two rows swapped | written | the person wants the new order here |
| a row copied, its number not changed | written (first in the list: twice) | two rows with the same order number. It stands at the top of the list |
| sorted by price | same | the file keeps its order |
| sorted by price, and the person wants the new order | written | whole rows moved, every one with its own bytes |
| a new row in the middle, and two rows further down swapped | written | it stays below the row above it. At the end of the file it could belong to another invoice or product |
| sorted, changed and a new row | written | each change is found although the rows have moved |
| sorted together with the titles | same | the file keeps its order, so the titles are on top again |
| sorted together with the titles, and the person wants the new order | **asked** `head` | the titles would stand in the middle |
| only one column sorted | **asked** `alone` | the prices stand beside other orders now |
| only the order numbers sorted | **asked** `alone` | one question about the numbers, and not seven about all other columns. The old numbers are suggested |
| everything but the order numbers sorted | **asked** `alone` | the same mistake from the other side, and the same question |
| the numbers of two orders exchanged | written | two cells changed. Without the rule of chapter 8 it would be fourteen |
| cells inserted in one column, the others pushed down | **asked** `alone`, `loose-row` | every price stands one order lower |
| cells inserted at two places of one column | **asked** `alone`, `loose-row` | the values are the same ones, but in other rows and not all equally far away |
| cells deleted at two places of one column, the others move up | **asked** `alone` | two prices are gone, and six stand in another order now |
| duplicates removed in one column only | **asked** `alone` | from the first removed one on, every city stands in the wrong row |
| a cell deleted in a column with only three different words | **asked** `alone` | the words are the same ones everywhere, so only the pattern tells it: one deleted cell explains eight changes |
| one half of the table sorted, because Excel stops at an empty column | **asked** `alone` | every city and every address stands beside another shop now |
| two columns, the lower numbers pushed down by two rows | **asked** `alone`, `loose-row` | the prices stayed in their rows, so the numbers are what moved |
| numbers moved up, and an empty line stands in the middle | **asked** `alone` | the empty line does not hide that this column names the rows |
| all but one column sorted, and nothing names the rows | **asked** `alone` | every column has exactly its old values: nothing was typed, so every difference is asked |
| a cell deleted, the others of the row move to the left | **asked** `shifted-row` | the customer stands in the column with the dates |
| the first cell of a row deleted, the others move to the left | **asked** `shifted-row` | nothing stands where it stood, and it is found all the same |
| a cell inserted, the others of the row move to the right | **asked** `column`, `shifted-row` | the last value stands behind the last column |
| the same among nothing but words | **asked** `shifted-row` | every text fits to every column here, so nothing else would tell it |
| the last two values of a row moved by hand | written (first in the list: empty) | only one value moved. That can be meant |
| three values of a new row, the others empty | written | a new row need not be complete |
| a remark directly below the table | **asked** `loose-row` | one filled cell, where every order has eight |
| a formula dragged too far | **asked** `loose-row` (note formulas) | three new rows, and each has nothing but 0.00 |
| a total that names its cells one by one | **asked** `loose-row` (note formulas) | no area in the formula, but only two filled cells |
| another list pasted over the numbers | written (first in the list: high) (warning most-changed) | more than half of the rows and columns |
| the titles deleted | **asked** `head` | the next program would take the first order for the titles |
| a row above the titles | **asked** `loose-row` | the next program would take this row for the titles |
| a total | **asked** `total-row` (note formulas) | a sum of the rows is no order |
| a list of all customers below the table, made by one formula | **asked** `total-row` (note formulas) | three rows, and only the first one has the formula |
| a total below an empty row | **asked** `blank-row`, `total-row` (note formulas) | both stand outside the list |
| a remark below the table | **asked** `blank-row`, `loose-row` | it stands outside the list |
| an empty row in the middle | **asked** `blank-row` | many programs stop at an empty line |
| a row emptied, not deleted | **asked** `emptied-row` | Delete on the keyboard empties the cells and leaves the row. Which one was meant? |
| cells merged | **asked** `merged` | Excel keeps only the first value, the others are gone |
| one of three equal rows deleted | written | which one does not matter, they are equal |
| one of three equal rows changed | written | the other two keep their bytes |
| equal rows sorted | written | equal rows keep their order among themselves |
| sorted, and then one of two equal rows changed | written (warning equal-rows) | the file keeps its order, and nobody can see which of the two it was |
| the same, and the file takes the new order | written | every row stands where it stands in Excel |
| the same, not sorted | written | the other one did not change its place |
| another order in the place of an old one | **asked** `date` | the old price 0.99 is not offered: it belonged to another order |
| most rows deleted | written (warning many-removed) | a clear change with a warning above the list |
| all rows but the titles deleted | written (warning many-removed) | a clear change with a warning above the list |
| filled down over a filter | written (first in the list: hidden) (note hidden-rows) | rows 3 to 5 were hidden and changed too |
| a change in a hidden column | written (first in the list: hidden) | the person did not see it. It stands at the top of the list |
| a filter only | same (note hidden-rows) | hidden rows are still there |

### Columns

Two names below end with "when it is switched on": the rules for deleted and moved columns are ready and tested, and switched off. This version refuses both (chapter 7).

| | What comes out | Why |
|---|---|---|
| an empty column inserted | same | there is nothing in it to write |
| a filled column inserted | **asked** `column` | left out is suggested |
| the same, the person wants it | **asked** `column` | after the answer: every line gets one more field |
| a column added at the right | **asked** `column` | a remark, or a new column of the file? Left out is suggested |
| a remark far beside the table | **asked** `column` | it can only be left out |
| a new column with one value, far below the table | **asked** `column`, `loose-row` | two questions: does the column belong to the file, and does this row? Before, the value was lost without a word |
| the same, the column stays out | **asked** `column` | one question is enough |
| a new column with a sum below it | **asked** `column`, `total-row` | the column goes in, and the row with the sum is a question of its own |
| a new column beside empty rows only | **asked** `column` | it can only be left out |
| a day as the title of a new column, counted from 1904 | **asked** `column`, `date` | the question names the day that the sheet shows |
| a column deleted | **refused** `column-deleted` | perhaps only to see more of the others. A lost column is not noticed for weeks |
| a column moved | **refused** `column-moved` | the next program may count columns and not read titles |
| a column deleted, when it is switched on | written | after a question |
| a column moved, when it is switched on | written | after a question |
| a title changed | written (first in the list: title) | a clear change. It stands at the top of the list |
| the marks are lost, all titles are there | same | the titles say it as clearly |
| the marks are lost, and one title is a number | same | compared with the value that we put there: 0.50 is 0.5 in Excel |
| the marks are lost, two titles are equal | **refused** `sheet-unknown` | nobody can say which of the two is which |
| two equal titles, a change | written | the marks know the columns, titles are not needed |
| Format as Table filled the titles | **asked** `titles` | Excel invents Column1 for an empty title |

### Sheets and workbooks

| | What comes out | Why |
|---|---|---|
| the sheet renamed | same | the marks move with the sheet |
| a second sheet | same (note other-sheets) | it stays in the workbook |
| worked in a copy of the sheet | same (note other-sheets) (warning copy-differs) | only the first sheet counts, and a warning says so |
| the sheet deleted | **refused** `sheet-gone` | there is nothing to read |
| everything deleted | **refused** `sheet-empty` | this tool never makes a CSV empty |
| dates counted from 1904 | written | 2027-01-05 |
| the strict form | written | "Strict Open XML" in the list of Excel. Other names for the same things |
| numbers with 15 digits | written | 0.1+0.2 is saved as 0.30000000000000004 and is 0.3 |
| numbers with a power | written | 3E-1 in the file is 0.3 |
| the workbook of another CSV | **refused** `other-file` | saved over this one by mistake |

### Letters

| | What comes out | Why |
|---|---|---|
| Arabic in a Western file | **asked** `letters` | there is no place for these letters. Never a question mark |
| a Persian yeh in an Arabic file | **asked** `letters` | the Arabic yeh is offered |
| a smiley in an Arabic file | **asked** `letters` | there is no place for it. Only the old text or another one |
| a new Arabic name in an Arabic file | written | the alphabet has all its letters |
| the first Arabic name in a file with A to Z | written (note first-letters) | UTF-8. A note says that some programs cannot read it |
| UTF-16 | written | written in the same form, with its mark |

### Unusual CSV files

| | What comes out | Why |
|---|---|---|
| rows of different length | written | every old row keeps its number of fields |
| a new row where most rows are short | written | as many fields as most rows have |
| an empty first line | written | it stays, and the titles are found in the second one |
| no line end at the end | written | the new file has none either |
| mixed line ends | written | every old row keeps its own |
| only CR as line end | written | new rows get CR too |
| one column, new text with a semicolon | written (note first-quotes) | it gets quotes, or the next program finds two columns |
| one column, a cell emptied | **asked** `emptied-row` | an empty line, or a row that should be gone? |
| one column, the empty row stays | **asked** `emptied-row` (note first-quotes) | written as "", else the row is gone in the next program |
| the line sep=; | written (note first-quotes) | it stays the first line, and nobody sees it in the sheet |
| empty lines in the middle and at the end | written | they stay, also those that Excel cannot show |
| everything in quotes | written | new fields have them too |
| quotes only where they are needed | written | new fields have none |
| no titles, the first phone became a number | **asked** `twin` | the first row is no title here |
| no titles, a date typed into the first price | **asked** `maybe-date` | the first row is a row like all others here |
| no titles, the first price changed | written | 14.00 |
| no titles, everything sorted | written | and no question about titles |
| years as titles | written (first in the list: title) | 2027 and 5.00 |
| a date typed as a title over prices | **asked** `maybe-date` | the cell shows 46024, and for Excel this is 2 January 2026 |
| only titles, first rows typed | written | every column is empty, so every value is right |
| line breaks in fields | written (first in the list: break) | the new break has the same bytes as the old ones |
| something after the closing quote | written | no legal CSV. The field stays as it is |

---

## 16. What nobody can know

The workbook holds what Excel made of the typing, not the typing itself. In these cases the CSV can get a value that the person did not mean, and no rule can see it. **Every one of them stands in the list with its old and its new text**, many of them on top, and undo is there.

| | What happens | What helps |
|---|---|---|
| 1 | Noon (12:00) typed into a cell that keeps its form 0.00: the workbook holds 0.5, and 0.50 is written | the sheet shows 0.50 too, before the save. In the list: 12.50 → 0.50 |
| 2 | 5% typed into such a cell: 0.05 | `low` puts it on top |
| 3 | 0123 typed as a **new** number into a number column without a fixed length: 123 | columns with codes are text columns, there the zero stays |
| 4 | A wrong number that could be right: 13.50 for 15.30 | only the eyes of the person |
| 5 | 1/2 is 2 January in one region and 1 February in another. Only the finished date is in the workbook | the question shows the date as year, month, day |
| 6 | Numbers pasted into a column that was empty: 0501234567 was 501234567 before we see it. *Typed*, it keeps its zero, because the column has the form Text | the list. Later, when the column has codes, `zeros` asks |
| 7 | AutoCorrect: `(c)` becomes ©, `teh` becomes `the`. AutoComplete fills in the name from the row above | the list |
| 8 | Letters that look the same: Latin a and Cyrillic а; é as one or as two characters | the change stands in the list, but both texts look the same there |
| 9 | Results of links to other workbooks can be old | the note `formulas` |
| 10 | The person chooses a wrong answer | undo, and all versions |
| 11 | Digits of other scripts than Arabic and Persian (Devanagari, Thai) are letters for `digits` | only a missing question. What was typed is written |
| 12 | A small accident with one to four cells: a price dragged into the row below, two cells that changed places at the end of the list | it looks like normal work, and it stands in the list. With more cells it is asked (9.5) |
| 13 | A list with one column, or a tiny table, of nearly only equal rows: one row goes, and at the same time about half of the others are typed over. It can look as if only cells were typed. What stands in Excel is written, but a question can offer the old text of the row beside it, and untouched fields can get other quotes. Example: 14 values, `'7` and `#N/A` several times. One `'7` deleted, six others typed over, one value added. The `#N/A` behind the deleted one is asked about, with `'#N/A` as the suggestion | the question shows both texts. It is rare even among random tables (18.1) |

**Not tested, and not promised:** workbooks that another program than Excel has saved. The reader takes what is exact and refuses the rest, and every value goes through the same rules. But how such a program shows a date or a percentage is not known here.

---

## 17. The crates

The rules need these crates and no other one. Versions as in `Cargo.lock`:

| Crate | For | Watch out |
|---|---|---|
| `encoding_rs` 0.8.44 | letters | only the functions `..._without_replacement`: all others write another letter without a word. It writes no UTF-16. Its ten alphabets are those of `1-letters.json` |
| `zip` 9.10.1 | the .xlsx, both ways | only `deflate-flate2-zlib-rs`, no other packing. What it leaves to us stands in chapter 6 |
| `quick-xml` 0.43.0 | reading the parts | one text comes in several pieces (chapter 6) |
| `sha2` 0.11.3 | fingerprints | |
| `serde` 1.0.230, `serde_json` 1.0.157 | the note, the layout, `state.json`, the test files | |
| `calamine` 0.41.0, `csv` 1.4.0 | tests only | two other readers: do they find in our workbook, and in our new CSV, what we meant? |

**Not in the program, on purpose:**

- `csv`: gives fields without their quotes, and rows without their line ends. Those are what we promise to keep.
- `rust_xlsxwriter`: no way found to make a defined name *hidden*, and the seven parts of our workbook are little to write. With it, any update could change what Excel gets to see.
- `calamine`: made to read any workbook somehow. We need the opposite, a reader that refuses. It does not show hidden rows and columns.
- `chardetng`: guesses from the frequency of letters. A CSV with 40 names is too short for it, and nobody can say why it decided.

One struct `Limits` holds all limits, so that tests run with small ones. One trait `Disk` stands for the disk. The whole crate forbids `unsafe` (`#![forbid(unsafe_code)]`).

---

## 18. The proof

### 18.1 The programs

They need Python 3.9 or newer, and nothing else. `cd reference`, then `python3 -I` and the name. The last column is what came out on 25 December 2026:

| Program | Does | Result |
|---|---|---|
| `cases.py` | the attacks of chapter 15 | 258 attacks, 60 whole files and 24 second saves: 0 different from what was written by hand |
| `two_doubts.py` | the second round of attacks: two things wrong at once | 98 cases, 0 different |
| `odd_books.py` | workbooks that no Excel writes: bombs, broken XML, wrong places | 133 workbooks, 0 with another verdict |
| `commit.py` | breaks off the writing at every step, and the next start too | 59 and 64 cases, 0 wrong |
| `trips.py 20000 7` | random tables and random work, compared with a simple model that does not use the rules | 100,000 trips (the numbers 7 to 11 at the end): one came out differently. It is a table of three rows, two of them equal (chapter 16) |
| `trips.py --columns 20000 7` | the same, with columns that come, go and move | 20,000 trips, 0 different |
| `accidents.py 8000 1` | random tables, and values that move without their row or column (9.5, `shifted-row`) | see below |
| `books.py 5000 7 books.gz` | random work and random answers in whole workbooks, for the third program (18.3). With `--damaged`: small damage inside the XML | 5,000 and 5,000: the third program says the same about each one |
| `second_save.py 6000 1` | random days of work, each with up to five saves: does the list say everything that is new, and does nothing that is written go back by itself (10.8)? | 79,893 results, 0 wrong |
| `test_reference.py` | everything together, in a minute | 30 tests, all right |
| `make_vectors.py` | writes the test files 0 to 18. `tests/vectors.py` makes them in another folder and compares, so the Python program cannot drift away from the files | the same bytes each time |

`nomangle.py` does the rules from the command line: `open`, `back` and `check`. It is there for tests and makes no backup.

**The accidents** (4,652 files in which more than two cells moved):

| What came out | Files |
|---|---|
| asked, and the suggested answers give the old file back, byte for byte | 4,280 |
| asked, but empty lines are gone, or a row still needs an answer | 80 |
| asked, and one old row is named as removed | 24 |
| another question of the list | 42 |
| nothing is different: only equal values changed places | 31 |
| **written without a question**, one to four changes in the list | 191 |
| **written without a question**, five or more changes | 4 |

And of 6,745 files with normal work (`accidents.py --work 8000 1`: a word filled down, a column with new prices, rows deleted and added, sorted and then changed) 8 were asked about a move that never was.

### 18.2 The test files

[`vectors/README.md`](../vectors/README.md) has the form of every file, how many cases it holds and what it proves. A Rust test reads each of them:

| File | What it checks |
|---|---|
| `1-letters.json` | `find_kind`, `find_letters`, `decode`, `encode` |
| `2-fields.json` | `find_separator`, `read_rows`, `text_of` |
| `3-cells.json` | `Table::open`, `cells_of`, `right_to_left`, `sheet_name` |
| `4-numbers.json` | `as_number`, `number_text`, `rounded`, `look_of`, `plain_text` |
| `5-decide.json` | `Facts::of`, `decide`, `options_of` |
| `6-rows.json` | `match_rows` |
| `7-reader.json` | `Workbook::open`, `Workbook::sheet` |
| `8-attacks.jsonl.gz`, `9-real-excel.json`, `10-generated.jsonl.gz`, `18-two-doubts.jsonl.gz` | `Review::new`, `Review::result` |
| `11-changes.json` | `groups` |
| `12-damage.json` | `alone` |
| `13-commit.json` | `Desk` with a test disk |
| `14-layout.json` | `layout_of`, `layout_key` |
| `15-answers.jsonl.gz` | `remember`, `answers_again` |
| `16-books.jsonl.gz` | everything from `Workbook::open` to `Review::result` |
| `17-second-save.jsonl.gz` | `since`, `Review::standing` |

### 18.3 The third program

[`vectors/check.mjs`](../vectors/check.mjs) does the rules of chapters 2 to 4, 6 to 10 and 11.3 once more in JavaScript: 1,300 lines, no packages. It was written from this text. `node check.mjs` runs through the test files 1 to 10, 16 and 18, and `node check.mjs more.gz` through any other file that `make_vectors.py --more` or `books.py` has made. On 25 December 2026 these were
20,000 random files, 5,000 whole workbooks and 5,000 with damage inside: no difference, down to the last question.

**Not in it:** writing the workbook (5), the last check (10.5), answers after the next save (10.7), the save after a writing (10.8), the list in groups (11.1, 11.2, 11.4), damage (12), backup and writing (13).

The three programs have the same author. So they find slips, and places where this text says too little. They do not find a wrong idea that all of them share. That is what the real Excel is for: everything marked **(K)** in this text is known from documents and was not tried yet, and [TESTED.md](TESTED.md) says what was, and on which day.
