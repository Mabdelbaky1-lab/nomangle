# Changes

What people notice, version by version. The page of a release shows the text of its version, so all links here are whole addresses.

## 1.1.0 (28 December 2026)

This version prepares NoMangle for the Microsoft Store; it is not there yet. On the way everything was looked at once more, and what was found is repaired.

**In the CSV**

- **A row that you added in Excel keeps its place in the file**, also when other rows are sorted or moved later. Before, it could go to the end of the file without a word, for example under another invoice.
- **A new row goes below the row above it.** Only in a sorted list that row says nothing: then it goes to the end, and the list says so.
- **“The check before writing found a difference” does not come any more** when only rows that you had added change their places.
- **A list with semicolons and prices like 1204,50 opens in the right columns**, also when some rows are shorter than the others.
- **`List.csv` and `list.csv` are two files where Windows says so**, for example in a folder of Linux on the same PC. Before, the first one that you had opened came again.
- **A short row stays short when its new field is left empty.** Beside a new column that was written already, this answer could end in “Please report it”.
- **In a file saved as “Strict Open XML”, “Keep” is offered for a row with dates only when it is surely the old row.** A date counted like an error there, and those do not speak against a row.
- **A year as a title stays 2025** in Excel, and is not shown as 2025.00.
- **An answer about a formula counts only for the result that you saw.** With another result you are asked again.

**In the windows**

- **What Excel alone would do is counted only when Excel would split the file into columns.** On a PC with another separator you read that each line would stand in one cell.
- **You can change an answer that you gave before.** Below the list stands how many answers count, and a link shows them. And when an answer keeps something out of the CSV, the window says so, and not “nothing changed”.
- **“Not now” does not hide the list any more.** The window beside Excel says what is not in the CSV yet and brings the list back. When you close Excel, the list comes, and not only its numbers.
- **With “Always write this file without asking” the window says that every save goes into the CSV at once.** Before, it promised the opposite. There you can take the tick out too.
- **After a writing with open questions a button leads to them.**
- **Save once more after a writing, and you read “nothing new”.** Before, it sounded as if your work was lost.
- **When a second file is saved because somebody else changed the CSV, the window says what is missing in it.** And a version that you brought back yourself is not called the work of another person.
- **“Look at these first” names the column** for a new row, and a screen reader says that something stands there.
- **Without Excel or LibreOffice the first window says so**, not only after you chose a file.
- **A box in a question counts for that answer only**, and it says that each cell gets its own value.

**Around the files**

- **“Delete the copies of this file” and “Remove” come to their end.** For a file that you had opened twice both stopped half way, and old Excel files stayed on the PC.
- **A CSV that you moved or deleted stays where you put it.** After a writing that did not work it could come back at its old place, with its old content.
- **When the new CSV cannot be read again for a moment, NoMangle says so** and looks once more. Before, it called the file wrong and offered to take your changes back.
- **NoMangle asks Windows to be started again** with the same CSV, for the night in which Windows starts anew and opens Excel again. Before, nobody looked at the Excel file then.
- **More than ten files dropped at once:** ten open, and a box says how many did not. And “Copy list” says when another program has the clipboard.
- **In dark windows the button that Enter presses has a blue frame.**
- **The copies of a file from the internet carry the mark of Windows too**, so Excel opens them with the same care.

**In the Store**

- **NoMangle can be a package for the Store**, which starts without a warning of Windows.
- **There “Edit with NoMangle” stands in the first menu of Windows 11**, not under “Show more options”.
- **A CSV in a folder that Windows keeps private for each program is not replaced**, and the window says why. Your other programs would not see the new file.
- **You have the .exe from GitHub too?** Then “Edit with NoMangle” stands in the menu twice, and the first window says how to take the other one away.
- **A page about [privacy](https://github.com/Mabdelbaky1-lab/nomangle/blob/main/PRIVACY.md):** NoMangle collects nothing and sends nothing.

## 1.0.0 (26 December 2026)

The first version, for Windows 10 and 11. It needs Excel or LibreOffice on the PC.

- **A CSV opens in Excel with every value as it is.** Zeros in front, long numbers, codes that look like dates, quotation marks, line ends and the encoding all stay.
- **Only your changes are written.** A list shows each one with its old and its new value, before anything goes into the file. What looks wrong stands on top.
- **It asks when something is not clear**, for example when Excel made a date of a number. Until you answer, the file keeps its old value.
- **Sort as you like.** The file keeps its order, or takes the new one when you want that.
- **There is always a way back.** The file as you opened it the first time and the newest 20 versions stay on your PC.
- **The list looks as you left it**: the width of the columns, hidden columns, the fixed first row.
- **You see what Excel alone would have changed** in your file, also in a terminal: `nomangle check FILE.csv`.
- **Everything in English and in Arabic**, each in its own direction.

[What it never does, and what it cannot do](https://github.com/Mabdelbaky1-lab/nomangle/blob/main/README.md#what-it-never-does) · [What was tested, and on which day](https://github.com/Mabdelbaky1-lab/nomangle/blob/main/docs/TESTED.md) · [بالعربية](https://github.com/Mabdelbaky1-lab/nomangle/blob/main/README.ar.md)

The file is not signed yet, so Windows may warn you at the first start. [What to do then, and how to check the download](https://github.com/Mabdelbaky1-lab/nomangle/blob/main/README.md#check-the-download)
