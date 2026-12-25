"""Is it true, what the pages "How NoMangle decides" say? Every example of docs/RULES.md and docs/RULES.ar.md is played through the rules.

    python3 tests/examples.py

An example is a line of a table, and its values stand there as code. The three tables of a page:

1. a value in the file                          number or text in Excel
2. the values of a column, what somebody types  written or asked, and the text that is written or stands first
   over the first one
3. what somebody types over a price or a count  what the file gets, although something else was meant

The workbook in between is made by reference/excel_form.py, in the form in which Excel saves it.
"""
import re
import sys
from pathlib import Path

TOP = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(TOP / 'reference'))
import excel_form                                                                   # noqa: E402
import nomangle_core as core                                                        # noqa: E402

PAGES = {'docs/RULES.md': {'number': 'number', 'text': 'text', 'written': 'written', 'asked': 'asked', 'pasted': 'pasted'},
         'docs/RULES.ar.md': {'number': 'رقم', 'text': 'نص', 'written': 'يُحفظ', 'asked': 'سؤال', 'pasted': 'ملصوق'}}
PRICES, COUNTS = ('13.50', '9.90', '120.00'), ('120', '35', '7')


def tables(page):
    """-> for each table of the page its rows, without the head: a list of cells"""
    found = re.findall(r'^\|.*\n\|(?: *:?-+:? *\|)+\n((?:\|.*\n)+)', page, flags=re.M)
    return [[[cell.strip() for cell in line.strip('|').split('|')] for line in table.splitlines()] for table in found]


def codes(cell):
    return [a or b for a, b in re.findall(r'`([^`]+)`|<code dir="ltr">([^<]+)</code>', cell)]


def in_excel(value):
    put = core.Table(('name,value\na,%s\n' % value).encode()).put[1][1]
    return 'text' if isinstance(put, str) else 'number'


def after(column, value, pasted=False, stays=False):
    """Somebody types a value over the first one of a column, or pastes it as a number, and says yes to what is suggested.
    stays: the cell keeps its number form, as Excel does it for some entries. -> (written or asked, the text in the new CSV)"""
    csv = ('name,value\n' + ''.join('%s,%s\n' % pair for pair in zip('abcdefgh', column))).encode()
    table = core.Table(csv)
    book = excel_form.Book(core.workbook_bytes(table, 'list'))
    book.form_stays = stays
    if pasted:
        book.put(book.sheets[0], 2, 2, float(value))
    else:
        book.type(book.sheets[0], 2, 2, value)
    result = core.Review(book.bytes(), csv, table.note()).result('suggested')
    return 'asked' if result.questions() else 'written', core.Table(result.csv).text[1][1]


def wrong_examples(page, words):
    """-> a sentence for each example that is not true"""
    opened, saved, unseen = tables(page)
    for values, said, _ in opened:
        for value in codes(values):
            if said != words[in_excel(value)]:
                yield '%s is no "%s" in Excel' % (value, said)
    for column, typed, said in saved:
        (value,), (wanted,) = codes(typed), codes(said)
        got, text = after(codes(column), value, pasted=words['pasted'] in typed)
        if not said.startswith(words[got]) or text != wanted:
            yield '%s in the place of %s: %s, %s. The page says: %s' % (value, codes(column)[0], got, text, said)
    for typed, said, _ in unseen:
        (value,), (wanted,) = codes(typed), codes(said)
        got = after(PRICES if '.' in wanted else COUNTS, value, stays=True)
        if got != ('written', wanted):
            yield '%s: %s, %s. The page says: %s' % ((value,) + got + (wanted,))


def main():
    wrong, count = [], 0
    for name, words in PAGES.items():
        page = (TOP / name).read_text('utf-8')
        count += sum(map(len, tables(page)))
        wrong += ['%s: %s' % (name, what) for what in wrong_examples(page, words)]
    print('\n'.join(wrong + ['%d examples, %d are not true' % (count, len(wrong))]))
    return 1 if wrong else 0


if __name__ == '__main__':
    sys.exit(main())
