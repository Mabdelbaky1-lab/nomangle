<p align="center"><img src="docs/pictures/icon.svg" width="88" height="88" alt=""></p>

<h1 align="center">NoMangle</h1>

<p align="center"><b>Edit a CSV in Excel. Only your changes go into the file.</b></p>

<p align="center">English · <a href="README.ar.md">العربية</a></p>

With its usual settings, Excel changes a CSV the moment it opens it: the code `0104` becomes `104`, the barcode `2000000001041` becomes `2E+12`, the size `1-2` becomes a date. Press save, and all of that is in your file.

A CSV is the plain list that a shop, a bank or an accounting program exports. NoMangle opens it in your own Excel with every value as it is. You work and save as always. Then a list shows what you changed, and only that goes back into the CSV. Everything else stays the same, byte for byte.

**It never** writes without a copy of the old file, never guesses when something is not clear, and never goes online. [The whole list](#what-it-never-does)

**[Download nomangle.exe](https://github.com/Mabdelbaky1-lab/nomangle/releases/latest/download/nomangle.exe)** for Windows 10 and 11. One file, free, nothing to install. It needs Excel or LibreOffice on the PC. The first window has a button **Try it with a sample**, and none of your files is touched.

> [!NOTE]
> The file is not signed yet, so Windows may say "Windows protected your PC" at the first start. Click **More info**, then **Run anyway**. Do this only with the file from this page; you can [check it](#check-the-download) before that. Some PCs with Windows 11 have a stricter guard, Smart App Control, and it knows no exception. Please do not switch it off for NoMangle.

<p align="center"><img src="docs/pictures/main-en.png" width="820" alt="A price list is open in LibreOffice. In front of it a window of NoMangle says: 2 cells changed, nothing is written yet. The list shows the row, the name, the column, the old and the new value."></p>
<p align="center"><sub>The finished program on a real Windows, in front of the sample list in LibreOffice.</sub></p>

## One price changed

The [sample list](sample/sample-products.csv) of an invented shop has 31 lines. The price of one product goes from 13.50 to 14.

**With NoMangle, 1 line of the file is different. With Excel alone, all 31 are**, and at least 120 other cells have changed by themselves. This is what happens to the product with the new price:

| | In the file | With NoMangle | With Excel alone |
|---|---|---|---|
| SKU | `"0104"` | `"0104"` | `104` |
| Name | `"Cardamom coffee 250 g"` | `"Cardamom coffee 250 g"` | `Cardamom coffee 250 g` |
| Barcode | `"2000000001041"` | `"2000000001041"` | `2E+12` |
| **Price** | `"13.50"` | **`"14.00"`** | `14` |
| Supplier phone | `"07700900109"` | `"07700900109"` | `7700900109` |
| Line ends | LF | LF | CRLF |

The files: [with NoMangle](compare/with-nomangle.csv), [with Excel alone](compare/excel-alone.calculated.csv). The last column is calculated for an Excel with usual settings and the region United States, from Microsoft's pages about [zeros and long numbers](https://support.microsoft.com/en-us/office/keeping-leading-zeros-and-large-numbers-1bf7b935-36e1-4985-842f-5dfa51f85fe7), [dates](https://support.microsoft.com/en-us/office/stop-automatically-changing-numbers-to-dates-452bd2db-cc96-47d1-81e4-72cec11c4ed8) and [what goes into a CSV](https://support.microsoft.com/en-us/excel/excel-formatting-and-features-that-are-not-transferred-to-other-file-formats). Try it yourself: open the sample with a double click, type 14 into E5, save, and look at the file in Notepad.

## What you get

### Every change, before it is written

<p align="center"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/pictures/changed-300-en-dark.png"><img src="docs/pictures/changed-300-en-light.png" width="720" alt="The window lists 300 changed prices. On top, under Look at these first: a price that is 100 times as high, one that is empty now, one that is 0 now."></picture></p>

What looks wrong comes first: a price that is 100 times as high, a cell that is empty now, a code that exists twice, a change in a hidden row. One line sums up the rest: 298 prices up, most by 5 percent. Nothing goes into the CSV before you say so. For a file you trust, you can switch this window off. It still comes when something is not clear or looks wrong.

### Questions instead of guesses

<p align="center"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/pictures/ask-en-dark.png"><img src="docs/pictures/ask-en-light.png" width="500" alt="A question: Excel made a date of this number. The answers: keep 14.00, write 2026-05-14, type it again in Excel."></picture></p>

Type `14-5` into a price, and Excel makes a date of it. NoMangle notices and asks. Until you decide, the file keeps its old value. [How it decides](docs/RULES.md) stands on one page, with examples.

### Your order, or the order of the file

Sort and filter in Excel as you like. The rows of the CSV stay where they are, unless you want the new order there too. Shops need this: Shopify [warns](https://help.shopify.com/en/manual/products/import-export/export-products) that a sorted product file can lose the link between a product and its variants or pictures.

### The list looks as you left it

A CSV cannot store the width of a column. NoMangle remembers it for you, together with hidden columns and the fixed first row, and shows the file like that the next time.

### A way back, always

Before each writing, the old file is kept, and the copy is read to be sure. You can bring back each of the last 20 versions and the very first one, and take that step back as well. The copies lie in one folder on your PC, and you can delete them for each file.

### What Excel alone would do to your file

<p align="center"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/pictures/damage-en-dark.png"><img src="docs/pictures/damage-en-light.png" width="680" alt="A list for one file: zeros in front are lost in 614 cells, zeros at the end in 402, long numbers lose their last digits in 230, codes become dates in 31, codes become powers of ten in 7."></picture></p>

For each CSV you see how many cells at least would have changed by themselves, and which ones. The number is calculated from what Microsoft writes about Excel. What is not certain is not counted.

It is not only shops. A [study from 2016](https://doi.org/10.1186/s13059-016-1044-7) found gene names turned into dates or numbers in about a fifth of the papers that came with lists of genes in Excel, and some genes [got new names](https://blog.genenames.org/newsletters/2020/08/28/Summer_newsletter/) because of that. Try it with a [list of genes](sample/sample-genes.csv).

### English and Arabic

Every window, in both languages and in the right direction. A sheet with Arabic titles starts on the right. Files in the old Arabic encoding of Windows are read, and written back in the same encoding.

## How it works

1. You right-click a CSV and choose **Edit with NoMangle** (on Windows 11 under **Show more options**). NoMangle reads the file and makes an Excel file from it, in its own folder. Codes, barcodes and phone numbers become text. Prices and amounts stay numbers, so that sums and filters work.
2. You work in this Excel file. NoMangle waits until you save.
3. It compares every cell with the value that it put there. **The old text of a cell is used again only if the Excel file still holds exactly that value.** Anything else is your change, or a question to you.
4. After your OK it keeps the old file, writes the new one next to it, swaps the two in one step and reads the result again.

## What it changes on your PC

| What | Where | How it goes away |
|---|---|---|
| One folder with the Excel files you work in and the earlier versions of your CSV files | `%USERPROFILE%\NoMangle` | delete it |
| Two entries for CSV files, only for you: **Edit with NoMangle** in the right-click menu, and NoMangle among the other apps under **Open with**. The tick for them can be taken out at the first start | `HKEY_CURRENT_USER\Software\Classes`: `SystemFileAssociations\.csv\shell\NoMangle` and `Applications\nomangle.exe` | `nomangle remove` |
| For the moment of writing: a second file next to your CSV | the folder of the CSV | by itself |

## What it never does

- It never writes without a copy of the old file.
- It never writes a value that is not clear. It asks.
- It never writes over the changes of somebody else. If the CSV was changed in the meantime, both versions stay.
- It never opens half a file.
- It never goes online. No account, no statistics, no search for updates.
- It never puts anything into Excel. No add-in, no macro.
- It never changes which program opens a CSV with a double click.
- It never asks for administrator rights.
- It never keeps running when your work is done.

[A test](tests/windows/exe.py) reads which functions of Windows the finished `nomangle.exe` uses, and in the version from the Microsoft Store also the library behind the right-click menu. If one of them is for the network, or for reaching into other programs, there is no release.

## What it cannot do

- An Excel sheet ends after 1,048,576 rows and 16,384 columns, and a cell after 32,767 characters or 253 line breaks. A CSV with more than that is not opened, and neither is one of more than 256 MB or 30 million values.
- A CSV holds only values. Colours, a second sheet and formulas stay in the Excel file; the CSV gets the result of a formula.
- A file with a broken quotation mark, or with two encodings mixed, is not opened. You see the line, so that you can correct it.
- Two rare kinds of files are not replaced, because something would get lost without a word: a CSV with permissions of its own in a network folder, and a CSV with a second name (a hard link). NoMangle says so and offers to save your version as a second file.
- It adds a short step to your work, and it does not make Excel faster.
- Some mistakes no program can see, because Excel keeps only what it made of your typing. In a price with two decimals `12:00` becomes 0.50 and `5%` becomes 0.05. A new `0123` in a column of plain numbers loses its zero. And 15.30 in the place of 13.50 looks like any other price. Each of them stands in the list before anything is written, unless you have switched the list off for this file. [More of these](docs/RULES.md#what-nobody-can-know)
- Version 1 is for Windows.

## Tested with

| Program | Date | What | Result |
|---|---|---|---|
| Excel 2611 on a PC with Windows 11 Pro | 26 December 2026 | version 1.0.0 shortly before its release, by hand: 12 steps with invented files | 11 right at once. In one step a question was hard to find, and it has a button of its own now |
| Excel 16.118.1 for Mac | 24 December 2026 | the rules, with a first version in Python: five files, 152 steps typed and saved in the real Excel | 152 right |
| LibreOffice 26.8.4.1 on Windows Server 2025 and 2022 | 27 December 2026 | version 1.1.0: open, change, save, write and take back, in both languages | every CSV right, byte for byte |
| A script that saves as Excel does, on the same two | 27 December 2026 | version 1.1.0: ten days with at least 104 saves each, and 26 bad moments | every CSV right, and never an error for the script |

**Not tested yet:** what is new in version 1.1.0, by hand with Excel, a PC with Windows 10, an Excel in Arabic, network drives on a real server. [Every test with its day](docs/TESTED.md)

How the program is tested:

- **What the real Excel saved** is part of the tests: 16 workbooks, each with the CSV and the list of changes that must come out of it.
- **318 attacks** on the rules, 98 more with two things wrong at once, and 133 workbooks that no Excel would write.
- **6,800 random tables** with random work in them. The result must be the same as on a simple copy of the table, made in another way.
- **Writing breaks off** at every step on the disk, in 59 ways, and in 64 more while another program writes too. The CSV is always one complete file, and nothing of the other program is lost.
- **Three programs must agree**: this one, its [first version in Python](reference), and a [third one in JavaScript](vectors/check.mjs) that was written from the text of the [rules](docs/core.md).
- **On a real Windows** a script saves files in the ways that Excel does while NoMangle reads them, and it must never get an error. With LibreOffice [three people](tests/windows/three_people.py) do their work: ten new prices, a sorted list with one change taken back, and a CSV that another program changes in the meantime. A picture is taken of every window in both languages, light and dark, and every text must fit.

## Other ways

| | Good for | But |
|---|---|---|
| Excel, double click | a quick look | saving writes the whole file new. In Microsoft 365 and Excel 2024 you can [switch off some of the conversions](https://support.microsoft.com/en-us/excel/set-automatic-data-conversions); quotation marks still go |
| Excel, **Data**, **From Text/CSV** | reading: each column can be text | saving as CSV writes the whole file new |
| LibreOffice Calc | free; asks for encoding, separator and [the type of each column](https://help.libreoffice.org/latest/en-US/text/shared/00/00000208.html) | you choose again for each file, and saving writes the whole file new |
| Google Sheets | working together | the file leaves your PC, and the download is a new file |
| An extension for VS Code, for example [CSV](https://marketplace.visualstudio.com/items?itemName=ReprEng.csv), which says that it keeps quotation marks and line ends | programmers | it is not Excel |
| Repair afterwards, for example [csvscar](https://github.com/hassaanop-commits/csvscar) or [Unmangle](https://github.com/Vineet-Tripathi21/Unmangle) | a file that is already damaged | digits that are gone are not in the file any more |

From the pages of these programs, read on 25 December 2026. They were not tested for this table.

## For projects in Git

Somebody changes one price of your project in Excel. With NoMangle, `git diff` shows one line:

```diff
-"0104","Cardamom coffee 250 g","250 g","2000000001041","13.50","120","07700900109"
+"0104","Cardamom coffee 250 g","250 g","2000000001041","14.00","120","07700900109"
```

`check` shows what Excel alone would do to a file. It only reads:

```
> nomangle check sample-products.csv
sample-products.csv: 31 rows, 7 columns, UTF-8, comma, every value in quotation marks, line ends LF
sample-products.csv: Excel alone would change at least 121 cells
Zeros in front are lost: 59, for example 0101 -> 101 (row 2, column SKU)
Long numbers lose their last digits: 30, for example 2000000001010 -> 2E+12 (row 2, column Barcode)
Zeros at the end are lost: 28, for example 32.00 -> 32 (row 2, column Price)
Codes become dates: 3, for example 1-2 -> 2-Jan (row 4, column Size)
Codes become powers of ten: 1, for example 11E2 -> 1.10E+03 (row 31, column SKU)
Quotation marks are removed: "0101" -> 0101
The line ends change: LF -> CRLF
Nothing was written. Open the file with “nomangle sample-products.csv”, and none of this happens.
```

| Command | |
|---|---|
| `nomangle FILE.csv` | open the file in Excel |
| `nomangle check FILE.csv` | show what Excel alone would change |
| `nomangle undo FILE.csv` | bring back the version from before the last writing; `--list` shows all versions |
| `nomangle remove` | delete the entry in the right-click menu and the settings |

The output is in English; `--lang ar` switches to Arabic. Exit codes: 0 done, 1 wrong command, 2 not possible and the file was not touched, 3 something went wrong that must not happen, 4 changes that are not written yet.

A terminal does not wait for a program with a window. Typed by hand, write `start /wait nomangle check FILE.csv`, in PowerShell `nomangle check FILE.csv | Out-Host`. A script (`.cmd`) waits by itself.

## Check the download

Every release is built on GitHub, from the source on this page. `SHA256SUMS.txt` next to the download holds its fingerprint. This command in PowerShell shows the fingerprint of your file:

```powershell
(Get-FileHash nomangle.exe).Hash
```

With the GitHub program, `gh attestation verify nomangle.exe --repo Mabdelbaky1-lab/nomangle` shows that the file was built here.

## Build it yourself

[![build](https://github.com/Mabdelbaky1-lab/nomangle/actions/workflows/build.yml/badge.svg)](https://github.com/Mabdelbaky1-lab/nomangle/actions/workflows/build.yml)

With [Rust](https://rustup.rs) on Windows:

```
cargo test --workspace
cargo build --release --bin nomangle
```

| Part | What it does |
|---|---|
| [`crates/core`](crates/core) | reads the CSV and the Excel file, finds the changes, decides and writes. Nothing from Windows, no `unsafe`. Its tests also run on Linux and macOS |
| [`crates/flow`](crates/flow) | which window comes when, and what it says in both languages |
| [`crates/app`](crates/app) | the windows, and everything that only Windows can do |
| [`crates/menu`](crates/menu), [`packaging/store`](packaging/store) | the entry in the right-click menu for the package from the Microsoft Store, and that package |
| [`vectors`](vectors), [`reference`](reference) | the test files, and the rules as Python programs |

Only `crates/app` and `crates/menu` have `unsafe`, in small blocks, each with its reason. The rules, step by step: [docs/core.md](docs/core.md). All tests with their commands: [CONTRIBUTING.md](CONTRIBUTING.md).

## Something went wrong?

NoMangle wrote something wrong into your CSV? **Please [tell us](https://github.com/Mabdelbaky1-lab/nomangle/issues/new?template=wrong-csv.yml).** Nothing helps more. The form is short: what you typed, and what came out. No real names or prices, a few invented lines are enough. The file from before is safe: **Undo…** brings it back.

A hole in security belongs [here](SECURITY.md), not into a public form.

## Licence

Made by [Mohamed Abdelbaky](https://github.com/Mabdelbaky1-lab), a computer engineer in Riyadh.

[MIT](LICENSE). AI tools helped in the process.
