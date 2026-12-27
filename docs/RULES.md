<p align="center">English · <a href="RULES.ar.md">العربية</a></p>

# How NoMangle decides

One rule stands above all others:

> **The old text of a cell goes back into the file only when the Excel file still holds exactly the value that NoMangle put there.** Everything else is your change, or a question to you.

## The file opens: number or text?

A value becomes a number in Excel only when nothing of it can get lost. Everything else goes in as text, just as it stands in the file.

| In the file | In Excel | Why |
|---|---|---|
| `13.50`, `1250.00`, `-3` | number | sums and filters work |
| `0104`, `07700900109` | text | a number has no zero in front |
| `2000000001041` | text | Excel would show `2E+12` |
| `1-2`, `MARCH1` | text | Excel would make dates of them |
| `11E2` | text | Excel would make `1.10E+03` of it |

One such value is enough, and its whole column is text. So the next code that you type there keeps its zero too.

## You save: written, asked or refused?

| The column has | You type over the first one | What happens |
|---|---|---|
| `13.50`, `9.90`, `120.00` | `14` | written: `14.00`, like the others |
| `07700900101`, `07700900102`, `07700900103` | `07700900104` | written: `07700900104`, with its zero |
| `1-2`, `3-4`, `5-6` | `7-8` | written: `7-8`. The column is text, so Excel makes no date of it |
| `13.50`, `9.90`, `120.00` | `7-8` | asked: Excel made a date of it. The first answer is `13.50` |
| `13.50`, `9.90`, `20.00` | `1350` | asked: far higher than all others, perhaps without its point. The first answer is `13.50` |
| `07700900101`, `07700900102`, `07700900103` | `7700900104`, pasted as a number | asked: perhaps a zero is missing in front. The first answer is `07700900104` |
| `13.50`, `9.90`, `120.00` | `#N/A` | asked: an error is no value. The first answer is `13.50` |

- **Asked** means: the file keeps what it has until you answer. There are 32 kinds of questions. The first answer is only a suggestion, and you can always type the value again in Excel.
- **Unusual, but clear** is written, and it stands at the top of the list: a cell that is empty now, a price that is ten times as high, a code that exists twice, a change in a hidden row.
- **Refused** means: nothing at all is written. A column was deleted or moved, the sheet is gone, or the Excel file has a password now. One sentence says why, and what helps. Most of the time that is Ctrl+Z in Excel.

## Rows stay whole

- **Half a row is a wrong row.** A new price beside the old currency is wrong, although both cells are right. So a row with an open question stays in the file as it was, with all its cells.
- **You sort in Excel, and the file keeps its order**, unless you want the new one there too. A new row stays below the row above it. Only in a sorted list that row says nothing: then the new one goes to the end of the file, and the list says so.
- **One column moved without the others**, because it was sorted alone or because a cell was deleted and the rest went up: that is asked, and the first answer is the old order.
- **A new column** stays out of the CSV until you say that it belongs there. Many programs refuse a file with one column more.

## What stays as it is

Whatever nobody touched comes back byte for byte: quotation marks, separators, spaces, empty lines, line ends, the encoding. A new value gets quotation marks when the others in its column have them. And when the encoding of the file does not have a letter that you typed, NoMangle asks. It never writes a question mark in its place.

## What nobody can know

Excel does not keep what you typed. It keeps what it understood. So some slips look like normal work, for NoMangle too:

| You type | The file gets | Why |
|---|---|---|
| `12:00` as a price | `0.50` | for Excel, noon is half a day |
| `5%` as a price | `0.05` | for Excel, both are the same number |
| `0123` as a count | `123` | Excel drops the zero before anybody can see it |
| `15.30`, and 13.50 was meant | `15.30` | it could be right |

It is the same with these:

- Numbers that you paste into an empty column have lost their zeros on the way.
- `1/2` is 2 January on one PC and 1 February on another. The question shows the day, the month and the year, so that you can see it.
- Excel corrects some words by itself: `(c)` becomes `©`.
- Some letters look the same and are not, for example a Latin and a Cyrillic a.
- A formula that reads from another Excel file can show an old result.
- Two cells that changed places look like two cells that were typed.

**All of them stand in the list, with the old and the new value, before anything is written**, unless you have switched the list off for this file. And afterwards there is a way back.

## Check it yourself

Every rule, step by step, stands in [core.md](core.md). The [test files](../vectors/README.md) hold thousands of cases with the answer that must come out, and [a test](../tests/examples.py) plays the examples of this page. NoMangle decided something wrong? Please [tell us](https://github.com/Mabdelbaky1-lab/nomangle/issues/new?template=wrong-csv.yml). Nothing helps more.
