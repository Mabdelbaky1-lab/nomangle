#!/usr/bin/env python3
"""second_save.py: the save after a writing. Chapter 10.8 of docs/core.md.

The engine always compares the workbook with the CSV that was *opened*. Once something is written, another CSV stands on the disk.
What the list shows, and whether anything may be written at all, is measured against that one: since() does it.

    python3 second_save.py 6000 1       6,000 random days of work with the seed 1, up to five saves each. A line with WRONG means stop

make_vectors.py makes file 17 with the cases of this program."""
import collections
import io
import json
import os
import random
import sys
import zipfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import excel_form as xl  # noqa: E402
import nomangle_core as core  # noqa: E402

THINGS = ['Coffee', 'Dates', 'Honey', 'Tea', 'Soap', 'Salt', 'Mint', 'Rose water', 'Clay cup', 'Wool', 'Figs', 'Oil', 'Nuts', 'Wax']


# ---------------------------------------------------------------- what stands in a CSV, and what is new in another one

def rows_of(result):
    """-> [[old row or None, {column: text}, does it stand there as it was opened, because a question is open, for a row that was added in Excel its row on the disk]] for
    the new CSV.
    Rows and columns count from 1. An empty text and none are the same for a person, so empty ones are left out"""
    review, rows = result.review, []
    names = review.names_of_new_columns()
    asked = {item['old row'] for q in result.questions() for item in q['items'] if item['answer'] is None and item['old row'] is not None}
    for line, _ in result.lines:
        old = None if line.source is None else line.source + 1
        waits = bool(result.open) and old is not None and old <= review.old_count and (line.y is None or old in asked)
        rows.append([old, core.named_cells(line, names), waits, None if line.disk is None else line.disk + 1])
    return rows


def since(disk, new, is_open):
    """What the new CSV would change in the one on the disk. disk, new: as rows_of() gives them. is_open: is a question open?"""
    was, now = ({row[0]: row[1] for row in rows if row[0] is not None} for rows in (disk, new))
    waits = {row[0] for row in new if row[2]}
    cells = sorted([row, c, was[row].get(c, ''), now[row].get(c, '')] for row in was if row in now
                   for c in set(was[row]) | set(now[row]) if was[row].get(c, '') != now[row].get(c, ''))
    # a row from Excel has no number: equal contents, equal row
    text = lambda cells: json.dumps(cells, sort_keys=True, ensure_ascii=False)
    before, after = (collections.Counter(text(row[1]) for row in rows if row[0] is None) for rows in (disk, new))
    came, went = (list(map(json.loads, some.elements())) for some in (after - before, before - after))
    columns_was, columns_now = ({c for row in rows for c in row[1] if c.startswith('new ')} for rows in (disk, new))
    # and does everything that both have still follow each other in the same order?
    on_disk = {row[0]: n for n, row in enumerate(disk, 1) if row[0] is not None}
    order = [n for n in (on_disk.get(row[0]) if row[0] is not None else row[3] for row in new) if n is not None]
    assert all(disk[row[3] - 1][:2] == [None, row[1]] for row in new if row[3] is not None)
    takes_back = any(row in waits for row, *_ in cells) or any(row in waits for row in now if row not in was) or went or columns_was - columns_now
    return {
        # a column that comes or goes is one line for the person, not one for each cell
        'changed': [cell for cell in cells if cell[1] not in columns_was ^ columns_now],
        'added': sorted([now[row] for row in now if row not in was] + came, key=text),
        'removed': sorted([was[row] for row in was if row not in now] + went, key=text),
        'columns in': sorted(columns_now - columns_was),
        'columns out': sorted(columns_was - columns_now),
        'takes back': bool(is_open and takes_back),
        'rows moved': order != sorted(order),
    }


# ---------------------------------------------------------------- a day of work

class Day:
    """A person works on a list, saves and writes, again and again"""

    def __init__(self, data):
        self.table = core.Table(data)
        self.book, self.note = xl.Book(core.workbook_bytes(self.table, 'list')), self.table.note()
        self.disk = self.table.data
        self.rows = [[y + 1, {str(c + 1): text for c, text in enumerate(row) if text}] for y, row in enumerate(self.table.text)]

    def save(self):
        """-> what comes out without any answer, and with every suggested one"""
        review = core.Review(self.book.bytes(), self.table.data, self.note)
        review.on_disk = self.rows
        return review.result(None, rest='stay'), review.result('suggested')

    def write(self, result):
        self.disk, self.rows = result.csv, [row[:2] for row in rows_of(result)]


def with_new_columns(result):
    """As the remembered answers do it: the new columns go in, all other questions stay open. None: there is no new column"""
    answers = answers_to(result, ['column'])
    return result.review.result(answers, rest='stay') if answers else None


def answers_to(result, kinds):
    """The answers of a person who wants the new columns, and takes what is suggested for all other questions"""
    return [[q['kind'], q['column'], item['row'], 'in' if q['kind'] == 'column' else item['suggested']]
            for q in result.questions() if q['kind'] in kinds for item in q['items']]


def small_list(r):
    return [['%04d' % (101 + i), name, '%.2f' % (r.randrange(200, 900) / 100), str(r.randrange(1, 60))]
            for i, name in enumerate(r.sample(THINGS, r.randrange(4, 9)))]


def type_row(book, y, texts):
    for x, text in enumerate(texts, 1):
        book.type(book.sheets[0], y, x, text)


def type_below(r, book, rows, texts):
    """A new row below the list. Not a careful person: every value may land one row too low"""
    for x, text in enumerate(texts, 1):
        book.type(book.sheets[0], len(rows) + 2 + r.randrange(2), x, text)


def edit(r, book, rows):
    """One thing that a person does. Now and then something that must be asked about"""
    sheet, y = book.sheets[0], r.randrange(2, len(rows) + 2)
    if r.random() < .75:
        return edit_a_cell(r, book, rows)
    what = r.choice(['column', 'new-date', 'gone', 'over', 'same-cell'])
    if what == 'column' and r.random() < .5:
        for y, text in enumerate(['colour', 'red', 'blue', 'green'], 1):
            book.type(sheet, y, 5, text)
    elif what == 'new-date':
        type_below(r, book, rows, ('%04d' % r.randrange(1000, 1999), r.choice(THINGS), '5-5', '7'))
    elif what == 'gone' and y <= len(sheet.rows):
        book.delete_row(sheet, y)
    elif what == 'over':                                            # another product is typed over a row
        type_row(book, y, ('%04d' % r.randrange(1000, 1999), r.choice(THINGS) + ' new', '%.2f' % (r.randrange(200, 900) / 100), '7'))
    elif what == 'same-cell':
        book.type(sheet, y, 3, r.choice(['5-5', '7.77']))


def edit_a_cell(r, book, rows):
    sheet, y = book.sheets[0], r.randrange(2, len(rows) + 2)
    what = r.choice(['price', 'price', 'name', 'back', 'back', 'date', 'stock', 'new', 'gone', 'sort'])
    if what == 'price':
        book.type(sheet, y, 3, '%.2f' % (r.randrange(200, 900) / 100))
    elif what == 'name':
        book.type(sheet, y, 2, '%s %d' % (r.choice(THINGS), r.randrange(9)))
    elif what == 'back':                                            # the old value is typed again
        c = r.randrange(1, 4)
        book.type(sheet, y, c + 1, rows[y - 2][c])
    elif what == 'date':
        book.type(sheet, y, 3, r.choice(['5-5', '12-3']))
    elif what == 'stock':
        book.type(sheet, y, 4, str(r.randrange(100)))
    elif what == 'new':
        type_below(r, book, rows, ('%04d' % r.randrange(1000, 1999), r.choice(THINGS), '4.50', '7'))
    elif what == 'gone' and r.random() < .3 and y <= len(sheet.rows):
        book.delete_row(sheet, y)
    elif what == 'sort' and r.random() < .3:
        book.sort(sheet, 3)


# ---------------------------------------------------------------- the cases of file 17

PROVES = ('The save after a writing. csv: the file as it was opened. parts: the workbook after the later save. disk: the CSV that stands there now, disk rows: its rows, [old row or null, {column: text}], empty texts left out; '
          '"new colour" is a new column with this title, the second one with the same title is "new colour", U+0000, "2". '
          'clear: without any answer and with rest = stay; suggested: every question has its suggested answer (missing: a question has none); answered (only with new columns): these columns go in, all other questions are open. '
          'In all three: new (the CSV), open (open questions), rows ([old row or null, cells, does it only stand there because a question is open, for a row that was added in Excel its row in disk rows or null]), and against the disk: changed [old row, column, on the disk, new], '
          'added, removed (cells of whole rows), columns in, columns out (their cells are not in changed), takes back (true: nothing may be written before the questions are answered), rows moved (rows that both files have follow each other in another order), nothing changed (the same bytes as on the disk).')

LIST = b'code,name,price,stock\r\n0101,Dates,6.73,56\r\n0102,Nuts,8.25,25\r\n0103,Salt,2.56,51\r\n0104,Clay cup,4.31,59\r\n'
LONG = LIST.replace(b'8.25,25\r', b'8.25,25,old note\r')            # this row has a field without a title


def types(y, x, text):
    return lambda book: book.type(book.sheets[0], y, x, text)


def deletes(y):
    return lambda book: book.delete_row(book.sheets[0], y)


def inserts(y, *texts):
    def work(book):
        book.insert_row(book.sheets[0], y)
        type_row(book, y, texts)
    return work


def swaps(y, other):
    return lambda book: book.move_row(book.sheets[0], y, other)


PRICE = [types(2, 3, '7.10')]
SOAP = [types(6, 1, '0105'), types(6, 2, 'Soap'), types(6, 3, '3.00'), types(6, 4, '9')]
NOTES = [types(1, 5, 'note'), types(2, 5, 'red'), types(1, 6, 'note'), types(2, 6, 'small')]
INVOICES = b'invoice,line,what,amount\r\n1001,1,Pen,2.50\r\n1001,2,Paper,4.00\r\n1002,1,Tea,3.00\r\n1002,2,Cup,6.50\r\n1003,1,Lamp,12.00\r\n'
RULER = [inserts(4, '1001', '3', 'Ruler', '1.75')]
BY_HAND = [                                                         # name, what is done before the first writing, what is done after it
    ('a change that is written is taken back in Excel: it is a change of the file', PRICE, [types(2, 3, '6.73')]),
    ('one more cell: only this one is new', PRICE, [types(3, 4, '26')]),
    ('nothing more: the same bytes as on the disk', PRICE, []),
    ('a date in the row that was written: the written name must not go back', [types(2, 2, 'Honey')], [types(2, 3, '5-5')]),
    ('a date in the cell that was written', PRICE, [types(2, 3, '5-5')]),
    ('a date in another row: the clear change may be written', PRICE, [types(3, 3, '5-5'), types(4, 4, '50')]),
    ('a new row is written, and a date is typed into it', SOAP, [types(6, 3, '5-5')]),
    ('a new row is written, and deleted again in Excel', SOAP, [deletes(6)]),
    ('a row is removed and that is written, then a date in another row', [deletes(3)], [types(2, 3, '5-5')]),
    ('a new column is written and gets one more value', [types(1, 5, 'colour'), types(2, 5, 'red'), types(3, 5, 'blue')], [types(4, 5, 'green')]),
    ('a new column is written, and then its cells are emptied', [types(1, 5, 'colour'), types(2, 5, 'red')], [types(1, 5, ''), types(2, 5, '')]),
    ('a new column is written and gets another title', [types(1, 5, 'colour'), types(2, 5, 'red')], [types(1, 5, 'shade')]),
    ('two new columns with one title are written, then a value in the first one is changed', NOTES, [types(2, 5, 'green')]),
    ('two new columns with one title are written, then a value in the second one is changed', NOTES, [types(2, 6, 'large')]),
    ('two new columns with one title are written, then a new row with a value in both', NOTES, SOAP + [types(6, 5, 'blue'), types(6, 6, 'flat')]),
    ('a row has a field without a title: it is changed after a writing', PRICE, [types(3, 5, 'new note')], LONG),
    ('a new line of an invoice is written, and then two lines of another invoice change places: it stays where it is', RULER, [swaps(5, 6), types(6, 4, '3.20')], INVOICES),
    ('the same, and the list is sorted by the price', RULER, [lambda book: book.sort(book.sheets[0], 4), types(3, 3, 'Ink')], INVOICES),
    ('the same, and nothing else is new: the same bytes as on the disk', RULER, [lambda book: book.sort(book.sheets[0], 4)], INVOICES),
    ('two new rows are written, and then they change places: the same bytes as on the disk', SOAP + [types(7, 1, '0106'), types(7, 2, 'Wool'), types(7, 3, '4.00'), types(7, 4, '3')], [swaps(6, 7)]),
    ('two equal new rows are written, sorted, and one more comes below the first one', [inserts(3, '0105', 'Soap', '3.00', '9'), inserts(5, '0105', 'Soap', '3.00', '9')],
     [lambda book: book.sort(book.sheets[0], 1), inserts(7, '0109', 'Figs', '5.00', '1')]),
    ('two equal new rows are written below two invoices, and the upper one is deleted again', [inserts(4, '1001', '3', 'Bag', '0.10'), inserts(7, '1001', '3', 'Bag', '0.10')], [deletes(4)], INVOICES),
    ('the same, the lower one is changed, and one more like the first comes further up', [inserts(4, '1001', '3', 'Bag', '0.10'), inserts(7, '1001', '3', 'Bag', '0.10')],
     [types(7, 4, '0.20'), inserts(3, '1001', '3', 'Bag', '0.10')], INVOICES),
    ('a new row is written, and then the row above it is deleted', [inserts(4, '0105', 'Soap', '3.00', '9')], [deletes(3), swaps(4, 5)]),
    ('a field without a title is written and taken back', [types(3, 5, 'new note')], [types(3, 5, 'old note')], LONG),
]


def case(name, day, clear, suggested):
    with zipfile.ZipFile(io.BytesIO(day.book.bytes())) as z:
        parts = {part: z.read(part).decode('utf-8') for part in z.namelist()}
    made = {'name': name, 'csv': day.table.data.decode('utf-8'), 'parts': parts, 'disk': day.disk.decode('utf-8'), 'disk rows': day.rows}
    for title, result in (('clear', clear), ('suggested', suggested), ('answered', with_new_columns(clear))):
        if result is not None and result.csv is not None:
            rows = rows_of(result)
            made[title] = dict({'new': result.csv.decode('utf-8'), 'open': result.open, 'rows': rows}, **since(day.rows, rows, result.open))
            made[title]['nothing changed'] = result.csv == day.disk
    return made


def by_hand(name, first, then, data=LIST):
    day = Day(data)
    for work in first:
        work(day.book)
    clear, suggested = day.save()
    day.write(with_new_columns(clear) or suggested)
    for work in then:
        work(day.book)
    return case(name, day, *day.save())


def random_day(seed):
    """Every save after a writing. Four times on this day"""
    r = random.Random(seed)
    rows = small_list(r)
    day = Day(''.join(','.join(row) + '\r\n' for row in [['code', 'name', 'price', 'stock']] + rows).encode())
    for turn in range(4):
        for _ in range(r.randrange(1, 3)):
            edit(r, day.book, rows)
        try:
            clear, suggested = day.save()
        except core.Refused:
            return
        if day.disk != day.table.data:
            yield case('seed %d, save %d' % (seed, turn + 1), day, clear, suggested)
        chosen = suggested if clear.open else clear
        if chosen.csv is not None and r.random() < .8:
            day.write(chosen)


def cases():
    return [by_hand(*work) for work in BY_HAND] + [made for seed in range(260) for made in random_day(seed)]


# ---------------------------------------------------------------- more days, asked in another way

def file_like(r, rows):
    """The list as one of six kinds of files. -> its bytes, its line end"""
    kind = r.randrange(6)
    quoted, sep, end = kind in (1, 2), ';' if kind in (2, 3) else ',', '\n' if kind in (2, 3) else '\r\n'
    lines = [sep.join('"%s"' % text if quoted else text for text in row) for row in [['code', 'name', 'price', 'stock']] + rows]
    return (end.join(lines) + (end if kind in (0, 1, 3) else '')).encode(), end.encode()


def went_back(opened, disk, new, sheet):
    """Something that was written still stands in the sheet, and it would not be in the CSV any more. This looks at the sheet (all
    questions answered) and at the opened file, and knows nothing of since()"""
    first, was, now, there = ({row[0]: row[1] for row in rows if row[0] is not None} for rows in (opened, disk, new, sheet))
    for row, cells in was.items():
        for c in set(cells) | set(first[row]):
            text = cells.get(c, '')
            if text != first[row].get(c, '') and there.get(row, {}).get(c, '') == text != now.get(row, {}).get(c, ''):
                return 'a cell'
    if any(row not in was and row not in there and row in now for row in first):
        return 'a removed row'
    kept, stays, stands = (collections.Counter(json.dumps(row[1], sort_keys=True) for row in rows if row[0] is None) for rows in (disk, new, sheet))
    return 'a new row' if (kept & stands) - stays else None


def is_told(disk, new, news):
    """The rows on the disk with everything that the list says are the rows of the new CSV"""
    columns = set(news['columns in'] + news['columns out'])         # one line for a whole column: its cells are not told
    text = lambda cells: json.dumps({c: text for c, text in cells.items() if text and c not in columns}, sort_keys=True)
    rows = [(row[0], dict(row[1])) for row in disk]
    numbered = {row: cells for row, cells in rows if row is not None}
    for row, c, old, now in news['changed']:
        if numbered[row].get(c, '') != old:
            return False
        numbered[row][c] = now
    told = collections.Counter(text(cells) for _, cells in rows)
    told.subtract(map(text, news['removed']))
    told.update(map(text, news['added']))
    told.subtract(text(row[1]) for row in new)
    return not any(told.values())


# what judge() can say, and the program writes the file then
WRITTEN, IN_PART, MOVED = 'written', 'the clear changes are written, a question is open', 'only the order of the rows is new'


def judge(day, end, opened, result, sheet):
    """-> what is to be said about this result. sheet: what the workbook says, the result with an answer to every question"""
    rows = rows_of(result)
    news = since(day.rows, rows, result.open)
    if news['rows moved']:
        return 'WRONG: the file does not keep its order'
    is_empty = not any(value for name, value in news.items() if name != 'takes back')
    if not is_told(day.rows, rows, news):
        return 'WRONG: the list does not say what is new'
    if result.csv == day.disk:
        return 'nothing changed'
    if is_empty and result.open:
        return 'only questions'                                     # a new column in which every value waits for an answer
    if is_empty:
        same = sorted(day.disk.rstrip(end).split(end)) == sorted(result.csv.rstrip(end).split(end))
        return MOVED if same else 'WRONG: other bytes, and an empty list'
    if not result.open:
        return WRITTEN
    back = went_back(opened, day.rows, rows, rows_of(sheet)) if sheet.csv is not None else None
    if news['takes back']:
        return 'WRONG: nothing is written yet, and something goes back' if day.disk == day.table.data else 'the questions come first'
    return 'WRONG: %s goes back' % back if back else IN_PART


def play(count, seed):
    """Random days, up to five saves each. -> Counter of what was said about their results"""
    found = collections.Counter()
    for n in range(count):
        r = random.Random('%s-%d' % (seed, n))
        rows = small_list(r)
        data, end = file_like(r, rows)
        day = Day(data)
        opened = day.rows
        for _ in range(5):
            for _ in range(r.randrange(1, 3)):
                edit(r, day.book, rows)
            if r.random() < .3:
                word = r.choice(['colour', 'colour', 'green', 'white', '5-5', ''])
                day.book.type(day.book.sheets[0], r.choice([1, 1, 2, 3, 4]), r.choice([5, 5, 6]), word)
            try:
                clear = day.save()[0]                               # the answers of the last time are lost
            except core.Refused:
                break
            kept = with_new_columns(clear) or clear                 # they count again
            sheet = kept.review.result(answers_to(kept, core.KINDS))
            words = [judge(day, end, opened, result, sheet) for result in (clear, kept, sheet) if result.csv is not None]
            found.update(words)
            both = [(result, what) for result, what in zip((kept, sheet), words[1:]) if what in (WRITTEN, IN_PART, MOVED)]
            if both and r.random() < .8:
                day.write(r.choice(both)[0])
    return found


def main():
    count, seed = int(sys.argv[1]) if sys.argv[1:] else 1000, sys.argv[2] if sys.argv[2:] else '1'
    found = play(count, seed)
    for what, times in found.most_common():
        print('%7d  %s' % (times, what))
    sys.exit(any(what.startswith('WRONG') for what in found))


if __name__ == '__main__':
    main()
