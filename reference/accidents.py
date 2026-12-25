#!/usr/bin/env python3
"""accidents.py: random files, and in each one a mistake that people make in Excel without seeing it: one column sorted alone, all
columns sorted but one, a cell deleted or inserted so that the others of its column or row move. The values are all right, but they
stand in other rows or columns, and no single cell looks wrong. Is it asked? And do the suggested answers bring the old file back?

    python3 accidents.py 4000 1               4,000 files with the seed 1: a table with the results
    python3 accidents.py --work 4000 1        the other side: normal work, where nothing moved. Nobody should be asked
"""
import collections
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import excel_form as xl  # noqa: E402
import nomangle_core as core  # noqa: E402
import trips  # noqa: E402

KINDS = ('one column sorted', 'all but one sorted', 'cell deleted, column moves up', 'the same at two places', 'cell inserted, column moves down',
         'cell deleted, row moves left', 'cell inserted, row moves right')
BIG = {'alone', 'shifted-row'}                                      # the questions that name such an accident


def accident(seed):
    """-> (the CSV, the workbook, the kind), or None when nothing came of it"""
    r = random.Random('accident %s' % seed)
    data = trips.random_csv(r, sizes=(5, 8, 12, 20, 40))
    try:
        table = core.Table(data)
    except core.Refused:
        return None
    book = xl.Book(core.workbook_bytes(table))
    sheet = book.sheets[0]
    high, wide, top = len(sheet.rows), table.width, table.head + 2
    if high < 5 or wide < 2:
        return None
    kind, y, x = r.choice(KINDS), r.randrange(top, high + 1), r.randrange(1, wide + 1)
    show = lambda: [[sheet.value(b, a) for a in range(1, wide + 1)] for b in range(1, high + 1)]
    before = show()
    if kind == KINDS[0]:
        book.sort(sheet, x, top=top, columns=[x], descending=r.random() < .5)
    elif kind == KINDS[1]:
        others = [c for c in range(1, wide + 1) if c != x]
        book.sort(sheet, r.choice(others), top=top, columns=others, descending=r.random() < .5)
    elif kind in KINDS[2:4]:
        book.push(sheet, y, x, 'up')
        if kind == KINDS[3]:
            book.push(sheet, r.randrange(top, high + 1), x, 'up')
    else:
        book.push(sheet, y, x, {KINDS[4]: 'down', KINDS[5]: 'left', KINDS[6]: 'right'}[kind])
    moved = sum(a != b for old, new in zip(before, show()) for a, b in zip(old, new))
    return (data, book.bytes(), kind) if moved > 2 else None


WORK = ('one value filled down', 'a word changed here and there', 'a column with new numbers', 'numbers 1, 2, 3 filled down', 'a part of a column cleared', 'empty cells filled',
        'two cells exchanged', 'one row copied over another', 'rows deleted and new ones added', 'everything sorted, then a few cells typed', 'a column copied into another')


def work(seed):
    """The same with normal work"""
    r = random.Random('work %s' % seed)
    data = trips.random_csv(r, sizes=(5, 8, 12, 20, 40))
    try:
        table = core.Table(data)
    except core.Refused:
        return None
    book = xl.Book(core.workbook_bytes(table))
    sheet = book.sheets[0]
    high, wide, top = len(sheet.rows), table.width, table.head + 2
    if high < 5 or wide < 2:
        return None
    kind, x, y = r.choice(WORK), r.randrange(1, wide + 1), r.randrange(top, high + 1)
    here, some = lambda: sheet.value(r.randrange(top, high + 1), x), range(y, min(high, y + r.randrange(2, 12)) + 1)
    if kind == WORK[0]:
        value = here()
        for n in some:
            book.put(sheet, n, x, value)
    elif kind == WORK[1]:
        for n in range(top, high + 1):
            if r.random() < .3:
                book.put(sheet, n, x, here())
    elif kind == WORK[2]:
        for n in range(top, high + 1):
            book.put(sheet, n, x, float(r.randrange(1, 100000)) / 100)
    elif kind == WORK[3]:
        for n in some:
            book.put(sheet, n, x, float(n - y + 1))
    elif kind == WORK[4]:
        for n in some:
            book.put(sheet, n, x, None)
    elif kind == WORK[5]:
        for n in range(top, high + 1):
            if sheet.value(n, x) is None:
                book.put(sheet, n, x, here())
    elif kind == WORK[6]:
        n = r.randrange(top, high + 1)
        a, b = sheet.value(y, x), sheet.value(n, x)
        book.put(sheet, y, x, b)
        book.put(sheet, n, x, a)
    elif kind == WORK[7]:
        n = r.randrange(top, high + 1)
        for c in range(1, wide + 1):
            book.put(sheet, n, c, sheet.value(y, c))
    elif kind == WORK[8]:
        for _ in range(r.randrange(1, 4)):
            book.delete_row(sheet, r.randrange(top, len(sheet.rows) + 1))
        for n in range(r.randrange(1, 4)):
            for c in range(1, wide + 1):
                book.put(sheet, len(sheet.rows) + (c == 1), c, sheet.value(r.randrange(top, len(sheet.rows) + 1), c))
    elif kind == WORK[9]:
        book.sort(sheet, x, top=top, descending=r.random() < .5)
        for _ in range(3):
            book.put(sheet, r.randrange(top, high + 1), r.randrange(1, wide + 1), here())
    else:
        to = r.randrange(1, wide + 1)
        for n in range(top, high + 1):
            book.put(sheet, n, to, sheet.value(n, x))
    return data, book.bytes(), kind


def judge(data, workbook):
    """-> what happened, in a few words"""
    result = core.Review(workbook, data).result('suggested')
    kinds = {q['kind'] for q in result.questions()}
    if result.csv == data:
        return 'asked, the suggested answers give the old file' if kinds else 'the file is as it was'
    if any(any(r['cells']) for r in result.removed) and kinds & BIG:
        return 'asked, but a row is gone (the list names it)'
    if kinds & BIG:
        return 'asked, and empty lines are gone or a row needs an answer'
    size = len(result.changed) + len(result.added) + len(result.removed)
    if kinds:
        return 'another question'
    return 'written, %s in the list' % ('1 to 4 changes' if size < 5 else '5 or more changes')


def asked_about_a_move(data, workbook):
    big = {q['kind'] for q in core.Review(workbook, data).result('suggested').questions()} & BIG
    return 'asked: ' + ' and '.join(sorted(big)) if big else 'not asked'


def main():
    arguments, normal = [a for a in sys.argv[1:] if a != '--work'], '--work' in sys.argv
    count, seed = int(arguments[0]) if arguments else 1000, arguments[1] if arguments[1:] else '1'
    found = collections.defaultdict(collections.Counter)
    for n in range(count):
        made = (work if normal else accident)('%s-%d' % (seed, n))
        if made:
            found[made[2]][(asked_about_a_move if normal else judge)(*made[:2])] += 1
    total = collections.Counter()
    for kind in WORK if normal else KINDS:
        print('%s: %d' % (kind, sum(found[kind].values())))
        for what, times in found[kind].most_common():
            print('    %5d  %s' % (times, what))
        total += found[kind]
    print('all: %d' % sum(total.values()))
    for what, times in total.most_common():
        print('    %5d  %s' % (times, what))


if __name__ == '__main__':
    main()
