# What was tested

Only what was really done stands here, with the version and the day.

| Date | With | What | Result |
|---|---|---|---|
| 26 December 2026 | Microsoft Excel 2611 on a PC with Windows 11 Pro, both in English | version 1.0.0 shortly before its release, by hand: 12 steps with invented files. New prices, a new row, a formula, another order, quick saves in 20,000 rows, a change taken back, a file from the internet and one in OneDrive, Excel ended by force, the windows in Arabic, the keyboard alone | 11 steps right at once. In one step an open question was hard to find. It has a button of its own now, and the second try was right. That try also showed a new row whose first answer was not the safe one. Now it is |
| 24 December 2026 | Microsoft Excel 16.118.1 for Mac | the rules, with trial programs in Python: five files, 152 steps typed and saved in the real Excel | 152 of 152 right |
| 24 December 2026 | the same Excel | 25 saves, while the workbook was read 96,342 times | no half-written copy, and no error in Excel |
| 27 December 2026 | LibreOffice 26.8.4.1 on Windows Server 2025 (build 26100) and 2022 (build 20348) | version 1.1.0 in both languages: files go [the whole way](../tests/windows/whole_way.py) from the CSV to the CSV, and [three people](../tests/windows/three_people.py) do their work | every CSV right, byte for byte |
| 27 December 2026 | Windows Server 2025 (build 26100) and 2022 (build 20348) | version 1.1.0, while a script saves as Excel does: [ten days](../tests/windows/like_excel.py) with at least 104 saves each, and [26 bad moments](../tests/windows/bad_moments.py), for example a hard end in the middle of writing | every CSV right, byte for byte, and never an error for the script |
| 26 December 2026 | the first of these two | the finished program with [three open files that nobody touches for half an hour](../tests/windows/long_wait.py): one without a change, one with a list, one with an open question | each answered at once afterwards, and every CSV was right. NoMangle needed 4.5 MB of memory at most, and 1.5 seconds of the processor in that half hour |
| 27 December 2026 | the same two | all 834 tests in the source code of version 1.1.0 | all right |
| 25 December 2026 | the same two | how Windows puts a new file in the place of an old one, with a [small script](../tests/windows/probe.py) and without NoMangle | the file keeps its rights, its date of birth and the mark of a download. In a network folder the rights can get lost, so NoMangle compares them there before it writes |
| 27 December 2026 | Windows Server 2025 (build 26100) and 2022 (build 20348) | the package for the Microsoft Store, [installed, used and uninstalled](../tests/windows/store.py): the entry in the right-click menu, two files at once, both languages, a CSV in three folders below AppData and in Documents, and a newer version that comes while a CSV is open | all right, and nothing was left in Windows afterwards. The newer version waited on the first of the two. On the second one Windows closed the program for it and did not start it again. Nothing was lost: the list came when the CSV was opened with NoMangle again. On the first of the two, the Windows App Certification Kit had one remark, and that one is optional: NoMangle starts another program. It is Excel |

What Excel for Mac saved is one of the [test files](../vectors/README.md) now, and the finished program passes all of them.

## Not tested yet

what is new in version 1.1.0, by hand with Excel · a PC with Windows 10 · an Excel in Arabic · network drives on a real server · a virus scanner that gets in the way · a power cut · screen readers with a person who needs one

A test on one PC is one line, not a promise for all PCs. Something was different on yours? Please [write to us](https://github.com/Mabdelbaky1-lab/nomangle/issues/new?template=wrong-csv.yml).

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
| It never keeps running when your work is done | [like_excel.py](../tests/windows/like_excel.py): the workbook is closed, and the program must end within 30 seconds, after a crash of Excel within 50 |
