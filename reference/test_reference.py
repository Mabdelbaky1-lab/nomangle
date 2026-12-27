#!/usr/bin/env python3
"""test_reference.py: what proves the reference itself.     python3 test_reference.py"""
import collections
import gzip
import html
import io
import itertools
import json
import os
import random
import re
import sys
import tempfile
import unittest
import unittest.mock
import zipfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import accidents  # noqa: E402
import cases  # noqa: E402
import changes  # noqa: E402
import commit  # noqa: E402
import excel_form as xl  # noqa: E402
import nomangle_core as core  # noqa: E402
import odd_books  # noqa: E402
import second_save  # noqa: E402
import trips  # noqa: E402
import two_doubts  # noqa: E402

REAL = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'vectors', 'real-excel')
SAMPLES = {'1': '1-utf8-bom-comma-crlf.csv', '2': '2-utf8-all-quoted-lf.csv', '3': '3-windows1256-semicolon-crlf.csv', '4': '4-utf8-tab-lf.csv', '5': '5-utf8-20000-rows.csv.gz'}
# the workbooks that Excel really opened on 2026-12-24. Ours have the same parts byte for byte, only the hidden names got the fingerprint
TRIAL = {
    '1': '7859e189e82f36b9d6e2fbfc2287c60f6337543e5afa778dacadf7de42e76584',
    '2': 'f291077c9bf20019e684adf524279c5666e3df7905e68a42d306899de61d92ed',
    '3': 'daf308831cf312efe4b70e6cbcdd7ea14c3c8b3255569ac7d6a52cd70851cdb8',
    '4': '7abf07d9dd2fa208c38467c06c457b6bfd07fe6a1cdf1fbd5416cf396770c9eb',
    '5': '72d26c8c7bb9f75f5a6adfd1f02b618e33184b13c3c50d6636cd782a0c44b8e6'
}
SORT = {'1': ('G', False), '2': ('C', False), '3': ('G', True), '4': ('E', False), '5': ('H', False)}


def read(name):
    with open(os.path.join(REAL, name), 'rb') as f:
        data = f.read()
    return gzip.decompress(data) if name.endswith('.gz') else data


def parts(data):
    with zipfile.ZipFile(io.BytesIO(data)) as z:
        return {n: z.read(n).decode('utf-8') for n in z.namelist()}


def replay(number, stage):
    """The same work as in the trial with the real Excel, done by excel_form.py"""
    table = core.Table(read(SAMPLES[number]))
    book = xl.Book(core.workbook_bytes(table, core.sheet_name(SAMPLES[number].replace('.gz', ''))))
    sheet = book.sheets[0]
    if stage == 'same':
        return book
    first = int(table.text[1][0])

    def row(i):
        return next(y for y in range(1, len(sheet.rows) + 1) if sheet.value(y, 1) == float(first - 1 + i))
    book.put(sheet, row(2), 7, 13.5)
    book.put(sheet, row(3), 3, '\u0627\u0633\u0645 \u062c\u062f\u064a\u062f')
    book.put(sheet, row(5), 5, '1-3')
    column, down = SORT[number]
    book.sort(sheet, xl.number_of(column), descending=down)
    for y, no, price in ((8, 900001.0, 20.0), (2, 900002.0, None), (None, 900003.0, 7.5)):
        if y:
            book.insert_row(sheet, y)
        else:
            y = len(sheet.rows) + 1
        book.put(sheet, y, 1, no)
        book.type(sheet, y, 4, '0501234567')
        book.type(sheet, y, 5, {900001.0: '1-2', 900002.0: 'MARCH1', 900003.0: '007'}[no])
        if price:
            book.put(sheet, y, 7, price)
    book.delete_row(sheet, row(9))
    book.put(sheet, row(7), 7, xl.serial(2026, 12, 24))
    if stage != 'changed':
        book.type(sheet, row(1), 12, 'save 5')
    if stage == 'column':
        book.insert_column(sheet, 4)
    if stage == 'sheets':
        sheet.name = "Shop's orders"
        book.add_sheet('another sheet')
        book.type(book.sheets[1], 1, 1, 'a second sheet')
    return book


def cell_lines(x):
    """The rows as text, with the texts themselves in place of their numbers, and every number in one form"""
    texts = re.findall(r'<si>(.*?)</si>', x['xl/sharedStrings.xml'], re.S)
    sheet = re.search('<sheetData>.*</sheetData>', x['xl/worksheets/sheet1.xml'], re.S).group()
    sheet = re.sub(r'<v>(-?[0-9.]+)</v>', lambda m: '<v>%r</v>' % float(m.group(1)), sheet)
    return re.sub(r't="s"><v>([0-9.]+)</v>', lambda m: 't="s">' + texts[int(float(m.group(1)))], sheet).replace('<row', '\n<row').split('\n')


class Reference(unittest.TestCase):
    maxDiff = 2000

    def test_workbook_is_the_one_that_excel_opened(self):
        for number, name in SAMPLES.items():
            table = core.Table(read(name))
            h = core.hashlib.sha256()
            for part, text in parts(core.workbook_bytes(table, core.sheet_name(name.replace('.gz', '')))).items():
                h.update(part.encode() + b'\0' + text.replace('_nm_%s_' % table.sha256[:8], '_nm_').encode('utf-8') + b'\0')
            self.assertEqual(h.hexdigest(), TRIAL[number], name)

    def test_excel_form_writes_what_excel_wrote(self):
        """So the workbooks of cases.py have the form of the real program: every row is the same text"""
        count = 0
        for f in sorted(os.listdir(REAL)):
            if f.endswith('.xlsx'):
                number, stage = f[:-5].split('-')
                mine, real = cell_lines(parts(replay(number, stage).bytes())), cell_lines(parts(read(f)))
                self.assertEqual(len(mine), len(real), f)
                for a, b in zip(mine, real):
                    self.assertEqual(a, b, f)
                count += 1
        self.assertEqual(count, 15)

    def test_same_cells_as_excel(self):
        """What we put into a cell is what the real Excel saves for it"""
        for number in '1234':
            table = core.Table(read(SAMPLES[number]))
            book = core.Workbook(read(number + '-same.xlsx'))
            rows = book.sheet(book.sheets[0][1]).rows
            ours = {(c.row, c.column): (c.value, c.form) for c in core.cells_of(table)}
            theirs = {(y, x): (c.value, c.places) for y, row in rows.items() for x, c in row.items()}
            self.assertEqual({k: v[0] for k, v in ours.items()}, {k: v[0] for k, v in theirs.items()})
            for place, (value, form) in ours.items():
                if isinstance(value, float):
                    self.assertEqual(core.look_of(form)[1], theirs[place][1])

    def test_every_attack_has_its_verdict(self):
        for c in cases.CASES:
            result = cases.run(c)[1]
            self.assertEqual(cases.verdict(result), c.verdict, c.name)
            if c.name in cases.TEXTS:
                self.assertEqual(cases.text_of(result), cases.TEXTS[c.name], c.name)
        self.assertLessEqual(set(cases.TEXTS), {c.name for c in cases.CASES})

    def test_two_things_wrong_at_once(self):
        self.assertEqual(two_doubts.checked()[1], 0)

    def test_whole_files_written_by_hand(self):
        for e in cases.EXACT:
            self.assertEqual(cases.exact(e), e.new, e.name)

    def test_answers_after_the_next_save(self):
        for s in cases.SAVES:
            result = cases.saved_twice(s)[3]
            self.assertEqual(cases.asked_again(result), s.asked, s.name)
            self.assertEqual(result.csv, s.new, s.name)

    def test_the_save_after_a_writing(self):
        """What is written already never goes back by itself, and the list says what is new against the file on the disk"""
        found = second_save.play(400, 'test')
        self.assertEqual([what for what in found if what.startswith('WRONG')], [])
        for what in ('written', 'nothing changed', 'the clear changes are written, a question is open', 'the questions come first'):
            self.assertGreater(found[what], 100, what)

    def test_remembered_answers_give_the_same_file(self):
        """Unless two new rows are equal and got different answers: then it is asked again"""
        same = 0
        for n in range(1500):
            data, model, answers, order, result = trips.one(random.Random('memory-%d' % n))
            if model:
                review = core.Review(trips.Model(result.table, model), data)
                again = review.result(core.answers_again(review, core.remember(result), order), order)
                self.assertIn(again.csv, (result.csv, None))
                same += again.csv is not None
        self.assertGreater(same, 1400)

    def test_the_look_of_the_sheet_comes_back(self):
        """Widths, hidden columns and the fixed part stay for the next export, and no value changes"""
        for n in range(400):
            r = random.Random('layout-%d' % n)
            table = core.Table(trips.random_csv(r)) if n else core.Table(cases.ORDERS)
            if not table.width:
                continue
            want = core.Layout({c: r.choice((1.5, 9, 30.7109375, 120)) for c in range(table.width) if r.random() < .4},
                               sorted(c for c in range(table.width - 1) if r.random() < .2), r.choice((None, None, (1, 1), (2, 3), (0, 0), (0, 2), (1, 0))))
            data = core.workbook_bytes(table, layout=want)
            book = core.Workbook(data)
            got = core.layout_of(book.sheet(book.sheets[0][1]), list(range(table.width)), table)
            own = core.own_widths(table)
            split = want.frozen and (min(want.frozen[0], table.width - 1), min(want.frozen[1], max(1, len(table.raw))))
            self.assertEqual(got, core.Layout({c: w for c, w in want.widths.items() if w != own[c] and c not in want.hidden}, want.hidden,
                                              None if split == (0, table.head + 1 if table.titles else 0) else split))
            self.assertEqual(core.Review(data, table.data).result('suggested').csv, table.data)

    def test_old_backups_go_and_the_first_one_stays(self):
        with tempfile.TemporaryDirectory() as folder:
            path, home = os.path.join(folder, 'orders.csv'), os.path.join(folder, 'desk')
            os.mkdir(home)
            commit.Disk().new(path, b'0')
            desk = commit.Desk.open(commit.Disk(), home, path, b'0')
            for n in range(1, 41):
                desk.write(b'%d' % n)
            files = sorted(f for f in os.listdir(home) if f != 'state.json')
            self.assertEqual(files, ['backup-0001.csv'] + ['backup-%04d.csv' % n for n in range(21, 41)])
            self.assertEqual([b['file'] for b in desk.state['backups']], files)
            self.assertEqual(desk.versions(), list(range(20, -1, -1)))
            desk.undo(0)
            self.assertEqual(commit.Disk().read(path), b'0')

    def test_backups_that_somebody_touched(self):
        files, desk = commit.start()
        desk.write(b'2', 'monday')
        desk.write(b'3', 'tuesday')
        self.assertEqual([b['about'] for b in desk.state['backups']], ['monday', 'tuesday'])
        files['desk/backup-0002.csv'] = b'saved by Excel'
        with self.assertRaises(commit.Stopped) as e:
            desk.undo()
        self.assertEqual((e.exception.code, files['orders.csv']), ('backup-changed', b'3'))
        desk.undo(0)
        self.assertEqual(files['orders.csv'], commit.BEFORE)
        with self.assertRaises(commit.Stopped) as e:
            desk.undo(0)                                            # that is the CSV as it is now
        self.assertEqual(e.exception.code, 'nothing-to-undo')

    def test_the_state_is_lost_and_no_backup_is_written_over(self):
        for state in (None, b'', b'{}', b'[]', b'\x00\x00\x00\x00'):
            files, desk = commit.start()
            desk.write(b'2')
            del files['desk/state.json']
            if state is not None:
                files['desk/state.json'] = state
            desk = commit.Desk.open(commit.TestDisk(files), 'desk', 'orders.csv', b'2')
            self.assertEqual(desk.versions(), [])
            desk.write(b'3')
            self.assertEqual((files['desk/backup-0001.csv'], files['desk/backup-0002.csv']), (commit.BEFORE, b'2'))
            desk.undo()
            self.assertEqual(files['orders.csv'], b'2')
        with self.assertRaises(commit.Stopped) as e:                # and a folder that cannot be written
            commit.Desk.open(commit.TestDisk({'orders.csv': b'2'}, 1, 'error'), 'desk', 'orders.csv', b'2')
        self.assertEqual(e.exception.code, 'no-backup')

    def test_trying_again_makes_no_second_copy(self):
        files, desk = commit.start()
        desk.write(b'2')
        for _ in range(30):                                         # another program has the CSV open
            disk = desk.disk = commit.TestDisk(files)
            disk.swap = lambda *names: disk.read('not there')
            with self.assertRaises(commit.Stopped) as e:
                desk.write(b'3')
            self.assertEqual((e.exception.code, files['orders.csv'], len(desk.state['backups'])), ('csv-in-use', b'2', 2))
        desk.disk = commit.TestDisk(files)
        desk.undo()                                                 # not to the copy of b'2': that is the CSV as it is now
        self.assertEqual(files['orders.csv'], commit.BEFORE)

    def test_putting_it_back_can_be_stopped_too(self):
        """Another program has the CSV open, and the person presses again. She means the file from before, not the one that stood there meanwhile"""
        files, desk = commit.start(11, 'other')
        with self.assertRaises(commit.Stopped) as e:
            desk.write(commit.AFTER)
        self.assertEqual((e.exception.code, files['orders.csv']), ('check-after', b'other'))
        for _ in range(3):
            disk = desk.disk = commit.TestDisk(files)
            disk.swap = lambda *names: disk.read('not there')
            with self.assertRaises(commit.Stopped) as e:
                desk.put_back()
            self.assertEqual((e.exception.code, files['orders.csv']), ('csv-in-use', b'other'))
        desk.disk = commit.TestDisk(files)
        desk.put_back()
        self.assertEqual((files['orders.csv'], len(desk.state['backups'])), (commit.BEFORE, 2))

    def test_every_odd_workbook_has_its_verdict(self):
        for entry in odd_books.BOOKS:
            self.assertEqual(odd_books.run(entry)[2], entry[2], entry[0])

    def test_a_chart_before_the_copy(self):
        """The names of a copied sheet carry its number, and a sheet that holds only a chart is counted too"""
        case = next(c for c in cases.CASES if c.name == 'worked in a copy of the sheet')
        files = parts(cases.run(case)[0])
        files['xl/workbook.xml'] = files['xl/workbook.xml'].replace('localSheetId="1"', 'localSheetId="2"').replace('<sheets>', '<sheets><sheet name="Chart1" sheetId="9" r:id="rId99"/>')
        files['xl/_rels/workbook.xml.rels'] = files['xl/_rels/workbook.xml.rels'].replace(
            '<Relationship ', '<Relationship Id="rId99" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/chartsheet" Target="chartsheets/sheet1.xml"/><Relationship ', 1)
        report = core.Review(xl.pack(files), case.csv).result().report()
        self.assertEqual((report['result'], report['warnings']), ('same', [['copy-differs', 'orders (2)']]))

    def test_random_trips(self):
        for n in range(3000):
            trips.one(random.Random('test-%d' % n))
            trips.columns_one(random.Random('test-columns-%d' % n))

    def test_files_with_many_equal_rows(self):
        """A change must not land at a double of its row further down. These files are the hardest ones, so a few may go wrong"""
        for name, least in (('cells typed', .999), ('cells typed, rows added', .996), ('cells typed, rows deleted', .997), ('all numbers of a column raised', .999), ('a column raised, two cells typed', .998),
                            ('a column raised, a row added', .98), ('sorted', .85), ('some rows moved', .87), ('one row moved', .83)):
            found = collections.Counter(trips.equal_rows(random.Random('test-equal-%d' % n), trips.WORK[name]) for n in range(1000))
            self.assertGreaterEqual(found['right'], 1000 * least, (name, found))
        for name in trips.WORK:
            found = collections.Counter(trips.equal_rows(random.Random('test-names-%d' % n), trips.WORK[name], True) for n in range(300))
            self.assertGreaterEqual(found['right'], 300 * .99, (name, 'and a column with names', found))

    def test_accidents(self):
        """A column sorted alone, cells pushed up, down or to the side: 9 of 10 are asked, and the suggested answers bring the old file back.
        Of the others the list names every cell, and hardly ever are there five or more. Normal work is not asked about such a move"""
        found = collections.Counter(accidents.judge(*made[:2]) for made in map(accidents.accident, ['test-%d' % n for n in range(1200)]) if made)
        total = sum(found.values())
        self.assertGreater(total, 600)
        self.assertGreater(found['asked, the suggested answers give the old file'], total * .87)
        self.assertLess(found['written, 5 or more changes in the list'], total * .01)
        normal = [accidents.asked_about_a_move(*made[:2]) != 'not asked' for made in map(accidents.work, ['test-%d' % n for n in range(1200)]) if made]
        self.assertLess(sum(normal), len(normal) * .005)

    def test_the_other_order_of_the_rows(self):
        """After sorting, "old" gives the same rows as "new", only elsewhere"""
        for number in '1234':
            data = read(SAMPLES[number])
            review = core.Review(read(number + '-after.xlsx'), data)
            new, old = review.result('suggested', 'new'), review.result('suggested', 'old')
            count = lambda r: collections.Counter(tuple(line.fields) for line, _ in r.lines)
            self.assertEqual(count(new), count(old))
            sources = [line.source for line, _ in old.lines if line.source is not None]
            self.assertEqual(sources, sorted(sources))
            self.assertNotEqual(new.csv, old.csv)

    def test_breaking_off_while_writing(self):
        for work, count in (commit.breaks, 59), (commit.late, 54):
            steps, found = work()
            self.assertEqual(len(found), count)

    def test_backup_and_undo_with_real_files(self):
        with tempfile.TemporaryDirectory() as folder:
            path = os.path.join(folder, 'orders.csv')
            states = [b'a\r\n1\r\n', b'a\r\n2\r\n', b'a\r\n3\r\n']
            with open(path, 'wb') as f:
                f.write(states[0])
            os.mkdir(os.path.join(folder, 'desk'))
            desk = commit.Desk.open(commit.Disk(), os.path.join(folder, 'desk'), path, states[0])
            now = lambda: commit.Disk().read(path)
            self.assertTrue(desk.write(states[1]))
            self.assertFalse(desk.write(states[1]))
            self.assertTrue(desk.write(states[2]))
            desk.undo()
            self.assertEqual(now(), states[1])
            desk = commit.Desk.load(commit.Disk(), os.path.join(folder, 'desk'), path)
            desk.undo()
            self.assertEqual(now(), states[2])
            desk.undo(0)
            self.assertEqual(now(), states[0])
            with open(path, 'ab') as f:
                f.write(b'4\r\n')                                   # another program
            with self.assertRaises(commit.Stopped) as e:
                desk.write(states[2])
            self.assertEqual(e.exception.code, 'csv-changed')
            self.assertEqual(sorted(os.listdir(folder)), ['desk', 'orders.csv'])

    def test_a_quote_that_is_never_closed_is_told(self):
        """With every separator, and never as a file with one column"""
        def opened(text):
            try:
                return core.Table(text.encode('utf-8')).separator
            except core.Refused as e:
                return e.code, e.facts
        for separator in core.SEPARATORS:
            text = 'a;b;c\n1;2;3\n4;5;6\n7;"x;y\n8;9;10\n'.replace(';', separator)
            self.assertEqual(opened(text), ('open-quote', {'line': 4}), text)
            self.assertEqual(opened(text.replace('"', '')), separator)
        for text, result in (('Item;Price\nA;1,50\nB;2,50\nC;"x;3,50\n', ('open-quote', {'line': 4})),    # every comma is a decimal comma
                             ('note;"one\ntwo\n', ','),                                                # no whole row before the quote
                             ('a,b\n1;"x,2\n3,4\n', ','), ('a;b,c\n1;2,3\n4;"x,5\n', ',')):               # nothing is open with commas
            self.assertEqual(opened(text), result, text)

    def test_a_question_keeps_the_file_closed(self):
        for c in cases.CASES:
            result = cases.run(c._replace(options=dict(c.options, answers=None)))[1]
            if not isinstance(result, core.Refused):
                self.assertEqual(result.csv is None, bool(result.questions()), c.name)

    def test_the_last_check_finds_mistakes(self):
        """The engine is broken on purpose, in one place each time. The last check must stop every one of these files"""
        decide, day, encode, rows, match, longest, line = (core.decide, core.day_text, core.encode, core.Result._rows, core.match_rows, core.Result._lines, core.Result._line)
        price, other = cases.put(3, cases.PRICE, 13.5), cases.put(3, cases.CUSTOMER, 'Example, Caf\u00e9')
        paid = cases.do(*[cases.put(y, 9, 'yes') for y in range(1, 10)])

        def one_digit_more(*a):
            text = decide(*a)
            return text + '1' if isinstance(text, str) and text else text

        def a_row_twice(old, new, head):
            pairs = match(old, new, head)
            return pairs[:2] + [pairs[1]] + pairs[3:]

        def without_an_old_row(self):
            return [line for line in longest(self) if line.source != 5]

        def not_in_the_list(self, row, inside, what):
            one, changed, entry, waits = line(self, row, inside, what)
            return one, changed[:-1], entry, waits

        def an_empty_field_more(self, row, inside, what):
            one, changed, entry, waits = line(self, row, inside, what)
            return core.Line(one.fields + [''], one.texts + [''], one.source, one.y, one.origins + [len(one.fields)]), changed, entry, waits

        def the_last_field_lost(self, row, inside, what):
            one, changed, entry, waits = line(self, row, inside, what)
            return core.Line(one.fields[:-1], one.texts[:-1], one.source, one.y, one.origins[:-1]), changed, entry, waits

        def other_places(order):
            def broken(self, row, inside, what):
                one, changed, entry, waits = line(self, row, inside, what)
                mine = [n for n in order(list(range(len(one.fields)))) if n < len(one.fields)]
                return core.Line([one.fields[n] for n in mine], [one.texts[n] for n in mine], one.source, one.y, [one.origins[n] for n in mine]), changed, entry, waits
            return broken
        for name, where, what, broken, edit, answers in (
                ('one digit more', core, 'decide', one_digit_more, price, 'suggested'),
                ('the next day', core, 'day_text', lambda n: day(n + 1), cases.put(3, cases.DATE, cases.serial(2026, 1, 9), 'yyyy-mm-dd'), 'suggested'),
                ('quotes forgotten', core.Review, 'raw_of', lambda self, text, c, old=None: text, other, 'suggested'),
                ('a letter lost', core, 'encode', lambda text, name: encode(text.replace('\u00e9', 'e'), name), other, 'suggested'),
                ('a new row lost', core.Result, '_rows', lambda self, inside: rows(self, inside)[:-1], cases.row(10, *cases.NINE), 'suggested'),
                ('a value of a new column lost', core.Row, 'with_columns', lambda self, cells: self, cases.do(paid, cases.put(20, 9, 'no')), [['column', -9, None, 'in']]),
                ('an old row twice', core, 'match_rows', a_row_twice, price, 'suggested'),
                ('an old row lost', core.Result, '_lines', without_an_old_row, price, 'suggested'),
                ('a change that the list does not name', core.Result, '_line', not_in_the_list, price, 'suggested'),
                ('an empty field more in every row', core.Result, '_line', an_empty_field_more, price, 'suggested'),
                ('the last field of every row lost', core.Result, '_line', the_last_field_lost, price, 'suggested'),
                ('a field in the middle of every row lost', core.Result, '_line', other_places(lambda n: n[:3] + n[4:]), price, 'suggested'),
                ('two fields of every row stand below the title of the other one', core.Result, '_line', other_places(lambda n: n[:3] + [4, 3] + n[5:]), price, 'suggested')):
            case = cases.Case('', name, cases.ORDERS, edit, '', '', {}, {'answers': answers, 'rest': 'stay'})
            self.assertNotIsInstance(cases.run(case)[1], core.Refused, name)
            with unittest.mock.patch.object(where, what, broken):
                result = cases.run(case)[1]
            self.assertEqual(getattr(result, 'code', 'nobody noticed'), 'check-failed', name)

    def test_the_note_is_enough(self):
        """The way back with the note, after JSON, is the way back without it"""
        for number in '1234':
            data = read(SAMPLES[number])
            note = json.loads(json.dumps(core.Table(data).note()))
            a, b = (core.Review(read(number + '-after.xlsx'), data, n).result().report() for n in (note, None))
            self.assertEqual(a, b)

    def test_what_nobody_sees_is_visible(self):
        for text, shown in ((' 13.50  ', '·13.50··'), ('two\r\nlines\nand a\ttab', 'two⏎lines⏎and a→tab'), ('\u200fقهوة', '<U+200F>قهوة'),
                            ('12\u00a0', '12<U+00A0>'), ('one\u2028two\u0085', 'one<U+2028>two<U+0085>'), ('', '(empty)')):
            self.assertEqual(changes.show(text), shown)
        old = 'Soft cotton towel, 500 g for each square metre, washable at 60 degrees, white with blue stripes'
        self.assertEqual(changes.show_pair(old, old.replace('blue', 'green')), ['...degrees, white with blue stripes', '...degrees, white with green stripes'])
        self.assertEqual(changes.show_pair(old, 'a towel'), ['Soft cotton towel, 500 g for each square metre, washable ...', 'a towel'])
        self.assertEqual(changes.show_pair(old, old + ' '), ['...te with blue stripes', '...te with blue stripes·'])

    def test_every_text_comes_back_from_the_xml(self):
        """Also a text that only looks like the number of a sign together with the sign behind it"""
        pieces = ['_', 'x', '_x', '0041', '_x0041', '_x005F_', '\r', '\x01', '\uffff', '&', '<', 'a']
        texts = [''.join(three) for three in itertools.product(pieces, repeat=3)]
        for text in texts:
            written = core.xml_text(text)
            self.assertNotRegex(written, '[\r\x01\uffff]')
            self.assertEqual(core.plain_text(html.unescape(written)), text)

    def test_the_text_and_the_vectors_belong_together(self):
        """Every message, question and attack stands in docs/core.md, and the numbers in the README of the vectors are right"""
        here = os.path.dirname(os.path.abspath(__file__))
        with open(os.path.join(here, '..', 'docs', 'core.md'), encoding='utf-8') as f:
            text = f.read()
        for code, message in list(core.REFUSALS.items()) + list(commit.STOPS.items()) + list(changes.KIND.items()):
            self.assertIn('| `%s` | %s |' % (code, message), text)
        for look in changes.LOOK:
            self.assertIn('`%s`' % look, text)
        for c in cases.CASES:
            self.assertIn('| %s | ' % c.name.replace('_x', '\\_x'), text)
        with open(os.path.join(here, '..', 'vectors', 'README.md'), encoding='utf-8') as f:
            readme = f.read()
        for name, count in re.findall(r'^\| `([0-9]+-[^`]*)`[^|]*\| ([0-9,]+)', readme, re.M):
            path = os.path.join(here, '..', 'vectors', name)
            if name.endswith('.gz'):
                with gzip.open(path, 'rt', encoding='utf-8') as f:
                    found = sum(1 for _ in f) - 1
            else:
                with open(path, encoding='utf-8') as f:
                    data = json.load(f)
                found = len(data['cases']) if 'cases' in data else sum(map(len, data['groups'].values())) if 'groups' in data else len(data) - 5
                if name == '5-decide.json':
                    found = sum(len(c['cells']) for c in data['cases'])
            self.assertEqual(found, int(count.replace(',', '')), name)


if __name__ == '__main__':
    unittest.main()
