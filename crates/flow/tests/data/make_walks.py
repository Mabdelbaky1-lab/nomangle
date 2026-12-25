#!/usr/bin/env python3
"""Plays three people at work, by the rules in reference/, and writes every workbook that they save into walks.jsonl.gz, for the tests of the session.

    python3 -I crates/flow/tests/data/make_walks.py           write it
    python3 -I crates/flow/tests/data/make_walks.py --check   only say whether it is up to date

Excel is played by reference/excel_form.py. It saves in the form of the real Excel, but it is not Excel. All people, products and numbers are invented.

The first line says what the file proves, and then comes one line for each walk. `csv`, `parts` and `answers` are as in vectors/README.md.

    walk, file   who it is, and the name of the CSV
    csv          what stands in it at the beginning
    letters      the alphabet that the person chooses, because the file does not say it
    region       what is set in Windows, as in 12-damage.json
    damage       so many cells Excel alone would change
    foreign      what another program has made of the CSV before the last save can be written
    saves        what the person has saved, one after the other, each as if nothing was written before:
        did      what she has done in Excel since the last time
        parts    the workbook
        counts   cells, added and removed: what is new. unclear: the questions
        clear    the CSV when only this is written, and everything with a question stays as it was
        answers  what she says to the questions, when she does not go back to Excel
        decided  the counts with these answers
        new      the CSV with these answers. null: a question is still open
"""
import base64
import gzip
import io
import json
import random
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.dont_write_bytecode = True
sys.path.insert(0, str(HERE.parents[3] / 'reference'))
import changes  # noqa: E402
import damage  # noqa: E402
import excel_form  # noqa: E402
import nomangle_core as core  # noqa: E402

FILE = HERE / 'walks.jsonl.gz'
PRICE = 5


class Walk:
    """One CSV on its way through the workbook and back"""

    def __init__(self, who, file, csv, region, **more):
        self.csv, table = csv, core.Table(csv)
        self.note, self.columns = table.note(), table.width
        self.book = excel_form.Book(core.workbook_bytes(table, core.sheet_name(file)))
        self.sheet, self.saves = self.book.sheets[0], []
        cells = damage.damage(table, region)['cells'].values()
        self.head = {'walk': who, 'file': file, **data('csv', csv), 'region': region._asdict(), 'damage': sum(n for n, _ in cells), **more}

    def type(self, row, column, typed):
        self.book.type(self.sheet, row, column, typed)

    def put(self, row, column, value):
        self.book.put(self.sheet, row, column, value)

    def save(self, did, answers=()):
        """She presses save in Excel. answers: what she says in our window"""
        parts, answers = self.book.parts(), list(answers)
        book = excel_form.pack(parts)

        def result(answers, rest='wait'):
            return core.Review(book, self.csv, self.note).result(answers, 'old', rest)

        self.saves.append({'did': did, 'parts': as_texts(parts), 'counts': counts(result([])), **data('clear', result([], 'stay').csv),
                           'answers': answers, 'decided': counts(result(answers)), **data('new', result(answers).csv)})

    def line(self):
        return {**self.head, 'saves': self.saves}


def counts(result):
    found = changes.groups(result)['counts']
    return {name: found[name] for name in ('cells', 'added', 'removed', 'unclear')}


def data(name, content):
    """As text when the bytes are its UTF-8 form, else as base64"""
    try:
        return {name: content if content is None else content.decode('utf-8')}
    except UnicodeDecodeError:
        return {name + '64': base64.b64encode(content).decode('ascii')}


def as_texts(parts):
    texts = {}
    for name, content in parts.items():
        texts.update({name: content} if isinstance(content, str) else {name + '|64': base64.b64encode(content).decode('ascii')})
    return texts


# ---- Sara has a shop. She sorts by price and changes 40 prices, and two of them go wrong

def products():
    dice = random.Random(1)
    things = ['Cardamom coffee', 'Arabic coffee', 'Sidr honey', 'Date syrup', 'Dates', 'Olive soap', 'Rose water', 'Saffron tea', 'Dried mint',
              'Black seed', 'Sesame bars', 'Beeswax candle', 'Clay cup', 'Copper tray', 'Incense burner', 'Linen bag', 'Wool blanket', 'Gift box']
    kinds = ['small', 'large', 'dark', 'light', 'blue', 'green', 'red', 'natural', 'classic', 'fine', 'set of 2', 'set of 6']
    names = ['%s, %s%s' % (thing, kind, choice) for choice in ('', ', 2nd choice') for thing in things for kind in kinds]
    rows = [['SKU', 'Name', 'Size', 'Barcode', 'Price', 'Stock', 'Supplier phone']]
    for i, name in enumerate(names[:411], 1):
        size = dice.choice(['1-2', '3-4', '250 g', '500 g', 'M', 'one size'])
        rows.append(['%04d' % (100 + i), name, size, '20000000%05d' % (i * 7), '%.2f' % (dice.randrange(300, 9900, 25) / 100),
                     str(dice.randrange(0, 200)), '0770090%04d' % (i % 37 + 100)])
    return '\n'.join(','.join('"%s"' % value for value in row) for row in rows).encode('utf-8') + b'\n'


def sara(form_stays):
    """form_stays: Excel does not make a date of a cell when 5-5 is typed into it. It depends on the form that the cell has"""
    walk = Walk('Sara', 'products.csv', products(), damage.US, form_stays=form_stays)
    walk.book.form_stays = form_stays
    walk.book.sort(walk.sheet, PRICE)
    wrong = {13: lambda price: price.replace('.', ''), 27: lambda price: price.split('.')[0] + '-5'}
    right = {}
    for row in range(2, 42):
        price = '%.2f' % (round(walk.sheet.value(row, PRICE) * 1.05 * 20) / 20)
        walk.type(row, PRICE, wrong[row](price) if row in wrong else price)
        if row in wrong:
            right[row] = price
    walk.save('sorts by price and types 40 prices. In one the point is missing, and in one it is a "-"')
    for row, price in right.items():
        walk.type(row, PRICE, price)
    walk.save('types both once more', [] if form_stays else [['date', PRICE, None, 'new']])
    return walk.line()


# ---- Huda works in an office, on a PC with an Arabic Windows

def staff():
    dice = random.Random(2)
    first = 'سمير هالة ماجد ليلى عادل منى رامي دينا فادي سلمى وائل نجلاء باسم رنا طارق عبير'.split()
    jobs = 'المحاسبة المبيعات المستودع الصيانة الاستقبال'.split()
    rows = [['الرقم الوظيفي', 'الاسم', 'القسم', 'الجوال', 'تاريخ التعيين', 'الراتب']]
    for i in range(64):
        rows.append(['%05d' % (i + 1), '%s النموذجي %s' % (first[i % 16], 'أ ب ج د'.split()[i // 16]), jobs[i % 5], '0500000%03d' % (i + 100),
                     '%02d/%02d/%d' % (dice.randrange(1, 28), dice.randrange(1, 13), dice.randrange(2015, 2026)), str(dice.randrange(40, 160) * 100)])
    return '\r\n'.join(';'.join(row) for row in rows).encode('cp1256') + b'\r\n'


def huda():
    csv = staff()
    walk = Walk('Huda', 'الموظفون.csv', csv, damage.Region('.', ';', 'dmy', '/', 'windows-1256'), letters='windows-1256',
                **data('foreign', csv + b'00066;x;x;0500000999;01/01/2026;5000\r\n'))
    for row, pay in ((5, '7300'), (18, '9100'), (40, '12500')):
        walk.type(row, 6, pay)
    walk.book.insert_row(walk.sheet, 66)
    for column, value in enumerate(['00065', 'ڤيفيان النموذجي', 'المبيعات', '0501234567'], 1):
        walk.type(66, column, value)
    walk.put(66, 5, '01/12/2026')
    walk.put(66, 6, '٧٥٠٠')
    walk.save('changes three salaries and adds a person: a letter that the alphabet does not have, and a salary in Arabic digits')
    walk.type(66, 2, 'فيفيان النموذجي')
    walk.put(66, 6, 7500)
    walk.save('writes the name and the salary in another way')
    return walk.line()


# ---- Omar opens a file out of a Git project. Two cells and one row, and nothing else may be new in it

def countries():
    names = 'Alland Borland Corland Dorland Estland Forland Gorland Harland Inland Jorland Karland Lorland'.split()
    rows = ['code,name,dial,active,note']
    for i, name in enumerate(names):
        rows.append('%s,%s,00%d,true,%s' % (name[:2].upper(), name, 900 + i, '"small, but nice"' if i % 4 == 0 else ''))
    return '\n'.join(rows).encode('utf-8')                          # no line end at the end, as many editors leave it


def omar():
    walk = Walk('Omar', 'countries.csv', countries(), damage.US)
    walk.type(4, 3, '00950')
    walk.type(7, 5, 'new note')
    for column, value in enumerate(['MO', 'Morland', '00912', 'true'], 1):
        walk.type(14, column, value)
    walk.save('changes two cells and adds a country')
    return walk.line()


HEAD = {'proves': 'Three people open a CSV, work in Excel and save. What the list must count, and what must stand in the CSV afterwards.', 'rules': core.RULES}

if __name__ == '__main__':
    walks = [sara(False), sara(True), huda(), omar()]
    text = ''.join(json.dumps(line, ensure_ascii=False, separators=(',', ':')) + '\n' for line in [HEAD] + walks).encode('utf-8')
    if '--check' not in sys.argv:
        out = io.BytesIO()
        with gzip.GzipFile('', 'wb', 9, out, 0) as packed:          # no name and no time in it: the same bytes every time
            packed.write(text)
        FILE.write_bytes(out.getvalue())
    elif not FILE.exists() or gzip.decompress(FILE.read_bytes()) != text:
        sys.exit('walks.jsonl.gz is not up to date')
    for walk in walks:
        print(walk['walk'], walk['damage'], *(tuple(save['decided'].values()) for save in walk['saves']))
