#!/usr/bin/env python3
"""trips.py: random CSV files, random work in Excel, and the result that must come out.

The generator does the same work on its own simple copy of the table, as plain texts, and reads the new CSV with Python's own
csv module. So the expected text of every cell does not come from the program that is tested.

    python3 trips.py 20000 7                20,000 trips with the seed 7. Prints the first trip that goes wrong
    python3 trips.py --columns 20000 7      the same with columns: inserted, filled, moved and deleted, beside short and long rows
    python3 trips.py --equal 20000 7        files with many equal rows: does every change come to the place where it was made?"""
import collections
import csv
import datetime
import io
import json
import os
import random
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import nomangle_core as core  # noqa: E402

CELL = ('kind', 'value', 'look', 'places', 'formula')


# ---------------------------------------------------------------- cells and sheets as JSON

def cell_json(cell):
    """["n", "13.5", "", 2, "G2*2"]: kind, value, look, places, formula. Empty ones at the end are left out"""
    value = repr(cell.value) if cell.kind == 'n' else cell.value
    out = [cell.kind, value, cell.look, cell.places, cell.formula]
    while out[-1] in ('', None) and len(out) > 2:
        out.pop()
    return out


def cell_from(j):
    j = list(j) + ['', None, None][len(j) - 2:]
    return core.Cell(j[0], float(j[1]) if j[0] == 'n' else j[1], *j[2:])


class Model:
    """A workbook without a file: sheet is a list of rows. 5: old row 5 as we have put it. [5, {"3": cell}]: the same with other
    cells. [null, {"1": cell}]: a new row. Rows and columns count from 1. null instead of a cell: empty."""

    def __init__(self, table, rows, **more):
        self.sheets, self.shift, self.by_hand = [('orders', 'x')], more.get('shift', 0), more.get('by_hand', False)
        at = more.get('columns') or list(range(1, table.width + 1))      # where the columns are now. None: deleted
        self.names = [(core.NAME % (table.sha256[:8], c + 1), None, 'orders!$%s:$%s' % (core.column_letters(x), core.column_letters(x)) if x else 'orders!#REF!')
                      for c, x in enumerate(at)]
        self.page = core.Sheet()
        self.page.hidden = {y - 1 for y in more.get('hidden', ())}
        self.page.merged = more.get('merged', [])
        for y, row in enumerate(rows):
            old, new = (row, {}) if isinstance(row, int) else row
            cells = {}
            for c, v in enumerate(table.put[old - 1] if old else ()):
                if v is not None and at[c]:
                    n = core.as_number(table.text[old - 1][c]) if isinstance(v, float) else None
                    cells[at[c] - 1] = core.Cell('n', v, '', n[1], None) if n else core.Cell('s', v, '', None, None)
            for x, j in new.items():
                cells.pop(int(x) - 1, None)
                if j is not None:
                    cells[int(x) - 1] = cell_from(j)
            if cells:
                self.page.rows[y] = cells

    def sheet(self, part):
        return self.page


# ---------------------------------------------------------------- random files

def words(r):
    return r.choice(('Example %s', 'Test %s', 'Sample, %s', '%s "Demo"', '\u0645\u062a\u062c\u0631 %s', "%s' shop", ' %s', '%s\nstreet 5')) % r.choice(
        ('One', 'Two', 'North', 'South', '\u0627\u0644\u0645\u062b\u0627\u0644', 'Ten'))


def price(r):
    return '%.2f' % (r.choice((1, 10, 100, 1000)) * r.random() + .01)


KINDS = {
    'id': lambda r, y: str(100001 + y), 'price': lambda r, y: price(r), 'count': lambda r, y: str(r.randrange(200)),
    'rate': lambda r, y: '%.*f' % (r.randrange(5), r.random() * 3), 'name': lambda r, y: words(r),
    'phone': lambda r, y: r.choice(('07700900%03d', '01632960%03d')) % r.randrange(1000), 'day': lambda r, y: '2026-%02d-%02d' % (r.randrange(1, 13), r.randrange(1, 29)),
    'code': lambda r, y: r.choice(('007', '1-2', '1E5', 'MARCH1', '1.10', '00123', '3/4', 'A-%d' % r.randrange(99), 'TRUE', '-5', '=1+1', '+3', '12:30')),
    'long': lambda r, y: str(r.randrange(10 ** 14, 10 ** 19)), 'comma': lambda r, y: price(r).replace('.', ','),
    'plus': lambda r, y: '+4477009%05d' % r.randrange(10 ** 5) if r.random() < .97 else '07700900%03d' % r.randrange(1000),
    'weight': lambda r, y: r.choice(('%d', '%d', '%d.5', '%d.25', '%d.125')) % r.randrange(40),
    'grouped': lambda r, y: format(r.choice((1, 100, 10000)) * r.random() * 99 + .01, ',.2f'),
    'few': lambda r, y: r.choice(('', '', 'x', '5')), 'empty': lambda r, y: '', 'free': lambda r, y: r.choice((price(r),) * 9 + ('free',)),
    'odd': lambda r, y: r.choice(('-0', '1e400', ' 5', '5 ', '\t5' if r.random() < .1 else 'q', '#N/A', '\u0665', '_x0041_', '0.30000000000000004', '12345678901234567890', "'7"))}


def random_csv(r, sizes=(1, 2, 3, 5, 8, 12, 20), columns=6):
    """-> bytes"""
    kinds = [r.choice(list(KINDS)) for _ in range(r.randrange(columns) + 1)]
    if r.random() < .6:
        kinds[0] = 'id'
    rows = [[k + (str(n) if r.random() < .7 else '') for n, k in enumerate(kinds)]]
    rows += [[KINDS[k](r, y) for k in kinds] for y in range(r.choice(sizes))]
    if r.random() < .15:                                            # equal rows
        rows += [list(r.choice(rows[1:])) for _ in range(2)]
    if r.random() < .15:                                            # rows of different length
        for row in rows[1:]:
            if r.random() < .3:
                del row[r.randrange(1, len(row) + 1):]
            elif r.random() < .1:
                row.append('more')
    if len(rows) > 3 and r.random() < .15:                          # a file without titles
        rows.pop(0)
    separator, end = r.choice(',,;\t|'), r.choice(('\r\n', '\r\n', '\n', '\n', '\r'))
    quotes = r.choice(('needed', 'needed', 'all', 'text', 'some'))
    out = []
    for y, row in enumerate(rows):
        fields = []
        for t in row:
            must = any(ch in t for ch in separator + '"\r\n') or len(row) == 1 and t == ''
            fields.append('"%s"' % t.replace('"', '""') if must or quotes == 'all' or quotes == 'text' and not core.as_number(t) or
                          quotes == 'some' and r.random() < .3 else t)
        out.append(separator.join(fields) + (end if r.random() < .97 else '\n'))
        if r.random() < .02:
            out.append(end)
    text = ''.join(out)
    if r.random() < .2:
        text = text.rstrip('\r\n')
    letters = r.choice(('utf-8', 'utf-8', 'utf-8 mark', 'windows-1256', 'utf-16le'))
    if letters == 'windows-1256' and re.search('[\u0660-\u0669]', text):
        letters = 'utf-8'                                           # that alphabet has no Arabic digits
    data = {'utf-8': lambda: text.encode(), 'utf-8 mark': lambda: b'\xef\xbb\xbf' + text.encode(), 'windows-1256': lambda: text.encode('cp1256'),
            'utf-16le': lambda: b'\xff\xfe' + text.encode('utf-16-le')}[letters]()
    return data


# ---------------------------------------------------------------- random work

def new_cell(r, facts):
    """-> (cell as JSON or None, the text that must be written, or None: it must be asked)"""
    what = r.randrange(9)
    if what == 0:
        return None, ''
    if what == 1 and facts.number:
        places = min(facts.most_places, facts.decimals)
        digits = r.randrange(1, 10 ** 4)
        text = '%d.%0*d' % (digits // 10 ** places, places, digits % 10 ** places) if places else str(digits)
        value = float(text)
        if value == int(value):
            text = '%.*f' % (facts.whole, value)
        ask = (value == int(value) and facts.most_places and facts.biggest and value > 10 * facts.biggest or
               value == int(value) and len(str(int(value))) < facts.length)
        return ['n', repr(value), '', facts.decimals], None if ask else text
    if what == 2:
        days = r.randrange(46000, 47000)
        day = (datetime.date(1899, 12, 30) + datetime.timedelta(days)).isoformat()
        return ['n', repr(float(days)), 'date'], day if facts.date == 'iso' else None
    if what == 3:
        return ['e', r.choice(('#N/A', '#DIV/0!', '#VALUE!', None)), '', None, 'A1/0'], None
    if what == 4:
        return ['n', repr(float(r.randrange(10 ** 15, 10 ** 17)))], None
    if what == 5 and not facts.number:                              # seven digits as a number where the CSV has texts
        value = r.randrange(10 ** 6, 10 ** 7)
        ask = facts.date or facts.plus or not facts.plain or facts.length > 7 or facts.comma or facts.grouped is not None or facts.why == 'spelling'
        return ['n', repr(float(value))], None if ask else str(value)
    text = r.choice(('new', 'new %d' % r.randrange(99), 'Example "Two", new', '0501', '1-3', 'x\ny', '\u0645\u062b\u0627\u0644', ' new '))
    mark = ['mark'] if r.random() < .15 else []                     # typed with ' in front
    if facts.number:
        return ['s', text] + mark, text if text in facts.words else None
    if facts.date:
        return ['s', text] + mark, None
    return ['s', text] + mark, None if facts.mark or mark and facts.some_mark else text


def trip(r, **size):
    """-> (csv bytes, rows for Model, more, answers, order, table that must come out)"""
    while True:
        data = random_csv(r, **size)
        try:
            table = core.Table(data)
            break
        except core.Refused:
            continue
    facts = [core.Facts(table, c) for c in range(table.width)]
    used = len(table.put)
    while used and not any(v is not None for v in table.put[used - 1]):
        used -= 1
    rows = [[y + 1, {}, list(table.text[y])] for y in range(used)]    # old row, new cells, texts that must come out
    order = 'old'
    if not rows:
        return data, [], {}, 'suggested', order, table.text, table
    body = rows[table.head + 1:]
    top = rows[:table.head + 1]
    if body and r.random() < .3:
        r.shuffle(body) if r.random() < .5 else body.sort(key=lambda x: x[2][:1], reverse=r.random() < .5)
        order = r.choice(('new', 'old'))
    for _ in range(r.choice((0, 0, 0, 1, 2))):
        if len(body) > 1:
            body.pop(r.randrange(len(body)))
    for _ in range(r.choice((0,) * 9 + (1, 1, 2))):                 # a whole column gets the form Text, or "Convert to number"
        c = r.randrange(table.width)
        for old, cells, texts in body:
            was = table.put[old - 1][c] if c < len(table.put[old - 1]) else None
            if isinstance(was, float):
                form = core.number_text(was, facts[c].whole if was == int(was) else facts[c].decimals)
                cells[c] = ['s', core.number_text(was, 0)], texts[c] if form == texts[c] else ('twin', form)
            elif was is not None and len(core.loose_numbers(was)) == 1:
                number = float(*core.loose_numbers(was))
                if abs(number) < 1e300:
                    plain = core.number_text(number, 0)
                    cells[c] = ['n', repr(number + 0.0)], texts[c] if plain == texts[c] and abs(number) < 1e15 else ('twin', plain)
    for _ in range(r.choice((0, 1, 1, 2, 3, 5))):
        if body:
            row = r.choice(body)
            c = r.randrange(table.width)
            if c < len(row[2]) or r.random() < .3:
                row[1][c] = new_cell(r, facts[c])
    if body and r.random() < .15:                                   # another row typed over this one
        row = r.choice(body)
        row[1].update((c, new_cell(r, facts[c])) for c in range(len(row[2])) if r.random() < .9)
    fresh = []
    for n in range(r.choice((0, 0, 1, 2))):
        cells = {c: new_cell(r, facts[c]) for c in range(table.width) if r.random() < .8}
        cells = {c: v for c, v in cells.items() if v[0] is not None}
        if cells:
            fresh.append([None, cells, []])
    for f in fresh:
        body.insert(r.randrange(len(body) + 1) if r.random() < .5 else len(body), f)
    if not any(v[0] is not None for _, cells, _ in top + body for v in cells.values()) and not any(
            v is not None and c not in cells for old, cells, _ in top + body if old for c, v in enumerate(table.put[old - 1])):
        return trip(r, **size)                                      # everything was deleted: that is refused
    there = [row[0] for row in body if row[0] is not None]
    moved = there != sorted(there)
    model = [[old, {str(c + 1): v[0] for c, v in cells.items()}] if cells or old is None else old for old, cells, _ in top + body]
    return data, model, {}, 'suggested', order, (table, top + body, used, moved), table


def expected(result, plan, order):
    """The table that must come out: from the plan of the generator, and for every question from the answer that was given"""
    table, rows, used, moved = plan
    moved = moved and result.moved                                  # when the program says that nothing moved, the file has the order of the sheet
    answer = {(q['column'], i['row']): i for q in result.questions() for i in q['items'] if q['column']}
    out_rows = {i['row'] + n for q in result.questions() if q['kind'] in core.NOT_A_CELL for i in q['items'] if i['row'] for n in range(i.get('count', 1))}
    wide = result.review.usual_width
    lines, pairs = [], {row.y + 1: row.source for row in result.review.rows}
    last = max([y for y, (old, cells, _) in enumerate(rows, 1) if any(v is not None for v, _ in cells.values()) or any(
        v is not None and c not in cells for c, v in enumerate(table.put[old - 1] if old else ()))] + [0])
    for y, (old, cells, texts) in enumerate(rows, 1):
        if y in out_rows or y > last:                               # emptied rows at the end look like deleted ones
            continue
        texts = list(texts) + ([''] * wide if old is None else [])
        for c in range(len(texts)) if plan[3] and pairs.get(y) != (old or 0) - 1 else ():
            item = answer.get((c + 1, y))                           # the program took it for another row and asked about a cell that nobody touched
            if item and c not in cells and item['text'] is not None:
                texts[c] = item['text']
        for c, (cell, text) in cells.items():
            while len(texts) <= c and cell is not None:
                texts.append('')
            item = answer.get((c + 1, y))
            if item:
                options = dict(map(tuple, item['options']))
                if item['answer'] is None:
                    raise AssertionError('open question', item)
                text = options[item['answer']]
            elif isinstance(text, tuple) and pairs.get(y) != (old or 0) - 1:    # nothing is left of the old row, or it is one of two equal ones
                text = text[1]
            elif text is None or isinstance(text, tuple):
                same = old and c < len(table.put[old - 1]) and core.same(table.put[old - 1][c], core.value_of(cell_from(cell)))
                if not same:
                    raise AssertionError('row %d, column %d must be asked: %r' % (y, c + 1, cell))
                text = table.text[old - 1][c]
            if c < len(texts):
                texts[c] = text
        lines.append([old, texts])
    if order == 'old' and moved:                                    # the generator knows whether it moved rows. When it did not, every row
                                                                    # must be where the person sees it, whatever the program believes
        lines = in_the_file(lines, result.moved_by, result.moved * 2 > sum(old is not None for old, _ in lines))
    return [t for _, t in lines] + [list(t) for t in table.text[used:]]


def in_the_file(lines, by, is_mixed=False):
    """[old row or None, texts] as they stand in the sheet -> as they stand in the file. A new row stays with the row above it. by: the column by which the
    sheet was sorted. is_mixed: more than half of the rows stand elsewhere. Then it stays only with one of the same kind, or between two rows that belong together, and else it goes to the end"""
    here, end = sorted(old for old, _ in lines if old), max([old for old, _ in lines if old] + [0]) + 1
    kind = lambda texts: (lambda text: core.as_number(text)[0] if core.as_number(text) else text.lower())(texts[by['column'] - 1] if by['column'] <= len(texts) else '')
    out, at = [], 0
    for n, (old, texts) in enumerate(lines):
        if old:
            at = old
        elif by or is_mixed:
            below = next((old for old, _ in lines[n:] if old), None)
            together = below and below == next((old for old in here if old > at), None)
            if not together and not (by and n and kind(texts) != '' and kind(texts) == kind(lines[n - 1][1])):
                at = end
        out.append((at, old is None, n, texts))
    return [(old, texts) for old, _, _, texts in sorted(out)]


def read_with_csv(data, table):
    """The new file as Python's own reader sees it"""
    text = core.decode(data[len(table.letters.mark):], table.letters.name)[len(table.prefix):]
    return [row or [''] for row in csv.reader(io.StringIO(text, newline=''), delimiter=table.separator)]


def finish(data, model, more, order):
    """Answers every question that has no suggestion with its first answer -> (answers, Result)"""
    review = core.Review(Model(core.Table(data), model, **more), data)
    result, answers = review.result('suggested', order), 'suggested'
    if result.csv is None:
        answers = [[q['kind'], q['column'], i['row'], i['answer'] or i['options'][0][0]] for q in result.questions() for i in q['items']]
        result = review.result(answers, order)
    return answers, result


def half_answered(data, model, more, order):
    """No question is answered, and what is clear is written: a row is either the old one as a whole, or it has no question"""
    review = core.Review(Model(core.Table(data), model, **more), data)
    result, whole = review.result(None, order, 'stay'), review.result('suggested', order)
    asked = {i['row'] - 1 for q in result.questions() for i in q['items'] if i['row']}
    raw, finished = review.table.raw, {line.source: line for line, _ in whole.lines if line.source is not None}
    waits = {row.source for row in review.rows if row.y in asked and row.source is not None}
    for line, _ in result.lines:
        if line.source is None:
            if line.y in asked:
                raise AssertionError('a new row with an open question was written')
        elif line.fields != raw[line.source] and (line.source in waits or line.source not in finished or line.fields != finished[line.source].fields):
            raise AssertionError('row %d is neither old nor finished: %r' % (line.source + 1, line.fields))
    if waits - {line.source for line, _ in result.lines}:
        raise AssertionError('a row with an open question is gone')
    # The generator knows which row is which, also where the program can only guess. Every old row that still stands in the sheet is in
    # the file, as it is now or as it was, and never in both ways. When too much of a row was typed over, only the number of rows is known
    old_texts = [tuple(t.replace('\r\n', '\n') for t in row) for row in review.table.text]
    texts = [(line.y, tuple(t.replace('\r\n', '\n') for t in line.texts)) for line, _ in result.lines]
    written = {y: row for y, row in texts if y is not None}
    there, alive, clear = collections.Counter(row for _, row in texts), set(), True
    put = review.table.put
    key = core.key_column(put[review.table.head + 1:review.old_count])
    for y, row in enumerate(model):
        old = row if isinstance(row, int) else row[0]
        if y in written:
            there[written[y]] -= 1
        if old and y < len(review.found) and review.found[y]:
            alive.add(old - 1)
            before, now = put[old - 1], {c: core.value_of(cell) for c, cell in review.found[y].items()}
            equal = sum(v is not None and core.same(v, now.get(c)) for c, v in enumerate(before))
            clear = clear and key is not None and (core.same((before[key:key + 1] or [None])[0], now.get(key)) and equal > 1 or equal * 2 > core.filled(before))
            if y not in written:
                there[old_texts[old - 1]] -= 1
    if sum(any(row) for _, row in texts) < sum(any(old_texts[i]) for i in alive):
        raise AssertionError('%d rows stand in the sheet, %d in the file' % (len(alive), len(texts)))
    if not clear:
        return
    if min(there.values(), default=0) < 0:
        raise AssertionError('a row is lost, and nobody has decided it: %r' % [f for f, n in there.items() if n < 0])
    if there - collections.Counter(row for i, row in enumerate(old_texts) if i not in alive):
        raise AssertionError('a row is there as it was and as it is now')


def one(r, **size):
    """-> (data, model, answers, order, Result). AssertionError when the CSV is not what the generator expects"""
    data, model, more, _, order, plan, table = trip(r, **size)
    answers, result = finish(data, model, more, order)
    if model:
        half_answered(data, model, more, order)
        if plan[3] and any(q['kind'] == 'alone' for q in result.questions()):
            return data, model, answers, order, result              # rows were shuffled, and hardly any had more than one cell: asked, and not known better
        want, got = expected(result, plan, order), read_with_csv(result.csv, table)
        lost = any(not row.sure for row in result.review.rows)      # too much was changed: the program sees a new row or guesses
        guessed = [row.source for row in result.review.rows] != [None if row[0] is None else row[0] - 1 for row in plan[1]][:len(result.review.rows)]
        def clean(rows):
            rows = [[t.replace('\r\n', '\n') for t in row] for row in rows]
            if lost or plan[3] and guessed or max(often.values(), default=1) > 1:       # there a number gets the decimals of its column.
                                                                    # And of two rows with 2 and 2.0 nobody knows which one was which
                rows = [[str(float(t)) if core.as_number(t) else t for t in row] for row in rows]
            for row in rows:
                while len(row) > 1 and row[-1] == '':               # a row where everything changed counts as a new row, and new
                    row.pop()                                       # rows have the usual number of fields
            # After sorting nobody can know which of two equal rows was which, or which row it was when everything in it was typed over
            return sorted(rows) if order == 'old' and plan[3] and guessed else rows
        lines = collections.Counter(tuple(line.fields) for line, _ in result.lines)
        seen = [tuple(v for v in row if v is not None) + tuple(c for c, v in enumerate(row) if v is not None) for row in table.put]
        often = collections.Counter(seen)                           # of two equal rows nobody knows which one was touched
        if not (plan[3] and guessed) and any(tuple(table.raw[y - 1]) not in lines for y in model if isinstance(y, int) and seen[y - 1] and often[seen[y - 1]] == 1):
            raise AssertionError('a row that nobody touched has other bytes')
        if order == 'old' and result.moved:
            sources = [line.source for line, _ in result.lines if line.source is not None]
            if sources != sorted(sources):
                raise AssertionError('the old order is lost')
        odd = any('"' in f and core.text_of(f) == f for row in table.raw for f in row)     # Python reads illegal quotes in its own way
        if clean(want) != clean(got) and not odd:
            raise AssertionError('want %r\ngot  %r' % (clean(want), clean(got)))
    return data, model, answers, order, result


def columns_one(r, **size):
    """Work on columns: new ones between the others and at the ends, empty ones, moved and deleted ones, in files with short and long rows.
    The model knows only which text belongs below which title. -> (data, model, more, answers, Result)"""
    while True:
        data = random_csv(r, **size)
        try:
            table = core.Table(data)
        except core.Refused:
            continue
        used = max([y + 1 for y, row in enumerate(table.put) if any(v is not None for v in row)], default=0)
        if used and table.width > 1:
            break
    sheet, texts = list(range(table.width)), {}                     # sheet: the columns from left to right. A new one has a name. texts: (row, column) -> text
    for n in range(r.choice((1, 1, 2, 2, 3, 4))):
        what = r.choice(('filled', 'filled', 'empty', 'moved', 'deleted'))
        if what == 'filled':
            sheet.insert(r.randrange(len(sheet) + 1) if r.random() < .7 else len(sheet), 'new%d' % n)
            for y in range(used):
                if r.random() < (.9 if y == table.head else .6) and (any(table.text[y]) or r.random() < .1):
                    texts[y, 'new%d' % n] = r.choice(('yes', 'M', 'size %d' % r.randrange(9), 'a, "b"', '0501'))
        elif what == 'empty':
            sheet.insert(r.randrange(len(sheet) + 1), 'empty%d' % n)
        elif what == 'moved':
            c = sheet.pop(r.randrange(len(sheet)))
            sheet.insert(r.randrange(len(sheet) + 1), c)
        elif sum(isinstance(c, int) for c in sheet) > 1:
            sheet.remove(r.choice([c for c in sheet if isinstance(c, int)]))
    cells = {(y, c): ['s', t] for (y, c), t in texts.items() if c in sheet}
    texts = {(y, c): t for y, row in enumerate(table.text) for c, t in enumerate(row)}
    texts.update({k: cell[1] for k, cell in cells.items()})
    for _ in range(r.choice((0, 0, 1, 2))):                         # and one or two cells typed in the old columns
        y, c = r.randrange(table.head + 1, used) if used > table.head + 1 else 0, r.choice([c for c in sheet if isinstance(c, int)])
        cell, text = new_cell(r, core.Facts(table, c))
        if cell is not None and text and y > table.head:
            cells[y, c], texts[y, c] = cell, text
    model = [[y + 1, {str(sheet.index(c) + 1): cell for (row, c), cell in cells.items() if row == y}] if any(row == y for row, _ in cells) else y + 1 for y in range(used)]
    more = {'columns': [sheet.index(c) + 1 if c in sheet else None for c in range(table.width)]}
    try:
        review = core.Review(Model(table, model, **more), data, None, ('added', 'deleted', 'moved'))
    except core.Refused as e:
        if e.code == 'sheet-empty' and not any(t for (y, c), t in texts.items() if c in sheet and isinstance(c, int)):
            return data, model, more, [], None                      # the only columns with something in them were deleted
        raise
    first = review.result('suggested')
    answers = [[q['kind'], q['column'], i['row'], r.choice(i['options'])[0] if q['kind'] == 'column' else i['answer'] or i['options'][0][0]] for q in first.questions() for i in q['items']]
    result = review.result(answers)
    inside = {sheet[-1 - a[1]] for a in answers if a[0] == 'column' and a[3] == 'in'}
    chosen = {(i['row'], q['column']): i['text'] for q in result.questions() for i in q['items'] if i['row'] and q['column']}
    for (y, x), text in chosen.items():
        if text is not None:
            texts[y - 1, x - 1 if x > 0 else sheet[-1 - x]] = text
    if result.csv is None or any(q['kind'] in ('alone', 'loose-row', 'total-row', 'shifted-row', 'emptied-row', 'blank-row', 'head') for q in result.questions()):
        return data, model, more, answers, result                   # who the rows are is asked: that is not the matter here
    order = [c for c in sheet if isinstance(c, int) or c in inside]
    last, want, free = max([y for (y, c), t in texts.items() if t and c in order], default=-1), [], set()
    if len(result.removed) - len(result.added) != used - 1 - min(last, used - 1):       # a row that was typed over: one row less and one more
        raise AssertionError('%d rows had only columns that were deleted and stood at the end, and %d are gone' % (used - 1 - last, len(result.removed)))
    for y, old in enumerate(table.text):
        if last < y < used:
            continue
        there = [n for n, c in enumerate(order) if texts.get((y, c)) or isinstance(c, int) and c < len(old) and table.raw[y] != ['']]
        end = max(there, default=-1) + 1
        while 0 < end < len(order) and not isinstance(order[end], int):
            end += 1
        if not any(t and texts.get((y, c)) == t for c, t in enumerate(old) if c in order):
            free.add(len(want))                                     # nothing of the old row is left: that can be a new row too, and then it has all fields
        want.append([texts.get((y, c), '') for c in order[:end]] or [''])
    got = read_with_csv(result.csv, table)

    def clean(rows):
        rows = [[t.replace('\r\n', '\n') for t in row] for row in rows]
        return [row[:max([n + 1 for n, t in enumerate(row) if t], default=0)] if y in free else row for y, row in enumerate(rows)]
    if clean(want) != clean(got) and not any('"' in f and core.text_of(f) == f for row in table.raw for f in row):
        raise AssertionError('columns %r, in the file %r\nwant %r\ngot  %r' % (sheet, order, clean(want), clean(got)))
    return data, model, more, answers, result


WORK = {'cells typed': 'c', 'cells typed, rows added': 'ccia', 'cells typed, rows deleted': 'cccd', 'one deleted, its double added': 'cccdia',
        'all numbers of a column raised': 'r', 'a column raised, two cells typed': 'rcc', 'a column raised, a row added': 'ri', 'a column raised, a row deleted': 'rd',
        'sorted': 's', 'some rows moved': 'm', 'one row moved': 'o'}


def equal_rows(r, work, named=False):
    """The hardest files for the matching of rows: many equal rows, and no column with names (named: with one). One to six changes. Does every
    change come into the file at the place where it was made? -> the place that it got"""
    width, letters, height = r.choice((2, 2, 3, 3, 4, 5)), 'abcdefgh'[:r.choice((2, 3, 5, 8))], r.choice((8, 15, 30, 60))
    kinds = [r.choice(('text', 'text', 'number')) for _ in range(width)]
    raised = r.randrange(width) if work[0] == 'r' else None         # all numbers of one column become another one
    if raised is not None:
        kinds[raised] = 'number'
    value = lambda c: r.choice(letters) if kinds[c] == 'text' else float(r.randrange(len(letters) * 3))
    name = lambda n: ['name %s' % n] if named else []
    old = [name('') + ['title %d' % c for c in range(width)]] + [name(n) + [value(c) for c in range(width)] for n in range(height)]
    order = list(range(1, height + 1))
    if work in 'smo':
        if work == 's':
            order.sort(key=lambda i, c=r.randrange(width) + named: old[i][c], reverse=r.random() < .5)      # like Excel: equal ones keep their order
        else:
            size = 1 if work == 'o' else r.randrange(2, height // 2)
            first, to = r.randrange(height - size + 1), r.randrange(height - size + 1)
            block = order[first:first + size]
            del order[first:first + size]
            order[to:to] = block
    rows = [[0, old[0]]] + [[i, list(old[i])] for i in order]       # [the old row, its values now]
    if raised is not None:
        plus = r.choice((1, 1, 2, 5, 0))
        for _, row in rows[1:]:
            row[raised + named] = row[raised + named] + plus if plus else float(core.rounded(row[raised + named] * 1.1, 2))
    for what in work[1:] if raised is not None else ['c'] * r.choice((0, 1, 1, 2, 3)) if work in 'smo' else [r.choice(work) for _ in range(r.choice((1, 1, 2, 2, 3, 4, 6)))]:
        y = r.randrange(1, len(rows))
        if what == 'c':
            c = r.randrange(width)
            rows[y][1][c + named] = value(c)
        elif what == 'd':
            del rows[y]
        else:                                                       # i: a new row. a: a copy of another one
            rows.insert(y, [None, name('new %d' % len(rows)) + ([value(c) for c in range(width)] if what == 'i' else r.choice(rows[1:])[1][named:])])
    pairs = core.match_rows(old, [row for _, row in rows], 0)
    numbers = [p[0] for p in pairs if p]
    lines = [[p[0] if p else None, row] for p, (_, row) in zip(pairs, rows)]
    moved = len(core._longest_rise(numbers)) < len(numbers)
    if moved:                                                       # chapter 10: the file keeps its order
        lines = in_the_file([[None if i is None else i + 1, row] for i, row in lines], None, 2 * (len(numbers) - len(core._longest_rise(numbers))) > len(numbers))
    if work not in 'smo':
        return 'right' if [row for _, row in lines] == [row for _, row in rows] else 'at another place'
    if order == sorted(order):
        return 'right'
    if not moved:
        return 'nothing moved, says the program: the file follows the sheet'
    want = [row for _, row in sorted(rows, key=lambda row: row[0])]
    double = all(got == row or old.count(old[i]) > 1 for i, (row, (_, got)) in enumerate(zip(want, lines))) and len(lines) == len(want)
    return 'right' if [row for _, row in lines] == want else 'at a row that was equal' if double else 'at another place'


if __name__ == '__main__':
    arguments = [a for a in sys.argv[1:] if not a.startswith('--')]
    count, seed = int((arguments + ['2000'])[0]), int((arguments + ['', '1'])[1])
    seen = collections.Counter()
    if '--equal' in sys.argv:
        for name, work in WORK.items():
            for named in (False, True):
                found = collections.Counter(equal_rows(random.Random('equal %d-%d' % (seed, n)), work, named) for n in range(count))
                print('%-60s %s' % (name + ', and a column with names' * named, ', '.join('%d %s' % (n, what) for what, n in found.most_common())))
        sys.exit()
    if '--columns' in sys.argv:
        for n in range(count):
            try:
                result = columns_one(random.Random('columns %d-%d' % (seed, n)))[-1]
            except Exception as e:
                print('trip %d: %s: %s\n' % (n, type(e).__name__, e))
                seen['wrong'] += 1
                if seen['wrong'] == 4:
                    break
                continue
            seen['trips'] += 1
            if result is None:
                seen['nothing left'] += 1
                continue
            seen['new columns in'] += bool(result.columns_in)
            seen['columns moved'] += [x for x in result.review.now if x is not None] != sorted(x for x in result.review.now if x is not None)
            seen['columns deleted'] += None in result.review.now
            for q in result.questions():
                seen[q['kind']] += 1
        print(dict(seen))
        sys.exit(bool(seen['wrong']))
    for n in range(count):
        r = random.Random('%d-%d' % (seed, n))
        try:
            data, model, answers, order, result = one(r)
        except Exception as e:
            r = random.Random('%d-%d' % (seed, n))
            data, model, more, _, order, plan, table = trip(r)
            print('trip %d: %s: %s' % (n, type(e).__name__, e))
            print('csv   %r\nsheet %s\norder %s\n' % (data, json.dumps(model, ensure_ascii=False), order))
            seen['wrong'] += 1
            if seen['wrong'] == 4:
                break
            continue
        for q in result.questions():
            seen[q['kind']] += 1
        seen['trips'] += 1
        seen['with changes'] += bool(result.changed or result.added or result.removed)
        seen['written'] += result.csv != data
    print(dict(seen))
    sys.exit(bool(seen['wrong']))
