<!-- REPEAT 5: the lines with the finished program, each one after its test. "Not about the finished program yet" goes out only with the first of them -->

# What was tested

Only what was really done stands here, with the version and the day.

| Date | With | What | Result |
|---|---|---|---|
| 24 December 2026 | Microsoft Excel 16.118.1 for Mac | the rules, with trial programs in Python: five files, 152 steps typed and saved in the real Excel | 152 of 152 right |
| 24 December 2026 | the same Excel | 25 saves, while the workbook was read 96,342 times | no half-written copy, and no error in Excel |
| 25 December 2026 | Windows Server 2025 (build 26100) and 2022 (build 20348) | how Windows puts a new file in the place of an old one, with a [small script](../tests/windows/probe.py) and without NoMangle | the file keeps its rights, its date of birth and the mark of a download. In a network folder the rights can get lost, so NoMangle compares them there before it writes |

**These lines are not about the finished program yet.** They are about its rules and about Windows. What Excel saved on that first day is one of the [test files](../vectors/README.md) now, and the program has to pass all of them.

## Not tested yet

Excel for Windows · OneDrive · network drives on a real server · Windows 10 on a real PC · screen readers with a person who needs one

A test on one PC is one line, not a promise for all PCs. Something was different on yours? Please [write to us](https://github.com/OWNER/nomangle/issues/new?template=wrong-csv.yml).

## What it never does

The [first page](../README.md#what-it-never-does) makes nine promises. Behind each one stands a test that would fail if it were broken. The scripts in `tests/windows` need the finished `nomangle.exe` and a real Windows.

| Promise | Test |
|---|---|
| It never writes without a copy of the old file | [13-commit.json](../vectors/13-commit.json): writing breaks off at each step on the disk. No copy, no writing |
| It never writes a value that is not clear | [5-decide.json](../vectors/5-decide.json), [8-attacks.jsonl.gz](../vectors/8-attacks.jsonl.gz), [18-two-doubts.jsonl.gz](../vectors/18-two-doubts.jsonl.gz): what is written, and what must be asked |
| It never writes over the changes of somebody else | [13-commit.json](../vectors/13-commit.json): another program writes in the last moment, and its file stays |
| It never opens half a file | [2-fields.json](../vectors/2-fields.json), [3-cells.json](../vectors/3-cells.json): one row, one column or one letter too much, or a quotation mark that is never closed |
| It never goes online | [exe.py](../tests/windows/exe.py) reads the names of all functions that the `.exe` uses, and [deny.toml](../deny.toml) stops the build when a part for the network comes in |
| It never puts anything into Excel | [exe.py](../tests/windows/exe.py): no function that reaches into other programs. [7-reader.json](../vectors/7-reader.json) shows the seven parts of the workbook, and none of them can hold a macro |
| It never changes which program opens a CSV with a double click | [first_start.py](../tests/windows/first_start.py): a double click before our entry is made and after it, on a PC with a program for CSV files and without one |
| It never asks for administrator rights | [exe.py](../tests/windows/exe.py) reads it in the `.exe` |
| It never keeps running when your work is done | [like_excel.py](../tests/windows/like_excel.py): the workbook is closed, and the program must end within 30 seconds |
