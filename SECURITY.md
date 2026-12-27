# Security

NoMangle opens files that other people have made, and it writes into files that matter. A file that is built to do harm must not get far.

## Please write to us about

- a file that makes NoMangle write something into a CSV that was not in the list of changes
- a file that makes it read, write or delete anything else than the CSV and its own folder
- a file that runs something or goes online, only because it was opened
- a `nomangle.exe` on the release page that does not fit the fingerprint next to it

**Please use [Report a vulnerability](https://github.com/Mabdelbaky1-lab/nomangle/security/advisories/new) and not a public issue.** Only I can read what you write there. The version, what you did, and a small file with invented values are enough. English or Arabic, both are fine.

I try to answer within a week. The notes of the repaired version say what it was, with your name if you like. Only the newest version is repaired.

A value in your CSV is wrong, and nobody did it on purpose? That matters just as much, and [this form](https://github.com/Mabdelbaky1-lab/nomangle/issues/new?template=wrong-csv.yml) is the shorter way.

## What is done already, and where you can check it

| | Checked by |
|---|---|
| **A CSV is only data.** Every value goes into the Excel file as a number or as text, never as a formula: `=1+1` in a CSV stays the text `=1+1` | [`3-cells.json`](vectors/3-cells.json) |
| **The Excel file is not trusted.** NoMangle reads a copy of it and counts what really comes out while unpacking. What Excel never writes is refused, not guessed | [`7-reader.json`](vectors/7-reader.json), 133 workbooks that no Excel writes |
| **No network.** The program uses no function of Windows for it, and crates that go online are forbidden | [`exe.py`](tests/windows/exe.py), [`deny.toml`](deny.toml) |
| **No more rights than you have.** It never asks for an administrator, and it puts nothing into other programs | [`exe.py`](tests/windows/exe.py) |
| **Nothing from the Downloads folder.** Windows takes the libraries of the program only from its own folder | [`exe.py`](tests/windows/exe.py) |
| **The mark "from the internet" goes along** from the CSV to the Excel file and to every copy that NoMangle keeps, so Excel opens them in its protected view | [`like_excel.py`](tests/windows/like_excel.py) |
| **Known holes in the code of others** stop the build. All of that code is listed in [`THIRD-PARTY.txt`](THIRD-PARTY.txt), with its version | [`build.yml`](.github/workflows/build.yml), with every push and every Monday |

The download is not signed yet. [Check the download](README.md#check-the-download) shows how to compare its fingerprint, and how to see that it was built from this source.
