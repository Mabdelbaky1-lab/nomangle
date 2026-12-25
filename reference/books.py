#!/usr/bin/env python3
"""books.py: random work in whole workbooks, in the form in which Excel saves them (excel_form.py), with random answers. The result is
what the reference says. So these cases do not prove the reference: they compare a second program with it, over everything at once.

    python3 books.py 5000 7 more.gz              5,000 workbooks with the seed 7, in the format of 8-attacks.jsonl.gz
    python3 books.py --damaged 5000 7 more.gz    the same with small damage inside their XML: read right, or refused
    node ../vectors/check.mjs more.gz            does the second program say the same?"""
import base64
import collections
import gzip
import json
import os
import random
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import excel_form as xl  # noqa: E402
import nomangle_core as core  # noqa: E402
import trips  # noqa: E402
from excel_form import Err, Formula, Iso, Rich  # noqa: E402

READ = re.compile(r'\[Content|xl/(workbook\.xml|_rels/workbook|styles|sharedS|worksheets/sheet)')       # the parts that the reader needs
TYPED = ('12.5', '1,234.50', '5%', '$5', '$1,250.00', '3/4', '1-2', 'MARCH1', '2026-12-24', '24/12/2026', '12/24/2026', '12:30', 'TRUE', 'false', '1e5', '00123', "'0123", '-5', '(5)', ' 7 ', '7 ',
         'new', 'new text', '', '0', '1250', '100001', '100002', '46380', '0.1', '99999', '12345678901234567890', '1 250', '12,75', '\u0665', '\u200e5', 'a\nb', '"q"', '5/1/30', '#N/A')
TEXTS = ('new', 'x', 'Example New', '0501', ' edge', 'edge ', 'a\nb', '\u0645\u062b\u0627\u0644', '=1+1', "'5", '-', '1.10', '12,50', '2026-01-05', '2026-02-30', '\u200f5', 'TRUE', '\u06cc')
NUMBERS = (0, 1, 5, 7.25, 12.5, 0.99, 1250, 46380, 46380.5, 20000, 100001, 100003, -3, -12.75, 1e15, 1.5e-16, 0.1 + 0.2, 1 / 3, 2 / 3 * 100, 99999.995, 7700900109, 0.05, 60, 0.5)
FORMS = (None, None, None, '0', '0.00', '#,##0.00', '0%', 'mm-dd-yy', '00000', '0.00E+00', '@', '# ?/?', '"$"#,##0.00', 'yyyy\\-mm\\-dd\\ hh:mm', '0 "pcs"', '#,##0.00;[Red]-#,##0.00', ';;;', 'General')
FORMULAS = ('A2*2', 'SUM(A2:A5)', '[price]*2', 'B2', 'IF(A2,1,"")', '_xlfn.XLOOKUP(1,A:A,B:B)')


def value(r):
    n = r.randrange(12)
    if n < 4:
        return float(r.choice(NUMBERS))
    if n < 7:
        return r.choice(TEXTS)
    if n == 7:
        return r.choice((True, False))
    if n == 8:
        return r.choice((Err('#N/A'), Err('#DIV/0!'), Iso('2026-12-24'), Iso('2026-12-24T12:30:00')))
    if n == 9:
        return Rich(('Example ', 'bold', ' text'))
    return Formula(r.choice(FORMULAS), r.choice((float(r.choice(NUMBERS)), float(r.choice(NUMBERS)), 'text', '', None, Err('#REF!'), True)))


def step(r, book, sheet):
    """One thing that a person does"""
    h, w = max(len(sheet.rows), 1), max([max(row) for row in sheet.rows if row] or [1])
    y, x, n = r.randrange(1, h + 1), r.randrange(1, w + 1), r.randrange(108)
    if n < 14:
        book.form_stays = r.random() < .5
        book.type(sheet, y, x, r.choice(TYPED))
    elif n < 30:
        book.put(sheet, y, x, value(r), r.choice(FORMS))
    elif n < 34:                                                    # one formula that fills many cells
        rows = r.choice((2, 3))
        book.put(sheet, y, x, Formula('A1:A9*2', float(r.choice(NUMBERS)), '%s%d:%s%d' % (xl.letters(x), y, xl.letters(x), y + rows)))
        for k in range(1, rows + 1):
            book.put(sheet, y + k, x, float(r.choice(NUMBERS)))
    elif n < 38:
        book.insert_row(sheet, y)
        if r.random() < .6:
            for c in range(1, w + 1):
                book.put(sheet, y, c, value(r))
    elif n < 44:
        if h > 1:
            book.delete_row(sheet, y)
    elif n < 47:
        book.clear_row(sheet, y)
    elif n < 50:
        book.move_row(sheet, y, r.randrange(1, h + 1))
    elif n < 54:                                                    # a new row below, sometimes a copy of an old one, sometimes behind empty rows
        at, source = h + r.choice((1, 1, 1, 2, 4)), r.choice((None, y))
        for c in range(1, w + 1):
            if r.random() < .85:
                book.put(sheet, at, c, value(r) if source is None or r.random() < .2 else sheet.value(source, c))
    elif n < 57:
        book.put(sheet, h + r.choice((1, 2)), x, r.choice((Formula('SUM(%s2:%s%d)' % (xl.letters(x), xl.letters(x), h), 99.5), 'a remark')))
    elif n < 64:
        below = min(2, h)
        book.sort(sheet, x, top=r.choice((below, below, below, 1)), columns=r.choice((None, None, None, [x])), descending=r.random() < .3)
    elif n < 72:                                                    # a column that the CSV does not have
        at = r.choice((x, x, w + 1, w + 1, w + 3))
        if at == x:
            book.insert_column(sheet, x)
        if r.random() < .85:
            form = r.choice(FORMS)
            for k in range(1, h + 1 + r.choice((0, 0, 3))):
                if r.random() < r.choice((.2, .9)):
                    book.put(sheet, k, at, 'title' if k == 1 and r.random() < .8 else value(r), form)
    elif n < 75:
        if w > 1:
            book.delete_column(sheet, x)
    elif n < 78:
        if w > 1 and max([k for k, _, _ in sheet.columns] or [0]) >= w:
            book.move_column(sheet, x, r.randrange(1, w + 1))
    elif n < 81:
        book.merge(sheet, '%s%d:%s%d' % (xl.letters(x), y, xl.letters(min(w, x + r.randrange(3))), y + r.randrange(3)))
    elif n < 85:
        sheet.hidden |= {r.randrange(1, h + 1) for _ in range(r.randrange(1, 4))}
    elif n < 87:
        sheet.hidden_columns.add(x)
    elif n < 91:
        copy = book.copy_sheet(sheet, r.choice(('%s (2)' % sheet.name[:20], "it's a copy")) + str(len(book.sheets)))
        if r.random() < .5:
            book.put(r.choice((copy, sheet)), y, x, value(r))
    elif n < 93:
        book.put(book.add_sheet('Sheet%d' % (len(book.sheets) + 1)), 1, 1, 'a list')
    elif n < 96:
        sheet.name = r.choice(('new name', 'orders 2026', "it's", 'a!b', '#REF!', '2026', '\u0637\u0644\u0628\u0627\u062a', 'A1'))
    elif n < 97:
        sheet.table = True
    elif n < 99:
        book.manual, book.stale = True, r.random() < .5
    elif n < 100:
        if len(book.sheets) > 1 and sheet in book.sheets:
            book.delete_sheet(sheet)
    elif n < 104:                                                   # cells of one row deleted or inserted, the others move to the side
        if y > 1:
            book.push(sheet, y, r.randrange(1, min(w, 3) + 1), r.choice(('left', 'left', 'right')), r.choice((1, 1, 1, 2, 3, 4)))
    elif h > 1:                                                     # cells of one column deleted or inserted at one place or two
        for _ in range(r.choice((1, 2))):
            book.push(sheet, r.randrange(2, h + 1), x, r.choice(('up', 'up', 'down')), r.choice((1, 1, 2)))


def answered(r, questions):
    """Some questions with an answer, right or wrong ones, for one cell or for all of a kind"""
    out = []
    for q in questions:
        every = r.random() < .5
        for item in q['items'][:1] if every else q['items']:
            if r.random() < .85:
                text = {'text': r.choice(('5', '7.50', 'my text', '', '\u4e2d', ' a', 'x\ny'))}
                out.append([q['kind'], q['column'], None if every else item['row'], text if r.random() < .15 else r.choice([o[0] for o in item['options']] or ['empty'])])
    return out


PIECES = ('<', '>', '&', '"', "'", '<!-- x -->', '<?x?>', '&#0;', '&#x1F600;', '&#xD83D;', '&lt;', '&foo;', '&#65;', '&#65', '\0', '\7', '_x000D_', '_x0007_', '</c>', '<c>', '<c/>', '<v>', '</v>', '<v/>', '<row>',
          '</row>', '<row/>', ' r="A1"', ' r="B2"', ' r="C9"', ' r=""', ' t="s"', ' t="b"', ' t="e"', ' t="str"', ' t="n"', ' s="99"', ' s="1"', ' s="-1"', '\u0661', '\u00a0', ' ', '\n', '\r\n', '\t', '\ufeff', '\ufffe',
          ' xml:space="preserve"', ' x="1"', ' x="1" x="2"', 'x:', ' y:z="1"', ' xmlns=""', ' xmlns="urn:x"', ' xmlns:x="urn:x"', ']]>', '<![CDATA[5]]>', '<f>A1</f>', '<f t="array" ref="A1:C3">A1</f>', '<is><t>x</t></is>',
          '-', '+', '.', 'E5', 'e-3', '0', '7', '9999999999', '1_000', '0x10', 'NaN', 'INF', '1,5', '=', '/', '<mergeCells><mergeCell ref="A1:B2"/></mergeCells>', '<cols><col min="1" max="2" hidden="1"/></cols>',
          '<sheetData/>', '<extLst><x/></extLst>', ' hidden="1"', ' hidden="true"', ' date1904="1"', '<rPh><t>x</t></rPh>', '<r><t>x</t></r>', '<t>x</t>', '\u200f', '%', '#N/A')
VALUES = ('', '0', '1', '2', '3', '-1', 'A1', 'B1', 'B3', 'XFE1', 'a1', 's', 'n', 'x', 'true', '1.5', ' 1', '&amp;')


def damage(r, text):
    for _ in range(r.choice((1, 1, 1, 2, 3))):
        if not text:
            return text
        at, n = r.randrange(len(text)), r.randrange(10)
        found = list(re.finditer({3: r' [A-Za-z:]+="([^"]*)"', 4: r'<(c|row|v|si|t|f|xf|definedName|sheet|Relationship)\b[^>]*?(/>|>.*?</\1>)', 5: r'<[A-Za-z:]+', 6: r'<[A-Za-z:]+'}.get(n, r'<[^>]*>'), text, re.S))
        m = r.choice(found) if found else None
        if n == 0:                                                  # something is missing
            text = text[:at] + text[at + r.randrange(1, 9):]
        elif n == 1:                                                # something stands there twice
            text = text[:at] + text[at:at + r.randrange(1, 60)] + text[at:]
        elif n == 2:
            text = text[:at] + r.choice(PIECES) + text[at:]
        elif m and n == 3:                                          # an attribute with another value, or without
            text = text[:m.start()] + r.choice(('', '%s="%s"' % (m.group(0).split('=')[0], r.choice(VALUES)))) + text[m.end():]
        elif m and n == 4:                                          # an element is missing, or stands there twice
            text = text[:m.start()] + r.choice(('', m.group(0) * 2)) + text[m.end():]
        elif m:                                                     # a piece behind the name of an element, or between two elements
            text = text[:m.end()] + r.choice([p for p in PIECES if p[0] == ' '] if n < 7 else PIECES) + text[m.end():]
    return text


def one(r, damaged=False):
    while True:
        data = trips.random_csv(r, sizes=(1, 2, 3, 4) if damaged else (1, 2, 3, 5, 8, 13), columns=4 if damaged else 6)
        try:
            table = core.Table(data)
            break
        except core.Refused:
            continue
    book = xl.Book(core.workbook_bytes(table, r.choice(('CSV', 'orders', "Tom's list", '\u0637\u0644\u0628\u0627\u062a'))))
    sheet = book.sheets[0]
    for _ in range(r.choice((0, 1, 2) if damaged else (0, 1, 1, 2, 2, 3, 4, 6, 9))):
        step(r, book, sheet)
    if not book.sheets:
        return one(r, damaged)
    for s in book.sheets:
        s.table = s.table and bool(s.rows and s.rows[0])
    how = {'numbers': r.choice(('17', '17', '15', 'E')), 'epoch1904': r.random() < .07, 'strict': r.random() < .1, 'names': r.random() > .05}
    parts = {n: c if isinstance(c, str) else c.decode('utf-8') for n, c in book.parts(**how).items() if READ.match(n)}
    case = {'csv64': base64.b64encode(data).decode(), 'parts': parts, 'allowed': ['added'] + [a for a in ('deleted', 'moved') if r.random() < .5]}
    case['order'], case['rest'] = r.choice(('old', 'old', 'new')), r.choice(('wait', 'stay'))
    if damaged:                                                     # the sheet is hit most often
        which = r.choice([n for n in parts for _ in range(6 if 'sheet1.xml' in n else 3 if 'shared' in n else 2 if 'workbook.xml' in n else 1)])
        parts[which], case['damaged'] = damage(r, parts[which]), which
    try:
        review = core.Review(xl.pack(parts), data, None, tuple(case['allowed']))
        if r.random() < .55:
            case['answers'] = answered(r, review.result([], case['order'], case['rest']).questions())
        result = review.result(case.get('answers', 'suggested'), case['order'], case['rest'])
        case['new64'] = None if result.csv is None else base64.b64encode(result.csv).decode()
        case['report'] = result.report()
    except core.Refused as e:
        case['refused'] = e.code
    return case


def make(count, seed, damaged=False):
    """Every case can be made alone: random.Random('book seed-number')"""
    for n in range(count):
        yield dict([('name', '%s-%d' % (seed, n))], **one(random.Random('%s %s-%d' % ('damaged' if damaged else 'book', seed, n)), damaged))


HEAD = {'proves': 'Random work in whole workbooks, made with a fixed seed by books.py: many things at once, random answers, every order and rest. The fields are those of 8-attacks.jsonl.gz. The expected result is what '
        'the reference says, and check.mjs, the second program, says the same. damaged (only in files made with --damaged): the part with a small damage. There every refusal is as good as another one, but two programs that '
        'both read the workbook must write the same CSV.', 'rules': core.RULES}

if __name__ == '__main__':
    arguments = [a for a in sys.argv[1:] if a != '--damaged']
    seen = collections.Counter()
    with gzip.open(arguments[2], 'wt', encoding='utf-8', compresslevel=6) as f:
        for case in [HEAD] + list(make(int(arguments[0]), arguments[1], '--damaged' in sys.argv)):
            f.write(json.dumps(case, ensure_ascii=False, separators=(',', ':')) + '\n')
            if case is not HEAD:
                seen[case.get('refused') or case['report']['result']] += 1
    print(', '.join('%s %d' % s for s in seen.most_common()))
