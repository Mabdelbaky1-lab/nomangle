# Changes

What people notice, version by version. The page of a release shows the text of its version, so all links here are whole addresses.

## 1.1.0 (not released yet)

NoMangle comes to the Microsoft Store. Before that everything was looked at once more, and what was found is repaired, for `nomangle.exe` too.

**In the CSV**

- **A row that you added in Excel keeps its place in the file**, also when other rows are sorted or moved later. Before, it could go to the end of the file without a word, for example under another invoice.
- **A new row goes below the row above it.** Only in a sorted list that row says nothing: then it goes to the end, and the list says so.
- **“The check before writing found a difference” does not come any more** when only rows that you had added change their places.
- **An answer about a formula counts only for the result that you saw.** With another result you are asked again.

**Around the files**

- **“Delete the copies of this file” and “Remove” come to their end.** For a file that you had opened twice both stopped half way, and old Excel files stayed on the PC.
- **A CSV that you moved or deleted stays where you put it.** After a writing that did not work it could come back at its old place, with its old content.
- **When the new CSV cannot be read again for a moment, NoMangle says so** and looks once more. Before, it called the file wrong and offered to take your changes back.
- **The copies of a file from the internet carry the mark of Windows too**, so Excel opens them with the same care.

**In the Store**

- **NoMangle can be a package for the Store**, which starts without a warning of Windows.
- **There “Edit with NoMangle” stands in the first menu of Windows 11**, not under “Show more options”.
- **A page about [privacy](https://github.com/Mabdelbaky1-lab/nomangle/blob/main/PRIVACY.md):** NoMangle collects nothing and sends nothing.

## 1.0.0 (26 December 2026)

The first version, for Windows 10 and 11. It needs Excel or LibreOffice on the PC.

- **A CSV opens in Excel with every value as it is.** Zeros in front, long numbers, codes that look like dates, quotation marks, line ends and the alphabet all stay.
- **Only your changes are written.** A list shows each one with its old and its new value, before anything goes into the file. What looks wrong stands on top.
- **It asks when something is not clear**, for example when Excel made a date of a number. Until you answer, the file keeps its old value.
- **Sort as you like.** The file keeps its order, or takes the new one when you want that.
- **There is always a way back.** The file as you opened it the first time and the newest 20 versions stay on your PC.
- **The list looks as you left it**: the width of the columns, hidden columns, the fixed first row.
- **You see what Excel alone would have changed** in your file, also in a terminal: `nomangle check FILE.csv`.
- **Everything in English and in Arabic**, each in its own direction.

[What it never does, and what it cannot do](https://github.com/Mabdelbaky1-lab/nomangle/blob/main/README.md#what-it-never-does) · [What was tested, and on which day](https://github.com/Mabdelbaky1-lab/nomangle/blob/main/docs/TESTED.md) · [بالعربية](https://github.com/Mabdelbaky1-lab/nomangle/blob/main/README.ar.md)

The file is not signed yet, so Windows may warn you at the first start. [What to do then, and how to check the download](https://github.com/Mabdelbaky1-lab/nomangle/blob/main/README.md#check-the-download)
