#!/usr/bin/env python3
"""nomangle_core.py: the rules of NoMangle as a program that runs. Python 3.9, standard library only, no Excel needed.

This is the reference for the Rust version, not the product. docs/core.md explains every rule. The files in vectors/ are made with
this program. vectors/check.mjs, a second program written from docs/core.md, gives the same answers for everything from the bytes of
the CSV to the questions, the list of changes and the new CSV.
Command line: nomangle.py. The list of changes: changes.py. What Excel alone would damage: damage.py. Backup and undo: commit.py.

SAFETY RULE: the old text of a cell is used again only when the workbook holds exactly the value that we put there.
In every other case the new value is written, or the person is asked. While a question is open, nothing is written.
"""
import bisect
import collections
import copy
import datetime
import decimal
import hashlib
import io
import operator
import os
import posixpath
import re
import unicodedata
import xml.etree.ElementTree as ET
import zipfile

decimal.getcontext().prec = 60
RULES = 1                                                           # goes up when a rule changes. Stands in every note
MAX_BYTES = 256 << 20                                               # of a CSV
MAX_ROWS, MAX_COLUMNS, MAX_TEXT, MAX_BREAKS = 1048576, 16384, 32767, 253     # Excel's own limits
MAX_PARTS, MAX_UNPACKED = 10000, 2 << 30                            # of a workbook
MAX_STRING = 1 << 20                                                # characters of one text in the XML, before unescaping
MAX_CELLS = 30000000                                                # fields of a CSV, filled cells of a sheet


class Refused(Exception):
    """Nothing is opened or written. code: one of REFUSALS. facts: numbers and names for the message"""

    def __init__(self, code, **facts):
        super().__init__(REFUSALS[code].format(**collections.defaultdict(str, facts)))
        self.code, self.facts = code, facts


REFUSALS = {
    # when a CSV is opened
    'empty': 'The file is empty.',
    'too-big': 'The file is bigger than 256 MB.',
    'not-csv': 'This is not a CSV file. It is {what} with the name of a CSV file.',
    'zero-bytes': 'The file holds zero bytes, so it is not plain text. Or it is UTF-16 without the mark that says so.',
    'letters-broken': 'The file says that it is {letters}, but line {line} is not.',
    'letters-mixed': 'The file mixes two kinds of letters. Most of it is UTF-8, line {line} is not.',
    'letters-not-exact': 'With the letters {letters} the file would not come back byte for byte. Please choose other letters.',
    'open-quote': 'In line {line} a quote is opened and never closed.',
    'too-many-rows': 'The file has {rows} rows. A sheet in Excel holds 1,048,576.',
    'too-many-columns': 'The file has {columns} columns. A sheet in Excel holds 16,384.',
    'too-many-cells': 'The file has {cells} cells. NoMangle stops at 30,000,000.',
    'text-too-long': 'The text in row {row}, column {column} is too long for one cell in Excel.',
    # when the workbook comes back
    'newer-rules': 'This file was opened with a newer version of NoMangle. Please use that version.',
    'csv-changed': 'Another program changed the CSV after it was opened. It is not touched.',
    'not-xlsx': 'The workbook has a password, or it was saved in another format than .xlsx.',
    'not-complete': 'Excel has not finished saving the workbook.',
    'broken': 'The workbook has a form that Excel does not write ({detail}).',
    'too-large': 'The workbook is far larger than a table can be ({detail}).',
    'other-file': 'This workbook was made from another CSV file, or from an older state of this one.',
    'sheet-gone': 'The sheet with the CSV was deleted from the workbook.',
    'sheet-empty': 'The sheet with the CSV is empty.',
    'sheet-unknown': 'The workbook lost the marks of NoMangle, and no sheet has exactly the titles of the CSV.',
    'marks-broken': 'The marks of NoMangle in the workbook do not fit together ({detail}).',
    'column-deleted': 'A column was deleted: {columns}.',
    'column-moved': 'Columns stand in another order now.',
    'check-failed': 'The finished CSV did not pass its own check ({detail}). This is a mistake in NoMangle.',
}


# ================================================================ 1. bytes and letters

MARKS = ((b'\xef\xbb\xbf', 'utf-8'), (b'\xff\xfe', 'utf-16le'), (b'\xfe\xff', 'utf-16be'))
WINDOWS = ['windows-%d' % n for n in (1250, 1251, 1252, 1253, 1254, 1255, 1256, 1257, 1258, 874)]
Letters = collections.namedtuple('Letters', 'name mark how')        # how: mark, valid, guess or chosen
_tables = {}


def _windows(name):
    """The 256 letters of an old Windows alphabet, as browsers and encoding_rs have them: an unused byte from 80 to 9F
    is the control character with the same number, any other unused byte is an error."""
    if name not in _tables:
        letters = []
        for b in range(256):
            try:
                letters.append(bytes([b]).decode('cp' + name[8:]))
            except UnicodeDecodeError:
                letters.append(chr(b) if 0x80 <= b <= 0x9f else '\u05ba' if (name, b) == ('windows-1255', 0xca) else None)
        _tables[name] = letters, {c: b for b, c in enumerate(letters) if c is not None}
    return _tables[name]


def decode(data, name):
    """-> text. ValueError when the bytes do not fit"""
    if name in WINDOWS:
        table = _windows(name)[0]
        letters = [table[b] for b in data]
        if None in letters:
            raise ValueError(letters.index(None))
        return ''.join(letters)
    return data.decode({'utf-8': 'utf-8', 'utf-16le': 'utf-16-le', 'utf-16be': 'utf-16-be'}[name])


def encode(text, name):
    """-> bytes. MissingLetter when the alphabet does not have a letter. Never a question mark in its place"""
    if name in WINDOWS:
        table = _windows(name)[1]
        try:
            return bytes(map(table.__getitem__, text))
        except KeyError as e:
            raise MissingLetter(e.args[0])
    return text.encode({'utf-8': 'utf-8', 'utf-16le': 'utf-16-le', 'utf-16be': 'utf-16-be'}[name])


class MissingLetter(Exception):
    pass


def line_of(data, place):
    return len(re.findall(rb'\r\n|\n|\r', data[:place])) + 1


def find_letters(data, system=None):
    """system: the old alphabet of this Windows (GetACP), used only when nothing better is known"""
    for mark, name in MARKS:
        if data.startswith(mark):
            return Letters(name, mark, 'mark')
    if b'\0' in data:
        raise Refused('zero-bytes')
    try:
        data.decode('utf-8')
        return Letters('utf-8', b'', 'valid')
    except UnicodeDecodeError as e:
        bad = e.start
    high = lambda s: sum(b > 127 for b in s)
    if high(data.decode('utf-8', 'ignore').encode('utf-8')) * 2 > high(data):
        raise Refused('letters-mixed', line=line_of(data, bad))
    # Arabic words stand between spaces and separators. In Western words the special letters stand among A to Z
    alone = beside = arabic = 0
    for m in re.finditer(rb'[\x80-\xff]+', data):
        if re.search(rb'[A-Za-z]', data[max(0, m.start() - 1):m.start()] + data[m.end():m.end() + 1]):
            beside += len(m.group())
        elif len(m.group()) > 1:
            alone += len(m.group())
            arabic += sum('\u0600' <= c <= '\u06ff' for c in decode(m.group(), 'windows-1256'))
    if alone > beside and arabic * 10 >= alone * 9:
        return Letters('windows-1256', b'', 'guess')
    if system in WINDOWS and not (system == 'windows-1256' and beside):
        return Letters(system, b'', 'guess')
    return Letters('windows-1252', b'', 'guess')


def find_kind(data):
    """A workbook, a PDF or a web page with the name .csv"""
    if data[:4] == b'PK\x03\x04' or data[:4] == b'\xd0\xcf\x11\xe0':
        raise Refused('not-csv', what='an Excel workbook or another packed file')
    if data[:5] == b'%PDF-':
        raise Refused('not-csv', what='a PDF')
    if re.match(rb'(\xef\xbb\xbf)?[ \t\r\n]*<(!doctype|html|\?xml|table)', data[:200], re.I):
        raise Refused('not-csv', what='a web page or an XML file')


# ================================================================ 2. separators and rows

SEPARATORS = ('\t', ';', ',', '|')                                  # in this order when everything else is equal
_patterns = {}


def _pattern(separator):
    if separator not in _patterns:
        s = re.escape(separator)
        _patterns[separator] = re.compile(
            '(("[^"]*(?:""[^"]*)*"(?!"))[^' + s + '\r\n]*|[^' + s + '\r\n]*)(' + s + '|\r\n|\n|\r|\\Z)')
    return _patterns[separator]


def read_rows(text, separator, limit=None, first_line=1):
    """-> [(raw fields, line end)]. The fields stay as they are, with their quotes. No text at all: no row"""
    rows, quote = rows_before_open_quote(text, separator, limit)
    if quote is not None:
        raise Refused('open-quote', line=len(re.findall('\r\n|\n|\r', text[:quote])) + first_line)
    return rows


def rows_before_open_quote(text, separator, limit=None):
    """-> (rows, the place of the quote that is opened behind them and never closed, or None)"""
    match, rows, fields, pos, size = _pattern(separator).match, [], [], 0, len(text)
    while pos < size:
        m = match(text, pos)
        raw, stop = m.group(1), m.group(3)
        if raw[:1] == '"' and m.group(2) is None:
            return rows, pos
        pos = m.end()
        fields.append(raw)
        if stop == separator:
            if pos == size:                                         # the file ends with a separator: one more empty field
                rows.append((fields + [''], ''))
            continue
        rows.append((fields, stop))
        fields = []
        if limit and len(rows) >= limit:
            break
    return rows, None


def text_of(raw):
    """What a field says. Something after the closing quote is no legal CSV: such a field is shown as it stands"""
    if len(raw) > 1 and raw[0] == raw[-1] == '"':
        inside = raw[1:-1]
        if '"' not in inside:
            return inside
        if '"' not in inside.replace('""', ''):
            return inside.replace('""', '"')
    return raw


def find_separator(text):
    """The separator that gives the most even rows, in the first 200 rows that are not blank. One that leaves text behind closing quotes in
    more than one row of ten comes after the others: "a";"1,50";"x" read with a comma. Last comes one with a quote that is never closed. When
    it is the best all the same, reading the file says where that quote is"""
    best, scores, everywhere = ',', {}, set()                       # everywhere: they stand in the first row, and in nine of ten
    for s in SEPARATORS:
        rows, quote = rows_before_open_quote(text, s, 200)
        rows = [f for f, _ in rows if f != ['']]
        widths = collections.Counter(map(len, rows))
        if widths:
            width, count = max(widths.items(), key=lambda w: (w[1], w[0]))
            if width > 1:
                if len(rows[0]) > 1 and sum(len(f) > 1 for f in rows) * 10 >= len(rows) * 9:
                    everywhere.add(s)
                torn = sum(any(r[:1] == '"' and text_of(r) == r for r in f) for f in rows)
                scores[s] = (quote is None, torn * 10 <= len(rows), count / len(rows), s == '\t', width, -SEPARATORS.index(s))
    if ',' in scores and any(v[2] >= scores[','][2] or s in everywhere for s, v in scores.items() if s != ','):
        lines = [re.sub('"[^"]*"', '', line) for line in re.split('\r\n|\n|\r', text, maxsplit=200)[:200]]
        commas = [m for line in lines for m in re.finditer(',', line)]
        if all(re.match('[0-9],[0-9]', m.string[max(0, m.start() - 1):m.end() + 1]) for m in commas):
            del scores[',']                                         # 12,50;13,20: every comma is a decimal comma
    return max(scores, key=scores.get) if scores else best


# ================================================================ 3. number or text

_number = re.compile(r'-?(?:0|[1-9][0-9]{0,10})(?:\.([0-9]{1,15}))?\Z')
_digits = re.compile(r'[0-9]+\Z')
SPACE = '\t-\r \x85\xa0\u1680\u2000-\u200a\u2028\u2029\u202f\u205f\u3000'            # White_Space of Unicode, as char::is_whitespace in Rust
_space, _edge = re.compile('[%s]' % SPACE), re.compile('[%s]|(?s:.*)[%s]\\Z' % (SPACE, SPACE))
_wide = re.compile(r'[:\[]')                                       # a formula over several cells: SUM(G2:G15), SUBTOTAL(109,[price])
_minus_zero = re.compile(r'-0(\.0+)?\Z')
Form = collections.namedtuple('Form', 'number decimals why row')    # why a column is text: see form_of_column. For a number
#                                                                     column: '', or 'mixed' when 3, 1.5 and 2.25 stand together
_iso = re.compile(r'[0-9]{4}-(0[1-9]|1[0-2])-(0[1-9]|[12][0-9]|3[01])\Z')
_european = re.compile(r'([0-9]{1,2})([/.-])([0-9]{1,2})\2([0-9]{4})\Z')


def as_number(text):
    """-> (value, count of decimals) when the text comes back exactly from the number, else None"""
    m = _number.match(text)
    if not m or _minus_zero.match(text) or len(re.sub('[-.]', '', text).lstrip('0')) > 15:
        return None
    decimals, value = len(m.group(1) or ''), float(text)
    return (value, decimals) if '%.*f' % (decimals, value) == text else None


def most_common(count):
    """Of a Counter with numbers as keys. When two are equally frequent, the bigger number"""
    return max(count, key=lambda n: (count[n], n))


def has_digit(text):
    return any(unicodedata.category(c)[0] == 'N' for c in text)     # as char::is_numeric in Rust: also Arabic digits


def cell_text(text):
    """The text as the workbook holds it. Inside a cell Excel uses LF alone as its line break."""
    return text.replace('\r\n', '\n')


def form_of_column(texts):
    """texts: [(row number, text)] of all filled cells below the titles.
    A number column holds only plain numbers (at least 80 %) and words without any digit, such as "free".
    """
    decimals, wholes, short, padded, words = collections.Counter(), collections.Counter(), {}, {}, 0
    for row, text in texts:
        n = as_number(text)
        if n:
            decimals[n[1]] += 1
            wholes[n[1]] += n[0] == int(n[0])
            if n[1]:
                short.setdefault(n[1], row)
                if text[-1] == '0':
                    padded.setdefault(n[1], row)
        elif _minus_zero.match(text) or not has_digit(text):
            words += 1
        else:
            return Form(False, 0, 'zeros' if _digits.match(text) and text[0] == '0' else 'long' if _digits.match(text) else 'digits', row)
    if not decimals:
        return Form(False, 0, 'words' if words else 'empty', 0)
    if len(short) > 1 and padded and min(short) < max(padded):      # 1.1 and 1.10: versions, not amounts
        return Form(False, 0, 'spelling', padded[max(padded)])
    numbers = sum(decimals.values())
    if numbers * 5 < (numbers + words) * 4:
        return Form(False, 0, 'words', 0)
    usual = most_common(decimals)
    return Form(True, usual, 'mixed' if len(decimals) > 1 and (not padded or sum(wholes.values()) and most_common(wholes) != usual) else '', 0)


_code = re.compile(r'\+?0[0-9]+\Z|\+[0-9]+\Z|[0-9]{5,}\Z')


def like_the_others(first, below, form):
    """Is the first text of a column a number, a day or a code as all others are? None: it says nothing (2027 can be a title too)"""
    if not first or not below:
        return None
    if form.number:
        n = as_number(first)
        return None if n and not n[1] and 1900 <= n[0] <= 2100 else n is not None
    for kind in (_iso, _european, _code):
        if all(map(kind.match, below)):
            return kind.match(first) is not None
    return None


class Table:
    """The CSV in memory: raw fields, texts, and for every cell the exact value that goes into the workbook.

    put[row][column] is None (empty), a float (number cell) or a str (text cell). titles: False when the first row holds data
    already. head: number of the row with the titles, or of the row before the first data (-1 when there is none).
    """

    def __init__(self, data, note=None, system=None, letters=None, separator=None):
        note = note or {}
        self.data, self.sha256 = data, hashlib.sha256(data).hexdigest()
        if len(data) > MAX_BYTES:
            raise Refused('too-big')
        find_kind(data)
        if note:
            self.letters = Letters(note['letters'], bytes.fromhex(note['mark']), 'note')
        elif letters:
            self.letters = Letters(letters, next((m for m, n in MARKS if n == letters and data.startswith(m)), b''), 'chosen')
        else:
            self.letters = find_letters(data, system)
        body = data[len(self.letters.mark):]
        if not body:
            raise Refused('empty')
        try:
            text = decode(body, self.letters.name)
            exact = encode(text, self.letters.name) == body
        except (ValueError, MissingLetter) as e:
            place = getattr(e, 'start', e.args[0] if e.args and isinstance(e.args[0], int) else 0)
            raise Refused('letters-broken', letters=self.letters.name, line=line_of(body, place))
        if not exact:
            raise Refused('letters-not-exact', letters=self.letters.name)
        if '\0' in text:
            raise Refused('zero-bytes')
        said = re.match('sep=([,;\t|])(\r\n|\n|\r|\\Z)', text, re.I)    # Excel's own first line. It is kept, not shown
        self.prefix = said.group(0) if said else ''
        text = text[len(self.prefix):]
        self.separator = note.get('separator') or separator or (said.group(1) if said else find_separator(text))
        rows = read_rows(text, self.separator, first_line=2 if said else 1)
        if len(rows) > MAX_ROWS:
            raise Refused('too-many-rows', rows=len(rows))
        if sum(len(f) for f, _ in rows) > MAX_CELLS:
            raise Refused('too-many-cells', cells=sum(len(f) for f, _ in rows))
        self.raw, self.ends = [f for f, _ in rows], [e for _, e in rows]
        self.width = max(map(len, self.raw), default=0)
        if self.width > MAX_COLUMNS:
            raise Refused('too-many-columns', columns=self.width)
        self.text = [[text_of(f) for f in fields] for fields in self.raw]
        # fields that need quotes. A file with one column has no separator: then all four count, else the next program finds two columns
        self.special = re.compile('[' + (re.escape(self.separator) if self.width > 1 else ',;\t|') + '"\r\n]|\\A | \\Z|\\A[sS][eE][pP]=')
        self.head, self.titles = next((y for y, row in enumerate(self.text) if any(row)), 0), True
        self.forms = [Form(*f) for f in note['forms']] if note else [self._form(c) for c in range(self.width)]
        first = self.text[self.head] if self.text else []
        alike = [like_the_others(s, self._below(c), self.forms[c]) for c, s in enumerate(first)]
        if not note.get('titles', True) or not note and True in alike and False not in alike:
            self.head, self.titles = self.head - 1, False
            self.forms = self.forms if note else [self._form(c) for c in range(self.width)]
        self.put = [[self._value(c, s) for c, s in enumerate(row)] for row in self.text]
        for y, row in enumerate(self.put):
            for c, v in enumerate(row):
                if isinstance(v, str) and (v.count('\n') > MAX_BREAKS or len(v) > MAX_TEXT // 2 and len(v.encode('utf-16-le')) > MAX_TEXT * 2):
                    raise Refused('text-too-long', row=y + 1, column=c + 1)

    def _below(self, c):
        return [row[c] for y, row in enumerate(self.text) if y > self.head and c < len(row) and row[c]]

    def _form(self, c):
        texts = [(y + 1, row[c]) for y, row in enumerate(self.text) if y > self.head and c < len(row) and row[c]]
        title = self.text[self.head][c] if self.titles and self.text and c < len(self.text[self.head]) else ''
        if _digits.match(title) and (title[0] == '0' and title != '0' or len(title) > 15):
            texts.insert(0, (self.head + 1, title))                 # a title that a number cell would damage
        return form_of_column(texts)

    def _value(self, c, text):
        n = as_number(text) if text and self.forms[c].number else None
        return None if text == '' else n[0] if n else cell_text(text)

    def title(self, c):
        """What a person calls this column: its title, or its letter when the title is empty or stands there twice"""
        titles = self.text[self.head] if self.text and self.titles else []
        return titles[c] if c < len(titles) and _space.sub('', titles[c]) and titles.count(titles[c]) == 1 else column_letters(c + 1)

    def note(self):
        """What the way back must know. The forms are frozen: a newer version with other rules still understands old notes."""
        return {'rules': RULES, 'sha256': self.sha256, 'bytes': len(self.data), 'letters': self.letters.name,
                'mark': self.letters.mark.hex(), 'separator': self.separator, 'rows': len(self.raw), 'columns': self.width,
                'titles': self.titles, 'forms': [list(f) for f in self.forms]}


# ================================================================ 4. writing the workbook

# One hidden name per column, _nm_ + the first 8 digits of the fingerprint + _c00001. Excel moves the names along with their
# columns. The trial of 2026-12-24 used names without the fingerprint: they are still read
NAME = '_nm_%s_c%05d'
_mark = re.compile('_nm_(?:([0-9a-f]{8})_)?c([0-9]{5})\\Z', re.I)
_letters = re.compile('[A-Za-z]')
_arabic = re.compile('[\u0600-\u06ff]')
_control = re.compile('[\x00-\x08\x0b-\x1f\ufffe\uffff]')
_like_a_number = re.compile('(?=_x[0-9A-Fa-f]{4}(?:_|%s))' % _control.pattern)   # the _ at its end can also be the first sign of _x000D_
_known_forms = {'General': 0, '0': 1, '0.00': 2, '@': 49}           # Excel knows these by number
Out = collections.namedtuple('Out', 'row column value form bold')   # one cell of the new workbook. form: 0, 0.00, @ ...


def column_letters(number):
    """1 -> A, 27 -> AA"""
    out = ''
    while number:
        number, rest = divmod(number - 1, 26)
        out = chr(65 + rest) + out
    return out


def xml_text(text):
    """Characters that XML does not allow are written as _x000D_, a real _x000D_ as _x005F_x000D_"""
    text = _like_a_number.sub('_x005F', text)
    text = _control.sub(lambda m: '_x%04X_' % ord(m.group(0)), text)
    return text.replace('&', '&amp;').replace('<', '&lt;').replace('>', '&gt;')


def right_to_left(table):
    words = [bool(_arabic.search(s)) for s in (table.text[table.head] if table.titles else ()) if _arabic.search(s) or _letters.search(s)]
    if words and sum(words) * 2 > len(words):
        return True
    everything = '\n'.join('\n'.join(row) for row in table.text)
    return len(_arabic.findall(everything)) > len(_letters.findall(everything))


def number_form(decimals):
    return '0.' + '0' * decimals if decimals else '0'


def plain_number(value):
    """13.5 and not 13.50, 100001 and not 100001.0: the shortest text that is this number"""
    return '%d' % value if value == int(value) else format(decimal.Decimal(repr(value)), 'f')


def column_form(form):
    return '@' if not form.number else 'General' if form.why == 'mixed' else number_form(form.decimals)


def cells_of(table):
    """-> every filled cell of the new workbook, row by row. This is what the vectors compare, not the bytes of the .xlsx"""
    for y, row in enumerate(table.put):
        for c, value in enumerate(row):
            if value is None:
                continue                                            # an empty cell takes the form of its column
            form = column_form(table.forms[c])
            if y > table.head or isinstance(value, float):          # a year as a title: 2025 and not 2025.00
                form = '@' if isinstance(value, str) else number_form(as_number(table.text[y][c])[1])
            yield Out(y, c, value, form, table.titles and y == table.head)


def sheet_name(path):
    name = re.sub(r"[\[\]:*?/\\'\x00-\x1f]", ' ', os.path.splitext(os.path.basename(path))[0]).strip()
    while len(name.encode('utf-16-le')) > 62:
        name = name[:-1]
    name = name.strip()
    return name if name and name.lower() != 'history' else 'CSV'


Layout = collections.namedtuple('Layout', 'widths hidden frozen')
# How a person left the sheet, only what is not as we made it. widths: {column: width}. hidden: [columns]. frozen: (columns, rows)
# or None. It is kept under layout_key, so the next export with the same titles looks the same. It never holds or changes a value


def layout_key(table):
    return hashlib.sha256('\x1f'.join(table.text[table.head]).encode('utf-8')).hexdigest() if table.titles else None


def own_widths(table):
    """8 to 45, from the longest line in the first 200 rows"""
    width = [8] * table.width
    for row in table.text[:200]:
        for c, text in enumerate(row):
            width[c] = max(width[c], min(45, max(len(part) for part in text.splitlines() or ['']) + 2 if text else 0))
    return width


def layout_of(sheet, now, table):
    own, back = own_widths(table), {x: c for c, x in enumerate(now) if x is not None}
    widths = {back[x]: w for x, w in sheet.widths.items() if x in back and w != own[back[x]]}
    hidden = sorted(back[x] for x in sheet.hidden_columns if x in back)
    frozen = sum(x < sheet.frozen[0] for x in back), sheet.frozen[1]
    return Layout(widths, hidden, None if frozen == (0, table.head + 1 if table.titles else 0) else frozen)


def workbook_bytes(table, sheet='CSV', layout=None):
    """-> the whole .xlsx file. The same CSV gives the same bytes"""
    layout = layout or Layout({}, [], None)
    forms, strings, uses = [('General', False)], {}, 0

    def style(form, bold=False):
        if (form, bold) not in forms:
            forms.append((form, bold))
        return forms.index((form, bold))
    body = [style(column_form(f)) for f in table.forms]
    [style(column_form(f), True) for f in table.forms]
    style('@')
    letters = [column_letters(c + 1) for c in range(table.width)]
    width, rows = own_widths(table), [[] for _ in table.put]
    width = [layout.widths.get(c, w) if 0 < layout.widths.get(c, w) <= 255 else w for c, w in enumerate(width)]
    hidden = set(layout.hidden) if set(range(table.width)) - set(layout.hidden) else set()      # one column must be there to be seen
    split, above = layout.frozen or (0, table.head + 1 if table.titles else 0)
    split, above = min(split, table.width - 1), min(above, max(1, len(rows)))
    for cell in cells_of(table):
        place = '<c r="%s%d" s="%d"' % (letters[cell.column], cell.row + 1, style(cell.form, cell.bold))
        if isinstance(cell.value, float):
            rows[cell.row].append('%s><v>%s</v></c>' % (place, plain_number(cell.value)))
        else:
            uses += 1
            rows[cell.row].append('%s t="s"><v>%d</v></c>' % (place, strings.setdefault(cell.value, len(strings))))
    corner = '%s%d' % (column_letters(split + 1), above + 1)
    pane = 'bottomRight' if split and above else 'topRight' if split else 'bottomLeft' if above else ''
    custom = [f for f in dict.fromkeys(f for f, _ in forms) if f not in _known_forms]
    ids = dict(_known_forms, **{f: 164 + i for i, f in enumerate(custom)})
    last, quoted, top = letters[-1] if letters else 'A', "'%s'" % sheet, '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n'
    main = 'http://schemas.openxmlformats.org/spreadsheetml/2006/main'
    office = 'http://schemas.openxmlformats.org/officeDocument/2006/relationships'
    kind = 'application/vnd.openxmlformats-officedocument.spreadsheetml.'
    parts = [
        ('[Content_Types].xml', top + '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">'
         '<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>'
         '<Default Extension="xml" ContentType="application/xml"/>' + ''.join(
             '<Override PartName="/xl/%s.xml" ContentType="%s%s+xml"/>' % (part, kind, name) for part, name in (
                 ('workbook', 'sheet.main'), ('worksheets/sheet1', 'worksheet'), ('styles', 'styles'),
                 ('sharedStrings', 'sharedStrings'))) + '</Types>'),
        ('_rels/.rels', top + '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">'
         '<Relationship Id="rId1" Type="%s/officeDocument" Target="xl/workbook.xml"/></Relationships>' % office),
        ('xl/workbook.xml', top + '<workbook xmlns="%s" xmlns:r="%s"><workbookPr/><bookViews><workbookView xWindow="0" '
         'yWindow="500" windowWidth="28800" windowHeight="16000"/></bookViews>'
         '<sheets><sheet name="%s" sheetId="1" r:id="rId1"/></sheets><definedNames>%s</definedNames><calcPr calcId="191029"/>'
         '</workbook>' % (main, office, xml_text(sheet).replace('"', '&quot;'), ''.join(
             '<definedName name="%s" hidden="1">%s!$%s:$%s</definedName>' % (NAME % (table.sha256[:8], c + 1), xml_text(quoted), n, n)
             for c, n in enumerate(letters)))),
        ('xl/_rels/workbook.xml.rels', top +
         '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">' + ''.join(
             '<Relationship Id="rId%d" Type="%s/%s" Target="%s.xml"/>' % (i, office, t, p) for i, t, p in (
                 (1, 'worksheet', 'worksheets/sheet1'), (2, 'styles', 'styles'), (3, 'sharedStrings', 'sharedStrings'))) +
         '</Relationships>'),
        ('xl/worksheets/sheet1.xml', ''.join([
            top, '<worksheet xmlns="%s" xmlns:r="%s"><dimension ref="A1:%s%d"/>' % (main, office, last, max(1, len(rows))),
            '<sheetViews><sheetView%s tabSelected="1" workbookViewId="0">' % (' rightToLeft="1"' if right_to_left(table) else ''),
            '<pane%s%s topLeftCell="%s" activePane="%s" state="frozen"/>' % (
                ' xSplit="%d"' % split if split else '', ' ySplit="%d"' % above if above else '', corner, pane) if pane else '',
            '<selection pane="topRight"/><selection pane="bottomLeft"/>' if pane == 'bottomRight' else '',
            '<selection%s activeCell="%s" sqref="%s"/>' % (' pane="%s"' % pane if pane else '', corner, corner),
            '</sheetView></sheetViews><sheetFormatPr defaultRowHeight="15"/><cols>', ''.join(
                '<col min="%d" max="%d" width="%s" style="%d"%s customWidth="1"/>' % (
                    c + 1, c + 1, plain_number(width[c]), body[c], ' hidden="1"' if c in hidden else '')
                for c in range(table.width)), '</cols><sheetData>'] +
            ['<row r="%d">%s</row>' % (y + 1, ''.join(cells)) for y, cells in enumerate(rows)] + ['</sheetData>',
            '<pageMargins left="0.7" right="0.7" top="0.75" bottom="0.75" header="0.3" footer="0.3"/>'
            '<ignoredErrors><ignoredError sqref="A1:%s%d" numberStoredAsText="1"/></ignoredErrors></worksheet>' % (last, MAX_ROWS)])),
        ('xl/styles.xml', ''.join([
            top, '<styleSheet xmlns="%s">' % main, '<numFmts count="%d">%s</numFmts>' % (len(custom), ''.join(
                '<numFmt numFmtId="%d" formatCode="%s"/>' % (ids[f], f) for f in custom)) if custom else '',
            '<fonts count="2"><font><sz val="11"/><name val="Calibri"/><family val="2"/></font>'
            '<font><b/><sz val="11"/><name val="Calibri"/><family val="2"/></font></fonts>'
            '<fills count="2"><fill><patternFill patternType="none"/></fill>'
            '<fill><patternFill patternType="gray125"/></fill></fills>'
            '<borders count="1"><border><left/><right/><top/><bottom/><diagonal/></border></borders>'
            '<cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs>'
            '<cellXfs count="%d">' % len(forms)] + [
            '<xf numFmtId="%d" fontId="%d" fillId="0" borderId="0" xfId="0"%s%s/>' % (
                ids[form], bold, ' applyNumberFormat="1"' if form != 'General' else '', ' applyFont="1"' if bold else '')
            for form, bold in forms] + ['</cellXfs><cellStyles count="1"><cellStyle name="Normal" xfId="0" builtinId="0"/>'
            '</cellStyles><dxfs count="0"/><tableStyles count="0" defaultTableStyle="TableStyleMedium9" '
            'defaultPivotStyle="PivotStyleLight16"/></styleSheet>'])),
        ('xl/sharedStrings.xml', ''.join([top, '<sst xmlns="%s" count="%d" uniqueCount="%d">' % (main, uses, len(strings))] + [
            '<si><t%s>%s</t></si>' % (' xml:space="preserve"' if s != s.strip() or '\n' in s or '  ' in s else '', xml_text(s))
            for s in strings] + ['</sst>'])),
    ]
    out = io.BytesIO()
    with zipfile.ZipFile(out, 'w', zipfile.ZIP_DEFLATED) as z:
        for name, content in parts:
            info = zipfile.ZipInfo(name, (1980, 1, 1, 0, 0, 0))     # no clock in the file
            info.compress_type = zipfile.ZIP_DEFLATED
            z.writestr(info, content.encode('utf-8'))
    return out.getvalue()


# ================================================================ 5. reading the workbook

Cell = collections.namedtuple('Cell', 'kind value look places formula')
# kind: n number, s text, b True/False, e error (or a formula without a result: value None), d date as text
# look: '' plain, 'date', 'percent', 'pad' (0000) or 'other'. Of a text only 'mark': it was typed with ' in front, and Excel took
# this sign away. places: decimals of a plain form, digits of a pad form, None when the form does not say. formula: its text, or None
SPREADSHEET = ('http://schemas.openxmlformats.org/spreadsheetml/2006/main', 'http://purl.oclc.org/ooxml/spreadsheetml/main')
_place = re.compile(r'([A-Z]{1,3})([1-9][0-9]{0,6})\Z')
_area = re.compile(r"('(?:[^']|'')+'|[^'!#]+)!\$([A-Z]{1,3})(?:\$1)?:\$\2(?:\$1048576)?\Z")     # where a whole column is now
_float = re.compile(r'[+-]?([0-9]+(\.[0-9]*)?|\.[0-9]+)([eE][+-]?[0-9]+)?\Z')
_error = re.compile(r'#[A-Z0-9/_!?]+\Z')
# the forms that have only a number in the file: everything that is not named here counts as "other"
_built_in = dict([(i, ('', p)) for i, p in ((0, None), (1, 0), (2, 2), (3, 0), (4, 2), (5, 0), (6, 0), (7, 2), (8, 2), (37, 0), (38, 0),
                                           (39, 2), (40, 2), (41, 0), (42, 0), (43, 2), (44, 2), (49, None))] +
                 [(i, ('date', None)) for i in [*range(14, 23), *range(27, 37), *range(45, 48), *range(50, 59), *range(71, 82)]] +
                 [(9, ('percent', None)), (10, ('percent', None))])


def look_of(form):
    """What a number form shows -> (look, places). Only the first part counts, the one for positive numbers."""
    form = form.split(';')[0]
    form = re.sub(r'\[\$[^\]]*\]|\[(black|blue|cyan|green|magenta|red|white|yellow|color ?[0-9]+)\]|_.|\*.', '', form, flags=re.I)
    literal = ''.join(a or b for a, b in re.findall(r'"([^"]*)"|\\(.)', form))
    form = re.sub(r'"[^"]*"|\\.', '', form)
    if re.fullmatch(r'\s*general\s*', form, re.I) and not literal:
        return '', None
    if re.search(r'general|[dmyhsb]|\[', form, re.I):
        return ('other' if re.search('general|[<>=]', form, re.I) else 'date'), None
    if '%' in form:
        return 'percent', None
    if form.strip() == '@' and not literal:
        return '', None
    form = re.sub(r'[-+() $\u00a3\u00a5\u20ac\u20c0\u20c1\ufdfc]', '', form)    # signs, brackets, currencies
    if re.search(r'[^-+() $\u00a3\u00a5\u20ac\u20c0\u20c1\ufdfc]', literal):
        return 'other', None
    if re.fullmatch('0{2,}', form):
        return 'pad', len(form)
    m = re.fullmatch(r'(?:#,##0|#,###|#,#|0|#+0?)(?:\.([0#]+))?', form)
    return ('', len(m.group(1) or '')) if m else ('other', None)


def plain_text(text):
    """_x000D_ -> the character, _x005F_x000D_ -> the real text _x000D_"""
    text = re.sub('_x([0-9A-Fa-f]{4})_', lambda m: chr(int(m.group(1), 16)), text) if '_x' in text else text
    if any('\ud800' <= c <= '\udfff' for c in text):                # two halves of one letter, written one by one
        text = text.encode('utf-16-le', 'surrogatepass').decode('utf-16-le', 'replace')
    return text


class Workbook:
    """Reads with hard limits. A form that Excel does not write is refused, never guessed."""

    def __init__(self, data):
        if data[:8] == b'\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1':
            raise Refused('not-xlsx')
        try:
            self.zip = zipfile.ZipFile(io.BytesIO(data))
        except Exception:
            raise Refused('not-complete')
        names = [i.filename.lower() for i in self.zip.infolist()]
        if len(names) > MAX_PARTS:
            raise Refused('too-large', detail='%d parts' % len(names))
        if len(set(names)) != len(names):
            raise Refused('broken', detail='two parts with one name')
        self.parts = dict(zip(names, self.zip.infolist()))
        self.left = MAX_UNPACKED
        if '[content_types].xml' not in self.parts or 'xl/workbook.xml' not in self.parts:
            raise Refused('not-xlsx' if self.parts else 'not-complete')
        targets = {}
        for r in self._xml('xl/_rels/workbook.xml.rels', None):
            target = r.get('Target', '')
            if r.get('TargetMode') != 'External':
                targets[r.get('Id')] = (r.get('Type', '').rsplit('/', 1)[-1],
                                        target[1:] if target[:1] == '/' else posixpath.normpath('xl/' + target))
        self.sheets, self.names, self.shift, self.by_hand = [], [], 0, False     # by_hand: results of formulas can be old
        self.tabs = []                                              # all sheets in their order, None for one without cells
        for element in self._xml('xl/workbook.xml'):
            name = self._name(element)
            if name == 'workbookPr' and element.get('date1904') in ('1', 'true'):
                self.shift = 1462                                   # days between the two ways to count dates
            elif name == 'calcPr':
                self.by_hand = element.get('calcMode', 'auto') != 'auto' or element.get('calcCompleted') in ('0', 'false')
            elif name == 'sheets':
                for s in self._only(element, 'sheet'):
                    kind, part = targets.get(next((v for k, v in s.attrib.items() if k[:1] == '{' and k.endswith('}id')), None), ('', ''))
                    if kind == 'worksheet':
                        if not s.get('name'):
                            raise Refused('broken', detail='a sheet without a name')
                        self.sheets.append((s.get('name'), part))
                    self.tabs.append(self.sheets[-1] if kind == 'worksheet' else None)
            elif name == 'definedNames':
                names = self._only(element, 'definedName')
                if any(map(len, names)):
                    raise Refused('broken', detail='an element in a name')
                self.names = [(d.get('name', ''), d.get('localSheetId'), d.text or '') for d in names]
        kinds = [kind for kind, _ in targets.values()]
        if kinds.count('sharedStrings') > 1 or kinds.count('styles') > 1:
            raise Refused('broken', detail='two parts of one kind')         # which one counts would be a guess
        other = {kind: part for kind, part in targets.values()}
        there = lambda kind: other.get(kind, '').lower() in self.parts      # a part that is missing and used is found out later
        self.strings = self._strings(other['sharedStrings']) if there('sharedStrings') else []
        self.marks = set()                                          # numbers of the cell forms with ' in front
        self.looks = self._styles(other['styles']) if there('styles') else [('', None)]

    def _open(self, name):
        info = self.parts.get(name.lower())
        if not info:
            raise Refused('broken', detail='no part %s' % name)
        if info.flag_bits & 1:
            raise Refused('not-xlsx')
        if info.compress_type not in (0, 8):
            raise Refused('broken', detail='%s is packed in an unknown way' % name)
        with self.zip.open(info) as f:                              # never trust the size that the file names
            data = f.read(self.left + 1)
        self.left -= len(data)
        if self.left < 0:
            raise Refused('too-large', detail='more than 2 GB unpacked')
        if data[:3] == b'\xef\xbb\xbf':
            data = data[3:]
        first = re.match(rb'<\?xml(\s[^>]*)\?>', data[:300])
        said = re.search(rb'encoding\s*=\s*["\']([^"\']*)', first.group(1)) if first else None
        body = data[first.end():] if first else data                # Excel writes no DOCTYPE, no comments, no CDATA. A reader that
        if b'\0' in data[:200] or said and said.group(1).lower() != b'utf-8' or b'<!' in body or b'<?' in body:
            raise Refused('broken', detail='%s is no simple XML' % name)    # overlooks one of them would lose a part of a value
        return data

    def _xml(self, name, spaces=SPREADSHEET):
        try:
            root = ET.fromstring(self._open(name))
        except (ET.ParseError, zipfile.BadZipFile, EOFError, OSError, NotImplementedError, RuntimeError) as e:
            raise Refused('broken', detail='%s: %s' % (name, type(e).__name__))
        except Exception as e:
            if type(e).__name__ == 'error':                         # zlib.error
                raise Refused('broken', detail='%s: packed badly' % name)
            raise
        self.space = root.tag[:root.tag.find('}') + 1]              # {namespace}
        if spaces and self.space[1:-1] not in spaces:
            raise Refused('broken', detail='%s is no spreadsheet' % name)
        return root

    def _name(self, element):
        """The name of an element of this part. One from another namespace, or from none, is none of ours"""
        return element.tag[len(self.space):] if element.tag.startswith(self.space) else '? ' + element.tag

    def _only(self, element, name):
        return [e for e in element if self._name(e) == name]

    def _inside(self, element, *names):
        """All children of an element that holds values: an unknown one, or a text between them, would be lost without a word"""
        texts, out = [element.text] + [e.tail for e in element], [(self._name(e), e) for e in element]
        for text in texts:
            if text and text.strip(' \t\r\n'):
                raise Refused('broken', detail='a stray text in %s' % self._name(element))
        for name, _ in out:
            if name not in names:
                raise Refused('broken', detail='%s in %s' % (name, self._name(element)))
        return out

    def _text(self, element):
        """The text of <si> or <is>: one <t>, or several runs <r><t>. Reading aids <rPh> are left out."""
        parts = self._inside(element, 't', 'r', 'rPh', 'phoneticPr')
        runs = [[t for name, t in self._inside(r, 't', 'rPr') if name == 't'] for name, r in parts if name == 'r']
        whole = [t for name, t in parts if name == 't']
        if len(whole) + bool(runs) > 1 or any(len(run) > 1 for run in runs) or any(len(t) for run in runs + [whole] for t in run):
            raise Refused('broken', detail='a text with two forms')
        texts = [t.text for run in runs + [whole] for t in run if t.text]
        if any(len(t) > MAX_STRING for t in texts):
            raise Refused('too-large', detail='one text with more than %d letters' % MAX_STRING)
        return ''.join(map(plain_text, texts))

    def _strings(self, part):
        return [self._text(si) for name, si in self._inside(self._xml(part), 'si', 'extLst') if name == 'si']

    def _styles(self, part):
        forms, looks = {}, []
        for element in self._xml(part):
            if self._name(element) == 'numFmts':                    # an unknown one only makes a question later
                forms = {f.get('numFmtId'): f.get('formatCode', '') for f in self._only(element, 'numFmt')}
            elif self._name(element) == 'cellXfs':
                for _, xf in self._inside(element, 'xf'):
                    if xf.get('quotePrefix') in ('1', 'true'):
                        self.marks.add(str(len(looks)))
                    number = xf.get('numFmtId', '0')
                    looks.append(look_of(forms[number]) if number in forms else
                                 _built_in.get(int(number) if _digits.match(number) else -1, ('other', None)))
        return looks or [('', None)]

    def sheet(self, part):
        """-> Sheet with rows {row: {column: Cell}}, all numbers from 0"""
        out, self.wide = Sheet(), []
        y, seen, count = -1, 0, 0
        for element in self._xml(part):
            name = self._name(element)
            if name == 'sheetData':
                seen += 1
                if seen > 1:
                    raise Refused('broken', detail='two sheetData')
                for _, row in self._inside(element, 'row'):
                    number = row.get('r')
                    if number is not None and not re.match(r'[1-9][0-9]{0,6}\Z', number):
                        raise Refused('broken', detail='row %s' % number)
                    here = int(number) - 1 if number else y + 1
                    if here <= y or here >= MAX_ROWS:
                        raise Refused('broken', detail='row %d after row %d' % (here + 1, y + 1))
                    y, x, cells = here, -1, {}
                    if row.get('hidden') in ('1', 'true'):
                        out.hidden.add(y)
                    for kind, c in self._inside(row, 'c', 'extLst'):
                        if kind == 'extLst':
                            continue
                        place = c.get('r')
                        m = _place.match(place) if place is not None else None
                        if place is not None and (not m or int(m.group(2)) != y + 1):
                            raise Refused('broken', detail='cell %s in row %d' % (place, y + 1))
                        here = column_number(m.group(1)) if m else x + 1
                        if here <= x or here >= MAX_COLUMNS:
                            raise Refused('broken', detail='cell %s twice or in a wrong place' % place)
                        x, cell = here, self._cell(c)
                        if cell is not None:
                            cells[x] = cell
                    if cells:
                        out.rows[y], count = cells, count + len(cells)
                        if count > MAX_CELLS:
                            raise Refused('too-large', detail='more than %d cells' % MAX_CELLS)
            elif name == 'cols':
                if len(element) > MAX_COLUMNS:
                    raise Refused('broken', detail='%d groups of columns' % len(element))
                for col in self._only(element, 'col'):
                    ends = col.get('min', ''), col.get('max', '')
                    if all(map(_digits.match, ends)) and int(ends[1]) <= MAX_COLUMNS:
                        here = range(int(ends[0]) - 1, int(ends[1]))
                        if col.get('hidden') in ('1', 'true'):
                            out.hidden_columns.update(here)
                        elif col.get('customWidth') in ('1', 'true') and _float.match(col.get('width', '')) and 0 < float(col.get('width')) <= 255:
                            out.widths.update(dict.fromkeys(here, float(col.get('width'))))
            elif name == 'sheetViews':
                for pane in [p for view in element for p in self._only(view, 'pane')][:1]:
                    split = pane.get('xSplit', '0'), pane.get('ySplit', '0')
                    if pane.get('state') in ('frozen', 'frozenSplit') and all(re.match('[0-9]{1,5}\\Z', p) for p in split):
                        out.frozen = int(split[0]), int(split[1])
            elif name == 'mergeCells':
                for area in self._only(element, 'mergeCell'):
                    corners = [_place.match(p) for p in area.get('ref', '').split(':')]
                    if len(corners) == 2 and all(corners):
                        out.merged.append([(int(m.group(2)) - 1, column_number(m.group(1))) for m in corners])
            elif name == 'tableParts':
                out.table = bool(self._only(element, 'tablePart'))
        self._spread(out)
        return out

    def _spread(self, out):
        """One formula can fill many cells (=SORT(...), {=A1:A9*2}, a what-if table), and only its first cell names it. The others look
        like typed values, but they are results too"""
        last, work = max(out.rows, default=-1), 0
        for ref, formula in self.wide:
            corners = [_place.match(p) for p in ref.split(':')]
            if len(corners) != 2 or not all(corners):
                raise Refused('broken', detail='a formula for %.40s' % ref)
            (top, left), (bottom, right) = [(int(m.group(2)) - 1, column_number(m.group(1))) for m in corners]
            for y in range(top, min(bottom, last) + 1):
                row = out.rows.get(y, {})
                work += 1 + len(row)
                if work > MAX_CELLS:
                    raise Refused('too-large', detail='formulas that fill many cells')
                for x, cell in row.items():
                    if left <= x <= right and cell.formula is None:
                        row[x], out.spilled[y, x] = cell._replace(formula=formula), top

    def _cell(self, c):
        found = {}
        for name, child in self._inside(c, 'f', 'v', 'is', 'extLst'):
            if name in found or name in 'fv' and len(child):
                raise Refused('broken', detail='%s in cell %s' % (name, c.get('r')))
            found[name] = child
        kind, value = c.get('t', 'n'), found['v'].text or '' if 'v' in found else None
        formula = (found['f'].text or '') if 'f' in found else None
        if formula is not None and found['f'].get('t') in ('array', 'dataTable') and found['f'].get('ref', c.get('r')) != c.get('r'):
            self.wide.append((found['f'].get('ref'), formula))
        bad = Refused('broken', detail='cell %s: %s %.40s' % (c.get('r'), kind, value))
        style = c.get('s', '0')
        if kind == 'inlineStr':
            text = self._text(found['is']) if 'is' in found else ''
            return Cell('s', text, 'mark' if style in self.marks else '', None, formula) if text else None
        if value is None or value == '' and kind != 'str':
            return Cell('e', None, '', None, formula) if formula is not None else None
        if kind == 's':
            if not re.match(r'[0-9]{1,9}\Z', value) or int(value) >= len(self.strings):
                raise bad
            text = self.strings[int(value)]
            return Cell('s', text, 'mark' if style in self.marks else '', None, formula) if text else None
        if kind == 'str':
            return Cell('s', plain_text(value), '', None, formula) if value else None    # ="" shows an empty cell
        value = value.strip(' \t\r\n')
        if kind == 'b' and value in ('0', '1', 'true', 'false'):
            return Cell('b', value in ('1', 'true'), '', None, formula)
        if kind == 'e' and _error.match(value):
            return Cell('e', value, '', None, formula)
        if kind == 'd' and re.match('[0-9T:.Z+-]{4,40}\\Z', value):
            return Cell('d', value, 'date', None, formula)
        if kind != 'n' or not _float.match(value) or not _digits.match(style) or int(style) >= len(self.looks) or float(value) in (
                float('inf'), float('-inf')):
            raise bad
        return Cell('n', float(value) + 0.0, *self.looks[int(style)], formula)      # + 0.0: -0 is 0


class Sheet:
    """rows: {row: {column: Cell}}, merged: [((row, column), (row, column))], hidden: rows, table: "Format as Table" was used,
    widths: {column: width set by hand or by us}, frozen: (columns, rows), spilled: {(row, column): the row of the formula that filled it}"""

    def __init__(self):
        self.rows, self.merged, self.hidden, self.hidden_columns, self.table = {}, [], set(), set(), False
        self.widths, self.frozen, self.spilled = {}, (0, 0), {}


def column_number(letters):
    n = 0
    for ch in letters:
        n = n * 26 + ord(ch) - 64
    return n - 1


# ================================================================ 6. the right sheet, and where the columns are now

Places = collections.namedtuple('Places', 'sheet part now')         # now[old column] = its column now, or None: deleted


def find_places(book, table, allowed=('added',)):
    """allowed: what may have happened to the columns. Version 1 writes added columns; "moved" and "deleted" are refused."""
    found = {}
    for name, sheet, text in book.names:
        mark = _mark.match(name)
        if mark and sheet is None:                                  # a copied sheet brings its own names, with a sheet number
            if (mark.group(1) or table.sha256[:8]).lower() != table.sha256[:8]:
                raise Refused('other-file')
            c = int(mark.group(2)) - 1
            if c in found or not 0 <= c < table.width:
                raise Refused('marks-broken', detail=name)
            found[c] = text
    if not found:
        return _by_titles(book, table)
    if len(found) < table.width:
        raise Refused('marks-broken', detail='%d of %d' % (len(found), table.width))
    now, sheets = {}, set()
    for c, text in found.items():
        m = _area.match(text)
        if not m and '#REF!' not in text:
            raise Refused('marks-broken', detail=text)
        now[c] = column_number(m.group(2)) if m else None
        if m:
            sheets.add(m.group(1)[1:-1].replace("''", "'") if m.group(1)[0] == "'" else m.group(1))
    alive = [c for c in range(table.width) if now[c] is not None]
    if not alive:
        raise Refused('sheet-gone')
    if len(sheets) != 1 or len({now[c] for c in alive}) != len(alive):
        raise Refused('marks-broken', detail='columns on several sheets, or two in one place')
    if len(alive) < table.width and 'deleted' not in allowed:
        raise Refused('column-deleted', columns=', '.join('"%s"' % table.title(c) for c in range(table.width) if now[c] is None))
    if [now[c] for c in alive] != sorted(now[c] for c in alive) and 'moved' not in allowed:
        raise Refused('column-moved')
    sheet = sheets.pop()
    for name, part in book.sheets:
        if name.lower() == sheet.lower():
            return Places(name, part, [now[c] for c in range(table.width)])
    raise Refused('sheet-gone')


def _by_titles(book, table):
    """Without our hidden names only a sheet with exactly the titles that we put there is good enough, all filled and all different"""
    titles = table.put[table.head] if table.titles else []
    if titles and len(titles) == table.width and None not in titles and len({(type(v), v) for v in titles}) == len(titles):
        good = []
        for name, part in book.sheets:
            row = book.sheet(part).rows.get(table.head, {})
            if all(same(value_of(row.get(x)), v) for x, v in enumerate(titles)):
                good.append((name, part))
        if len(good) == 1:
            return Places(good[0][0], good[0][1], list(range(table.width)))
    raise Refused('sheet-unknown')


# ================================================================ 7. which new row is which old row

def same(a, b):
    return type(a) is type(b) and a == b


def value_of(cell):
    """What is compared with the value that we put there: None, a float, a str, or a pair for everything else"""
    return None if cell is None else cell.value if cell.kind in 'ns' else (cell.kind, cell.value)


def filled(row):
    return sum(v is not None for v in row)


def key_column(rows):
    """The first column that names every row differently, with texts or whole numbers: an order number, a product code. Empty rows do not count"""
    rows = [r for r in rows if filled(r)]
    for c in range(max(map(len, rows), default=0)):
        values = [r[c] if c < len(r) else None for r in rows]
        if len(rows) > 1 and None not in values and len({(type(v), v) for v in values}) == len(values) and not any(
                isinstance(v, float) and v != int(v) for v in values):
            return c
    return None


def _rank(value):
    """The place of a value in a sorted column of Excel: numbers, then texts, then nothing"""
    return (2, 0.0, '') if value is None else (0, value, '') if isinstance(value, float) else (1, 0.0, str(value).lower())


def _rank_of_text(text):
    """The same for a text of the CSV as a person reads it: a number is a number, also in a column of texts"""
    return _rank(None if text == '' else as_number(text)[0] if as_number(text) else text)


def _sorted_by(ranks, order):
    """ranks: the old rows, order: their numbers as they stand in the sheet now. -> (column, highest first) of the first column in which they are in
    order now and were not before, or None"""
    for c in range(max([len(ranks[i]) for i in order] + [0])):
        now = [ranks[i][c] if c < len(ranks[i]) else (2, 0.0, '') for i in order]
        before = [r for _, r in sorted(zip(order, now))]
        for down in (False, True):
            up = lambda v: all((a >= b if down else a <= b) or b[0] == 2 for a, b in zip(v, v[1:]))
            if len(set(now)) > 1 and up(now) and not up(before):
                return c, down
    return None


def _in_order(old, new, half, most):
    """The cheapest way from the old rows to the new ones when no row was moved. A pair costs its different cells, a row without a partner its filled
    cells (at least 1). Of equally cheap ways the one with fewer different cells. Only ways that are never more than 64 rows away from the
    straight line. None: there is no way for the price `most`, or too many ways -> pairs as in match_rows"""
    ids = {None: -1}
    number = lambda r: [ids.setdefault((type(v), v) if v is not None else None, len(ids)) for v in r]
    a, b = [number(r) for r in old], [number(r) for r in new]
    pairs, top, low = [None] * len(b), 0, 0
    while top < min(len(a), len(b)) and a[top] == b[top]:
        pairs[top] = top, True
        top += 1
    while low < min(len(a), len(b)) - top and a[-1 - low] == b[-1 - low]:
        low += 1
        pairs[-low] = len(a) - low, True
    m, n = len(a) - top - low, len(b) - top - low
    left, right = min(0, n - m) - min(64, most), max(0, n - m) + min(64, most)
    if m * (right - left + 1) > 4000000:
        return None
    one = 1 << 26                                                   # the price in the upper digits, the different cells in the lower ones
    weight = lambda r: max(1, sum(v >= 0 for v in r)) * one
    gone, come = [weight(r) for r in a[top:top + m]], [weight(r) for r in b[top:top + n]]
    far, below, steps = float('inf'), {}, []
    for i in range(m, -1, -1):                                      # below: what the way from here to the end costs, for the next old row
        here, step = {}, {}
        for j in range(min(n, i + right), max(0, i + left) - 1, -1):
            if i == m and j == n:
                here[j] = 0
                continue
            best, how = far, None
            if i < m and j < n:
                o, w = a[top + i], b[top + j]
                cost = sum(map(operator.ne, o, w))
                if cost * one < gone[i] + come[j] and (cost == 0 or gone[i] <= one and come[j] <= one or max(w) < 0 or half(old[top + i], new[top + j])):
                    best, how = cost * one + cost + below.get(j + 1, far), 'pair'
            if i < m and gone[i] + below.get(j, far) < best:
                best, how = gone[i] + below[j], 'gone'
            if j < n and come[j] + here.get(j + 1, far) < best:
                best, how = come[j] + here[j + 1], 'new'
            here[j], step[j] = best, how
        if min(here.values()) >= (2 * most + 1) * one:              # rows that went and rows that came are counted one after the other here
            return None
        steps.append(step)
        below = here
    i = j = 0
    while i < m or j < n:
        how = steps[m - i][j]
        if how == 'pair':
            pairs[top + j] = top + i, True
        i, j = i + (how != 'new'), j + (how != 'gone')
    return pairs


def match_rows(old, new, head=0):
    """old, new: rows of values, in the columns of the CSV. head: number of the row with the titles, -1 without titles.
    -> for every new row (number of the old row, sure) or None.

    The result decides which old bytes can be used again, how a change is told and, when rows were moved, where a row goes in the file.
    What is written always comes from the workbook. "sure" decides if the old text may be offered as an answer.
    """
    width = max([len(r) for r in old] + [len(r) for r in new] + [0])
    blank = [None] * width
    wide = lambda r: list(r) + blank[len(r):] if len(r) else blank
    old, new = [wide(r) for r in old], [wide(r) for r in new]
    key = lambda r: tuple((type(v), v) for v in r)
    old_keys, new_keys = [key(r) for r in old], [key(r) for r in new]
    pair, used = [None] * len(new), [False] * len(old)

    def take(j, i, sure):
        pair[j] = (i, sure)
        used[i] = True

    def equal_cells(o, n):
        return sum(a is not None and same(a, b) for a, b in zip(o, n))

    def half(o, n):
        """At least half of the cells that were filled and that are no errors now are equal"""
        count = sum(a is not None and not (isinstance(b, tuple) and b[0] == 'e') for a, b in zip(o, n))
        return equal_cells(o, n) * 2 >= max(1, count)

    def once(keys, rows):
        count = collections.Counter(keys[n] for n in rows)
        return {keys[n]: n for n in rows if count[keys[n]] == 1 and any(v is not None for _, v in keys[n])}

    # 1. the same row: from the top and from the bottom. Rows that stand only once on both sides are fixed points, as many as stand in the
    # same order. Between two of them the same again. So a row meets the equal row of its own neighbourhood, and not one from far away
    work = [(0, len(old), 0, len(new), 0)]
    while work:
        a, b, c, d, deep = work.pop()
        while a < b and c < d and old_keys[a] == new_keys[c]:
            take(c, a, True)
            a, c = a + 1, c + 1
        while a < b and c < d and old_keys[b - 1] == new_keys[d - 1]:
            b, d = b - 1, d - 1
            take(d, b, True)
        if a < b and c < d and deep < 32:
            place = once(old_keys, range(a, b))
            fixed = sorted((j, place[k]) for k, j in once(new_keys, range(c, d)).items() if k in place)
            fixed = [fixed[n] for n in _longest_rise([i for _, i in fixed])]
            for j, i in fixed:
                take(j, i, True)
            if fixed:
                edges = [(c - 1, a - 1)] + fixed + [(d, b)]
                work += [(i + 1, i2, j + 1, j2, deep + 1) for (j, i), (j2, i2) in zip(edges, edges[1:])]
    # rows that were moved: first those that stand only once on both sides, and from every pair on its equal neighbours below and above, because
    # a block that was moved keeps its rows together. Then anywhere, in order. An empty row says nothing about its place: it comes last (5.)
    place = once(old_keys, [i for i in range(len(old)) if not used[i]])
    for k, j in once(new_keys, [j for j in range(len(new)) if pair[j] is None]).items():
        if k in place:
            take(j, place[k], True)
    for rows, step in ((range(len(new)), 1), (range(len(new) - 1, -1, -1), -1)):
        for j in rows:
            if pair[j] and 0 <= j + step < len(new) and 0 <= pair[j][0] + step < len(old):
                i = pair[j][0] + step
                if pair[j + step] is None and not used[i] and old_keys[i] == new_keys[j + step]:
                    take(j + step, i, True)
    where = collections.defaultdict(collections.deque)
    for i, k in enumerate(old_keys):
        if not used[i] and filled(old[i]):
            where[k].append(i)
    for j, k in enumerate(new_keys):
        if pair[j] is None and where.get(k):
            take(j, where[k].popleft(), True)

    # 2. the same name: an order number that stands in only one row, and at least half of the row is as it was. Or all of the row but the
    # name. When there are more of these, or as many that stand nearer to their old place, the names were sorted alone or typed anew: then
    # they come first
    name = key_column(old[head + 1:])

    def named():
        kind = lambda r: (type(r[name]), r[name])
        count, place = collections.Counter(map(kind, new)), {kind(r): i for i, r in enumerate(old) if i > head and not used[i]}
        return [(j, place[kind(r)]) for j, r in enumerate(new) if pair[j] is None and r[name] is not None and count[kind(r)] == 1 and kind(r) in place]

    def renamed():
        rest = lambda k: k[:name] + k[name + 1:]
        where = collections.defaultdict(collections.deque)
        for i, k in enumerate(old_keys):
            if i > head and not used[i]:
                where[rest(k)].append(i)
        return [(j, where[rest(k)].popleft()) for j, k in enumerate(new_keys) if pair[j] is None and any(v is not None for _, v in rest(k)) and where.get(rest(k))]
    if name is not None:
        first, second = [p for p in named() if half(old[p[1]], new[p[0]])], renamed()
        weight = lambda pairs: (len(pairs), -sum(abs(j - i) for j, i in pairs))
        if weight(second) > weight(first):
            for j, i in second:
                take(j, i, False)
        for j, i in named():
            if half(old[i], new[j]):
                take(j, i, True)
        for j, i in renamed():
            take(j, i, False)

    # 3. changed rows between two known neighbours
    j = 0
    while j < len(new):
        if pair[j] is not None:
            j += 1
            continue
        k = j
        while k < len(new) and pair[k] is None:
            k += 1
        above = pair[j - 1][0] if j else -1
        below = pair[k][0] if k < len(new) else len(old)
        if below - above - 1 == k - j and not any(used[above + 1:below]):
            for t in range(k - j):
                i, n = above + 1 + t, new[j + t]
                o = old[i]
                if filled(o) <= 1 and filled(n) <= 1 or not filled(n):
                    take(j + t, i, True)                            # a list with one column, or a row that was emptied
                elif half(o, n):
                    equal = equal_cells(o, n)
                    best = k - j <= 64 and all(equal_cells(old[r], n) < equal for r in range(above + 1, below) if r != i)
                    one = equal >= max(2, filled(o) - 1)            # only one cell is different
                    take(j + t, i, best and (one or name is None or same(o[name], n[name])))
        j = k

    # 4. the old row with the most equal cells, at least half of them. Rare values lead to the candidates
    by_value = collections.defaultdict(list)
    for i, r in enumerate(old):
        if not used[i]:
            for c, v in enumerate(r):
                if v is not None:
                    by_value[(c, type(v), v)].append(i)
    offers = []
    for j, r in enumerate(new):
        if pair[j] is not None or not filled(r):
            continue
        lists = sorted((by_value[k] for k in ((c, type(v), v) for c, v in enumerate(r) if v is not None) if k in by_value), key=len)
        candidates = set()
        for rows in lists:
            if len(rows) > 64:                                      # a common value: only the old rows near this place
                if candidates:
                    break
                near = bisect.bisect_left(rows, j)
                rows = rows[max(0, near - 100):near + 100]
            candidates.update(rows)
        best = sorted(((-equal_cells(old[i], r), abs(i - j), i) for i in candidates))[:8]
        for n, (equal, distance, i) in enumerate(best):
            if -equal * 2 >= filled(r) and half(old[i], r):
                only = n == 0 and (len(best) < 2 or best[1][0] > equal)
                offers.append((equal, distance, j, i, only and name is None))
    for equal, distance, j, i, sure in sorted(offers):
        if pair[j] is None and not used[i]:
            take(j, i, sure)

    # 5. the same name, though most of the row is new. And an empty row belongs to a free empty old row between its neighbours. It never makes a
    # move alone: one from elsewhere only when other rows were moved
    for j, i in named() if name is not None else ():
        take(j, i, False)
    known = [(j, p[0]) for j, p in enumerate(pair) if p]
    chain = [known[n] for n in _longest_rise([i for _, i in known])]
    blank, empty = [j for j, r in enumerate(new) if pair[j] is None and not filled(r)], [i for i, r in enumerate(old) if not used[i] and not filled(r)]
    for j in blank:
        k = bisect.bisect_left(chain, (j,))
        n = bisect.bisect_right(empty, chain[k - 1][1] if k else -1)
        if n < len(empty) and (k == len(chain) or empty[n] < chain[k][1]):
            take(j, empty.pop(n), True)
    if len(chain) < len(known):
        for j, i in zip([j for j in blank if pair[j] is None], empty):
            take(j, i, True)

    # 6. every column still has exactly its old values: nothing was typed, but parts of the rows were moved. What is left belongs together
    if len(old) == len(new) and not all(used) and all(collections.Counter(k[c] for k in old_keys) == collections.Counter(k[c] for k in new_keys) for c in range(width)):
        free = (i for i in range(len(old)) if not used[i])
        for j in range(len(new)):
            if pair[j] is None:
                take(j, next(free), False)

    # 7. Some rows seem to stand in another order. Were they moved? Or were cells typed, so that a row looks like another one now? Then the
    # changes would go to a wrong place of the file
    def price(pairs):
        """The different cells of all pairs, and the filled cells of the rows that went or came. -> (price, price in one step, was it one column)

        A whole column can get new values in one step (all prices plus ten percent). So in the second price the column with the most different cells
        counts for three cells at the most. It was this one column when two of three different cells stand there. A column with names must be the one"""
        gone, come, weight, by = set(range(len(old))), 0, lambda r: max(1, filled(r)), [0] * max(1, width)
        for j, p in enumerate(pairs):
            if p is None:
                come += weight(new[j])
                continue
            gone.discard(p[0])
            if old_keys[p[0]] != new_keys[j]:
                for c, (a, b) in enumerate(zip(old[p[0]], new[j])):
                    by[c] += not same(a, b)
        full, total = max(by), sum(by) + max(come, sum(weight(old[i]) for i in gone))
        return total, total - max(full - 3, 0), full > 3 and full * 3 >= sum(by) * 2 and (name is None or by[name] == full)
    fits = lambda o, n: filled(o) <= 1 and filled(n) <= 1 or not filled(n) or half(o, n)
    place = [(j, fits(old[j], n)) if j < len(old) else None for j, n in enumerate(new)]                 # every row where it stood
    numbers = [p[0] for p in pair if p]
    moved = len(numbers) - len(_longest_rise(numbers))
    if moved:
        is_sorted = name is None and moved >= 4 and _sorted_by([[_rank(v) for v in r] for r in old], [i for i in numbers if i > head])
        if is_sorted:                                               # sorting in Excel keeps equal rows in their order
            partner, equal = {p[0]: j for j, p in enumerate(pair) if p}, collections.defaultdict(list)
            for i, k in enumerate(old_keys):
                equal[k].append(i)
            for rows in equal.values():
                if len(rows) > 1 and all(i in partner for i in rows):
                    there = sorted(partner[i] for i in rows)
                    sure = [pair[j][1] for j in there]
                    for j, i, s in zip(there, rows, sure):
                        pair[j] = i, s
        # What the way without moving a row may cost more: two cells for each of the first three moved rows. More rows only count as typed when
        # something was typed at all. Nothing more when the sheet is sorted now, or when a column names the rows
        more = lambda cells: cells + 2 * min(moved, 3) + min(max(moved - 3, 0), cells)
        cells, in_one_step, _ = price(pair)
        limit = more(in_one_step) if cells and not is_sorted else -1

        def one_column(pairs):
            _, cost, whole = price(pairs)
            return whole and cost <= limit
        if one_column(place):
            return place
        guess, rest = [j for j, p in enumerate(pair) if p and not p[1]], [p[0] for p in pair if p and p[1]]
        if len(guess) == 1 and rest == sorted(rest):                # one guess alone does not move a row: this one went, and another one came there
            pair[guess[0]] = None
        most = price(pair)[0]
        if name is None and not is_sorted:
            most += more(cells) - cells
        way = _in_order(old, new, lambda o, n: half(o, n) or name is not None and o[name] is not None and same(o[name], n[name]),
                        max(most, limit) + len(new) if limit >= 0 else most)
        if way and (price(way)[0] <= most or one_column(way)):
            kept = {p[0] for p in way if p}
            gone = {k for i, k in enumerate(old_keys) if i not in kept and filled(old[i]) > 1}
            if not any(p is None and new_keys[j] in gone for j, p in enumerate(way)):      # else a whole row went here and came there: it was moved
                pair = way

    # 8. or does every row stand where it stood, and only cells were moved? The way with fewer different cells wins
    return place if price(place)[0] < price(pair)[0] else pair


# ================================================================ 8. what a changed cell becomes

Ask = collections.namedtuple('Ask', 'kind new form lead')
# Not sure: the person decides. new: the value of the workbook, plainly written. form: the same in the form of its column.
# Both can be None: then this answer is not offered. lead: the answer that we suggest, '' means: keep the old text


def fifteen(value):
    """The number with 15 digits, as Excel keeps it: 0.30000000000000004 -> 0.3. Never in the form 1E+20"""
    return decimal.Decimal('%.15g' % value) if value else decimal.Decimal(0)


def number_text(value, decimals):
    """At least `decimals` digits after the point, and never fewer than the number has"""
    whole, _, rest = format(fifteen(value), 'f').partition('.')
    rest = rest.rstrip('0').ljust(decimals, '0')
    return whole + ('.' + rest if rest else '')


def places_of(value):
    return len(number_text(value, 0).partition('.')[2])


def rounded(value, decimals):
    """As Excel shows it: half goes away from zero, counted in the 15 digits"""
    text = format(fifteen(value).quantize(decimal.Decimal(1).scaleb(-decimals), decimal.ROUND_HALF_UP), 'f')
    return text[1:] if re.match(r'-0(\.0*)?\Z', text) else text


def percent_text(value):
    return number_text(float(fifteen(value) * 100), 0) + '%'


def day_text(serial):
    """A day number of Excel -> 2026-12-24, 12:30 or 2026-12-24 12:30. None when it is no date after February 1900"""
    seconds = int(rounded(serial * 86400, 0))
    day, rest = divmod(seconds, 86400)
    clock = '%02d:%02d' % (rest // 3600, rest // 60 % 60) + (':%02d' % (rest % 60) if rest % 60 else '')
    if day == 0 and rest:
        return clock
    if not 61 <= day < 2958466:
        return None
    text = (datetime.date(1899, 12, 30) + datetime.timedelta(days=day)).isoformat()
    return text + ' ' + clock if rest else text


def real_day(year, month, day):
    """Is there such a day? 2026-02-30 is a slip of the finger. Before 1700 it is a Hijri year: 12 months with up to 30 days"""
    year, month, day = int(year), int(month), int(day)
    days = (31, 29 if year % 4 == 0 and (year % 100 or year % 400 == 0) else 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31)
    return 1 <= month <= 12 and 1 <= day <= (30 if year < 1700 else days[month - 1])


_compact = re.compile(r'(?:19|20)[0-9]{2}(0[1-9]|1[0-2])(0[1-9]|[12][0-9]|3[01])\Z')
_comma_number = re.compile(r'-?(?:[0-9]+|[0-9]{1,3}(?:\.[0-9]{3})+),([0-9]+)\Z')
_code_length = re.compile(r'\+?[0-9]+\Z|(?=.*[0-9])(?=.*[A-Za-z:])[A-Za-z0-9:_/.-]+\Z')       # 0501234567, SKU-0014, 08:30
_barcode = re.compile(r'-?[0-9]{12,}\Z')                           # 12 digits and more, and nothing else
_grouped = re.compile(r'-?[0-9]{1,3}(?:,[0-9]{3})+(?:\.([0-9]+))?\Z')
_brackets = re.compile(r'\([0-9][0-9.,]*\)\Z')
DATES = range(18264, 73416)                                         # 1950-01-01 to 2100-12-31 as Excel counts days
# characters that nobody sees: direction marks that come along when a phone number is copied, zero-width spaces, controls
_hidden = re.compile('[\x00-\x08\x0b-\x1f\x7f\u00ad\u061c\u200b\u200e\u200f\u202a-\u202e\u2060-\u2069\ufeff]|\\A[\u00a0\u2007\u202f]+|[\u00a0\u2007\u202f]+\\Z')


class Facts:
    """What the old column looks like. Needed to see what does not fit"""

    def __init__(self, table, c):
        form = table.forms[c]
        self.number, self.decimals, self.why = form.number, form.decimals, form.why
        texts = [row[c] for y, row in enumerate(table.text) if y > table.head and c < len(row) and row[c]]
        numbers = [n for n in map(as_number, texts) if n]
        # 1250.00 or 1250? As most whole numbers of this column. And 2.5 or 2.50? 1.5 next to 2.25 says: never a zero at the end
        wholes = collections.Counter(d for v, d in numbers if v == int(v))
        self.whole = most_common(wholes) if wholes else self.decimals
        points = collections.Counter(d for _, d in numbers if d)
        if points:
            padded = any(d and s[-1] == '0' for s, (_, d) in ((s, as_number(s) or (0, 0)) for s in texts))
            self.decimals = most_common(points) if len(points) == 1 or padded else 0
        self.words = {s for s in texts if not as_number(s)}
        self.most_places = max((d for _, d in numbers), default=0)
        self.biggest = max((abs(v) for v, _ in numbers), default=0.0)
        whole = [s for s in texts if _digits.match(s)]
        days = sum(v == int(v) and int(v) in DATES for v, _ in numbers)
        self.holds_days = days * 10 >= max(1, len(numbers) if self.number else len(texts))
        # codes with a fixed length: a shorter number has perhaps lost a zero
        lengths = collections.Counter(map(len, whole))
        self.zeros = any(s[0] == '0' and len(s) > 1 for s in whole)
        fixed = len(lengths) == 1 and min(lengths) > 4 and len(whole) >= (10 if self.number else 2) and (not self.number or len(whole) == len(numbers))
        self.length = most_common(lengths) if self.zeros or fixed else 0
        plus = sum(s[0] == '+' and _digits.match(s[1:]) is not None for s in texts)
        self.plus = 0 if not plus else 2 if not whole else 1        # +966501234567: 2 when no number stands there without it
        self.mark = bool(texts) and all(s[0] == "'" for s in texts)     # '0123: some programs write ' in front of every value
        self.some_mark = any(s[0] == "'" for s in texts)            # 's-Hertogenbosch
        # what this column has at all. In an empty column nothing is strange
        self.plain = not texts or bool(whole or numbers)            # a plain number
        self.point = not texts or any(d for _, d in numbers)        # a number with a decimal point
        self.minus = not texts or any(s[0] in '-(' for s in texts)  # a number below zero
        self.brackets = any(_brackets.match(s) for s in texts) and not any(s[0] == '-' for s in texts)     # (5.00) and not -5.00
        commas = collections.Counter(len(m.group(1)) for m in map(_comma_number.match, texts) if m)
        self.comma = 0 if self.number or sum(commas.values()) <= sum(d > 0 for _, d in numbers) else most_common(commas)
        grouped = collections.Counter(len(m.group(1) or '') for m in map(_grouped.match, texts) if m)
        self.grouped = most_common(grouped) if grouped and not self.comma and all(abs(v) < 1000 for v, _ in numbers) else None
        self.true_words = next((w for w in (('TRUE', 'FALSE'), ('true', 'false'), ('True', 'False')) if self.words & set(w)), None)
        self.date = self._date(texts)
        years = [y for y in map(self.year, texts) if y]
        self.years = (min(years), max(years)) if years else None    # 1447 too: days of the Hijri calendar
        self.equals = any(s[0] == '=' for s in texts)
        some = lambda found: sum(map(bool, found)) * 10 >= max(1, len(texts))     # at least one in ten: then it belongs to this column
        self.hidden = some(_hidden.search(s) for s in texts)
        self.edges = some(_edge.match(s) for s in texts)
        codes = [len(s) for s in texts if _code_length.match(s)]
        usual = most_common(collections.Counter(codes)) if len(codes) >= 3 and len(codes) * 2 >= len(texts) else 0
        self.usual = usual if usual > 4 and codes.count(usual) * 10 >= len(codes) * 9 else 0     # nearly all codes have this length
        self.short = self.number or len(texts) >= 3 and not any(map(_barcode.match, texts))     # a barcode here is a slip of the scanner
        self.western = any(re.search('[0-9]', s) for s in texts) and not any(_east.search(s) for s in texts)
        fields = [row[c] for y, row in enumerate(table.raw) if (y > table.head or len(table.raw) == 1) and c < len(row)]
        full = [f for f in fields if f not in ('', '""')]
        free = [f for f in full if not table.special.search(text_of(f))]    # "a, b" needs its quotes: it says nothing about the habit
        self.quoted = sum(f[0] == '"' for f in free) * 2 > len(free) if free else None
        self.empty_quoted = fields.count('""') * 2 > len(fields) - len(full) if len(fields) > len(full) else None

    @staticmethod
    def _date(texts):
        """-> how this column writes a day: 'iso', 'compact' (20261224), or (day first?, sign, two digits?), or None"""
        enough = lambda matches: texts and len(matches) * 10 >= len(texts) * 9       # "unknown" may stand between the days
        if enough([s for s in texts if _iso.match(s)]):
            return 'iso'
        if enough([s for s in texts if _compact.match(s)]):
            return 'compact'
        found = [m for m in map(_european.match, texts) if m]
        if not enough(found) or len({m.group(2) for m in found}) > 1:
            return None
        first, second = max(int(m.group(1)) for m in found), max(int(m.group(3)) for m in found)
        if (first > 12) == (second > 12):
            return None                                             # 03/04/2026: nobody can tell day and month
        return first > 12, found[0].group(2), all(len(m.group(1)) == len(m.group(3)) == 2 for m in found)

    def year(self, text):
        """The year of a day in the form of this column, or None"""
        if self.date in ('iso', 'compact'):
            return int(text[:4]) if (_iso if self.date == 'iso' else _compact).match(text) else None
        return int(text[-4:]) if self.date and _european.match(text) else None

    def far_year(self, text):
        """More than ten years before or behind all days of this column. Excel makes 1930 of 5/1/30, and 2026 of a day in 1447"""
        year = self.year(text)
        return bool(year and self.years) and not self.years[0] - 10 <= year <= self.years[1] + 10

    def no_day(self, text):
        """True: this column holds only days, and the text is none, or not in the order of this column"""
        if self.date in (None, 'compact') or text in self.words:
            return False
        if self.date == 'iso':
            return not _iso.match(text) or not real_day(text[:4], text[5:7], text[8:])
        m = _european.match(text)
        day, month = (int(m.group(1)), int(m.group(3)))[::1 if self.date[0] else -1] if m else (0, 0)
        return not m or m.group(2) != self.date[1] or not real_day(m.group(4), month, day) or self.date[2] and len(text) < 10

    def tidy(self, text):
        """3.1.2027 or 2027-1-3, typed where the others are like 24.12.2026 -> 03.01.2027. None when it is no day in the order of this column"""
        m, e = re.match('([0-9]{4})-([0-9]{1,2})-([0-9]{1,2})\\Z', text), _european.match(text)
        if m:
            year, month, day = m.groups()
        elif e and self.date not in ('iso', 'compact'):
            day, month, year = [e.group(1), e.group(3)][::1 if self.date[0] else -1] + [e.group(4)]
        else:
            return None
        return self.day('%s-%02d-%02d' % (year, int(month), int(day))) if real_day(year, month, day) else None

    def day(self, text):
        """2026-12-24 in the form of this column"""
        if not text or self.date in (None, 'iso') or len(text) != 10:
            return text
        if self.date == 'compact':
            return text.replace('-', '')
        day_first, sign, two = self.date
        year, month, day = text.split('-')
        return sign.join([p if two else str(int(p)) for p in ((day, month) if day_first else (month, day))] + [year])


class NewColumn(Facts):
    """Facts for a column that the CSV does not have: nothing to compare with, so only what is wrong in every column"""

    def __init__(self, cells):
        self.number, self.why, self.words, self.date, self.true_words, self.comma, self.length = False, 'new', set(), None, None, 0, 0
        self.years, self.edges, self.usual, self.short = None, False, 0, False
        self.some_mark = False
        self.plus, self.mark, self.plain, self.point, self.minus, self.brackets, self.grouped = 0, False, True, True, True, False, None
        self.holds_days, self.zeros, self.biggest, self.equals, self.hidden, self.western = True, False, 0.0, False, False, False
        self.quoted = self.empty_quoted = None
        shown = collections.Counter(c.places for c in cells if c.kind == 'n' and c.look == '' and c.places is not None)
        self.decimals = self.whole = most_common(shown) if shown else 0
        self.most_places = max(shown) if shown else 2


_east = re.compile('[\u0660-\u0669\u06f0-\u06f9]')                  # Arabic and Persian digits
_to_west = {**{0x660 + i: str(i) for i in range(10)}, **{0x6f0 + i: str(i) for i in range(10)}, 0x66b: '.', 0x66c: ','}


def loose_numbers(text):
    """What a spreadsheet could make of a text, generously: 007, 1E5, +5, (5), $5, 1,234.50, 12,50, 5 %, Arabic digits. Only
    used to find numbers that lost their form, never to write one"""
    t = re.sub('[' + SPACE + '$\u00a3\u00a5\u20ac\u20c0\u20c1\ufdfc]', '', _hidden.sub('', text)).translate(_to_west)
    t = t[1:] if t[:1] == "'" else t
    t = '-' + t[1:-1] if t[:1] == '(' and t[-1:] == ')' else t
    out = set()
    for thousands, point in ((',', '.'), ('.', ',')):
        s = t.replace(thousands, '').replace(point, '.')
        percent = s[-1:] == '%'
        if _float.match(s[:-1] if percent else s):
            v = float(s[:-1] if percent else s)
            out.add('%.15g' % ((v / 100 if percent else v) + 0.0))  # + 0.0: -0 is 0
    return out


def short(value, cell, decimals):
    """All digits that a person typed. Of a formula, or of a number with a long tail, only those that the column has"""
    long = cell.formula is not None or len(fifteen(value).as_tuple().digits) == 15
    return rounded(value, decimals) if long and places_of(value) > decimals else number_text(value, decimals)


def near(old, value):
    """18900 -> 19900: the old number was of the same size, so the new one is no day by accident"""
    n = as_number(old or '')
    return n is not None and abs(value) <= 3 * abs(n[0]) and abs(n[0]) <= 3 * abs(value)


def decide(cell, facts, old, title, shift):
    """-> the new text (str) or Ask. The cell does not hold the value that we put there. old: the old text, None in a new row.

    An answer never jumps over a question. What we suggest is given to the rules once more, as if it had been typed. When they
    would ask about it, we follow their suggestion, and when they have none, we have none either"""
    first = _decide_once(cell, facts, old, title, shift)
    if isinstance(first, str) or not first.lead or getattr(first, first.lead) is None:
        return first
    text = getattr(first, first.lead)
    for _ in range(4):
        then = text if text == old else _decide_once(Cell('s', text, cell.look if cell.kind == 's' else '', None, None), facts, old, title, shift)
        if not isinstance(then, str) and (not then.lead or getattr(then, then.lead) is None):       # RTL mark + 46380: without the mark it could be a day
            text = then.form if then.kind == 'word' and then.form else text                         # 2026-1-5 -> 2026-01-05
            return first._replace(lead='', **{'form': text} if first.lead == 'form' else {})
        before, text = text, then if isinstance(then, str) else getattr(then, then.lead)
        if text == before:                                          # it stands: written as it is, or asked with just this suggestion
            break
    else:
        return first._replace(lead='')
    if first.lead == 'form':
        return first._replace(form=text)
    return first if text == first.new else first._replace(lead='')  # new is always the plain value of the workbook


def _decide_once(cell, facts, old, title, shift):
    kind, value = cell.kind, cell.value
    n = as_number(value) if kind == 's' and facts.number and not title else None
    if n:                                                           # "13.5" as text, after the form Text or "Text to Columns": the number 13.5
        kind, value, cell = 'n', n[0], Cell('n', n[0], '', None, cell.formula)
    if kind == 's':
        return _decide_text(value, facts, old, title, cell.look == 'mark')
    if kind == 'e':
        return Ask('error' if value else 'no-result', None, None, '')
    if kind == 'b':
        if facts.true_words and not title:
            return facts.true_words[0 if value else 1]
        return Ask('truth', 'TRUE' if value else 'FALSE', None, '')
    if kind == 'n' and (abs(value) >= 1e15 or value and abs(value) < 1e-15):
        return Ask('long', None, None, '')
    if cell.look == 'date':
        plain = None
        if kind == 'd':
            m = re.match(r'([0-9]{4}-[0-9]{2}-[0-9]{2})(?:T([0-9]{2}:[0-9]{2})(?::00(?:\.0+)?)?Z?)?\Z', value)
            text = (m.group(1) if (m.group(2) or '00:00') == '00:00' else m.group(1) + ' ' + m.group(2)) if m else None
        else:
            text = day_text(value + (shift if value >= 1 else 0)) if value >= 0 else None
            if int(value + shift) not in DATES and not facts.date:  # 5.25 in a cell that Excel still shows as a date
                plain = number_text(value, (facts.whole if value == int(value) else facts.decimals) if facts.number and not title else 0)
        if text and _iso.match(text) and facts.date == 'iso' and not title and not facts.far_year(text):
            return text
        return Ask('date', plain, facts.day(text), 'new' if plain and facts.number and not title and abs(value) >= 1 else '')
    plain = number_text(value, 0)
    if cell.look == 'percent':
        return Ask('percent', plain, percent_text(value), '')
    whole = value == int(value)
    if title:                                                       # a year typed as a title: 2027 and not 2027.00
        if cell.look:
            return Ask('form', plain, None, '')
        if old and old != plain and '%.15g' % value in loose_numbers(old):
            return Ask('twin', plain, None, '')
        return Ask('maybe-date', plain, day_text(value + shift), '') if whole and int(value + shift) in DATES else plain
    if not facts.number:
        if plain == old:                                            # 42 is still 42, only the kind of the cell changed
            return plain
        if old and '%.15g' % value in loose_numbers(old):
            return Ask('twin', plain, None, '')
    own = facts.number or facts.why == 'new'                        # else the column says nothing about decimals: as the cell shows it
    padded = number_text(value, (facts.whole if whole else facts.decimals) if own else cell.places or 0)
    if n and as_number(old or '') and as_number(old)[0] == value:   # the same number as text. In its form, or we ask
        return padded if padded == old else Ask('twin', padded, None, '')
    if cell.look == 'pad':
        return Ask('form', plain, plain.zfill(cell.places) if whole and value >= 0 else None, 'form')
    if cell.look == 'other':
        return Ask('form', padded, None, '')
    if whole and int(value + shift) in DATES and not facts.holds_days and not near(old, value):
        return Ask('maybe-date', padded, facts.day(day_text(value + shift)), '')
    if facts.mark:
        return Ask('apostrophe', padded, "'" + plain, 'form')
    if facts.plus and whole and value > 0:
        return Ask('plus', plain, '+' + plain, 'form' if facts.plus == 2 else '')
    if whole and value >= 0 and len(plain) < facts.length:
        return Ask('zeros', plain, plain.zfill(facts.length), 'form' if facts.zeros else 'new')
    if facts.comma:
        return Ask('comma', plain, short(value, cell, facts.comma).replace('.', ','), 'form')
    if facts.brackets and value < 0:
        return Ask('word', plain, '(' + short(-value, cell, cell.places or 0) + ')', 'form')
    if facts.grouped is not None and abs(value) >= 1000:
        parts = short(value, cell, facts.grouped).split('.')
        return Ask('comma', plain, '.'.join([re.sub('(?<=[0-9])(?=([0-9]{3})+\\Z)', ',', parts[0])] + parts[1:]), 'form')
    if facts.why == 'spelling':
        return Ask('spelling', plain, number_text(value, facts.most_places), '')
    if facts.no_day(plain) or not facts.plain or not facts.number and (not whole and not facts.point or value < 0 and not facts.minus):
        #                                                           # no other text here is such a number: +966, 5 kg, AB-1
        return Ask('word', padded, None, '')
    most = facts.most_places if own else 15 if cell.places is None else cell.places
    if places_of(value) > most or not whole and len(fifteen(value).as_tuple().digits) == 15:
        to = most if own else cell.places                           # rounding to whole numbers is offered, never suggested
        less = None if to is None else rounded(value, to)
        if own and less and not facts.decimals:
            less = number_text(float(less), 0)                      # 14.5 and not 14.50, where no number has a zero at its end
        return Ask('decimals', padded, less, 'new' if cell.formula is None else 'form' if own and to else '')
    if facts.number and facts.most_places and whole and facts.biggest and abs(value) > 10 * facts.biggest:
        return Ask('far', padded, None, '')
    return padded


def _decide_text(text, facts, old, title, mark):
    clean = _hidden.sub('', text)

    def plain(s):
        """The same text in the form of the column, when it is a number after all"""
        n = as_number(_space.sub('', s)) if facts.number and not title else None
        return number_text(n[0], max(facts.whole if n[0] == int(n[0]) else facts.decimals, n[1])) if n else s
    if clean != text and not facts.hidden and not _hidden.search(old or ''):
        return Ask('hidden', text, plain(clean), 'form')
    if not title and facts.western and _east.search(text) and not any(unicodedata.category(c)[0] == 'L' for c in text):
        return Ask('digits', text, plain(clean.translate(_to_west)), 'form')   # typed on an Arabic keyboard, in a column with 0 to 9
    if text[0] != "'" and ((old or '')[:1] == "'" or not title and (facts.mark or mark and facts.some_mark)):
        return Ask('apostrophe', text, "'" + text, 'form')          # Excel takes the first ' of a typed text for itself
    if title or facts.number and (text in facts.words or _minus_zero.match(text)):
        return text
    if facts.number:                                                # 12,50 where the others are like 12.50. But 1,250 can be two things
        point = clean.replace(',', '.') if re.match('-?[0-9]+,([0-9]{1,2}|[0-9]{4,})\\Z', clean) else clean
        return Ask('word', text, plain(point) if plain(point) != clean else None, '')
    if facts.comma and re.match('-?[0-9]+\\.[0-9]+\\Z', text) and text not in facts.words:
        return Ask('comma', text, text.replace('.', ','), 'form')
    if facts.no_day(text):
        return Ask('word', text, facts.tidy(text), '')
    if text[0] == '=' and len(text) > 1 and not facts.equals:
        return Ask('equals', text, None, '')
    return text


def options_of(ask, old, sure):
    """-> [(answer, text)] with the suggested answer first, or None first when we suggest nothing.

    "keep" is offered only when the row is surely the old one. A twin is sure by itself: the old text is the same number.
    """
    texts = {'keep': old if old is not None and (sure or ask.kind == 'twin') else None, 'new': ask.new, 'form': ask.form}
    out = []
    for answer in (ask.lead, 'keep', 'new', 'form'):
        text = texts.get(answer)
        if text is not None and text not in [t for _, t in out] and (answer == 'keep' or text != texts['keep']):
            out.append((answer, text))
    lead = bool(out) and out[0][0] in ('keep', ask.lead)
    if texts['keep'] is None and '' not in [t for _, t in out]:
        out.append(('empty', ''))
        lead = lead or old is None and len(out) == 1                # a new row with an error: there is nothing else to write
    return out if lead else [None] + out


ALIKE = {'\u06cc': '\u064a'}                                        # the Persian yeh looks like the Arabic one


# ================================================================ 9. the whole way back

# every kind of question, in the order in which the window shows them
KINDS = ('head', 'alone', 'column', 'error', 'no-result', 'stale', 'long', 'twin', 'zeros', 'plus', 'apostrophe', 'date', 'maybe-date', 'percent', 'truth',
         'form', 'decimals', 'comma', 'spelling', 'digits', 'far', 'word', 'hidden', 'equals', 'letters', 'merged', 'titles',
         'shifted-row', 'emptied-row', 'blank-row', 'total-row', 'loose-row')


class Slot:
    """One cell that does not hold the value that we put there. ask: None when the text is simply written"""
    __slots__ = ('text', 'ask', 'old', 'now', 'formula', 'shaped')

    def __init__(self, what, old, now, formula=False):
        self.text, self.ask = (None, what) if isinstance(what, Ask) else (what, None)
        self.old, self.now, self.formula, self.shaped = old, now, formula, False

    def question(self, kind):
        """Turns a cell that would simply be written into a question"""
        ask = self.ask
        self.shaped = ask is not None and ask.lead == 'form' and ask.form is not None                # 501234567 -> 0501234567
        text = self.text if ask is None else ask.form if self.shaped else ask.new
        self.ask, self.text = Ask(kind, text, None, ''), None

    def old_result(self, by_hand):
        """Excel calculates only when it is told to: the result of a formula can be an old one, whatever else is to say about it"""
        if self.formula and by_hand and (self.ask is None or self.ask.new or self.ask.form):
            self.ask, self.text = Ask('stale', self.text, None, '') if self.ask is None else self.ask._replace(kind='stale', lead=''), None


class Row:
    __slots__ = ('y', 'source', 'sure', 'cells', 'more', 'kind', 'count', 'stays')

    def __init__(self, y, source, sure):
        self.y, self.source, self.sure = y, source, sure
        self.cells, self.more, self.kind = [], {}, None             # cells[old column]: raw text, Slot, or None: column deleted
        self.count = 1                                              # empty rows that stand together are one Row
        self.stays = False                                          # emptied because its only cell moved away: better as it was

    def with_columns(self, cells):
        """The same row when these cells of new columns belong to the file. An empty one is a row outside of the list then"""
        row = copy.copy(self)
        if cells and row.kind == 'blank-row':
            row.kind = 'total-row' if any(c.formula and _wide.search(c.formula) for c in cells) else 'loose-row'
        return row


def steps(old, now, most):
    """How many cells must be deleted or inserted to make the one list into the other? None when it is more than `most`"""
    reach = {1: 0}
    for count in range(most + 1):
        for way in range(-count, count + 1, 2):
            a = reach[way + 1] if way == -count or way != count and reach[way - 1] < reach[way + 1] else reach[way - 1] + 1
            while a < len(old) and a - way < len(now) and old[a] == now[a - way]:
                a += 1
            reach[way] = a
            if a >= len(old) and a - way >= len(now):
                return count
    return None


def moved_by(old, now):
    """How many columns to the left (below 0: to the right) the cells of a row moved because one was deleted (or inserted), else 0"""
    changed = [n for n, (a, b) in enumerate(zip(old, now)) if not same(a, b)]
    if len(changed) >= 3:
        for far in (1, 2, 3, -1, -2, -3):
            behind = range(changed[0], len(old) - far) if far > 0 else range(changed[0] - far, len(old))
            if all(same(old[n + far], now[n]) for n in behind) and sum(n in changed and now[n] is not None for n in behind) >= 2:
                return far
    return 0


def shown(cell, shift=0):
    """What a person sees in the lists for this cell: a day as a day, a percentage as a percentage"""
    if cell is None:
        return ''
    if cell.kind == 'b':
        return 'TRUE' if cell.value else 'FALSE'
    if cell.kind != 'n':
        return cell.value or ''
    if cell.look == 'percent' and abs(cell.value) < 1e15:
        return percent_text(cell.value)
    day = day_text(cell.value + (shift if cell.value >= 1 else 0)) if cell.look == 'date' and 0 <= cell.value < 1e7 else None
    return day or number_text(cell.value, 0)


class Review:
    """Compares the workbook with the untouched CSV. Nothing is written to disk here"""

    def __init__(self, workbook, csv, note=None, allowed=('added',), system=None):
        if note and note.get('rules', 1) > RULES:
            raise Refused('newer-rules')
        if note and hashlib.sha256(csv).hexdigest() != note['sha256']:
            raise Refused('csv-changed')
        self.table = table = Table(csv, note, system)
        book = Workbook(workbook) if isinstance(workbook, bytes) else workbook     # tests give a sheet without a file
        self.places = find_places(book, table, allowed)
        self.now, self.shift = self.places.now, book.shift
        self.sheet = book.sheet(self.places.part)
        self.layout = layout_of(self.sheet, self.now, table)
        self.warnings, self.notes = [], []
        self.on_disk = None                                         # the rows of the CSV that stands on the disk now: 10.2 and 10.8. None: the opened one
        self.facts, self.twins = [Facts(table, c) for c in range(table.width)], {}
        self._style()
        self._rows(book.by_hand)
        self._other_sheets(book)

    # ------------------------------------------------ how this file writes

    def _style(self):
        table = self.table
        ends = collections.Counter(e for e in table.ends if e)
        self.line_end = max(ends, key=lambda e: (ends[e], e)) if ends else '\r\n'
        breaks = [s for row in table.text for s in row if '\n' in s]
        self.inner_break = '\r\n' if sum('\r\n' in s for s in breaks) * 2 > len(breaks) else '\n'
        known = [f.quoted for f in self.facts if f.quoted is not None]
        self.mostly_quoted = sum(known) * 2 > len(known)
        widths = collections.Counter(len(r) for y, r in enumerate(table.raw) if y > table.head and r != [''])
        self.usual_width = most_common(widths) if widths else table.width

    def raw_of(self, text, c, old=None):
        """The new text as a field: quotes as most of its neighbours have them, and always where they are needed.
        c: column in the CSV, None for a new one"""
        facts = self.facts[c] if c is not None else None
        if '\n' in text:
            here = self.inner_break if old is None or '\n' not in old else '\r\n' if '\r\n' in old else '\n'
            text = text.replace('\r\n', '\n').replace('\n', here)
        quoted = facts.quoted if facts and facts.quoted is not None else self.mostly_quoted
        if text == '':
            quoted = facts.empty_quoted if facts and facts.empty_quoted is not None else self.mostly_quoted and quoted
        return '"' + text.replace('"', '""') + '"' if quoted or self.table.special.search(text) else text

    def title(self, column):
        """What a person calls this column (1, 2, 3: of the CSV, -4: a new one in place 4 of the sheet): its title, or the letter that she sees
        in Excel when the title is empty or stands there twice"""
        titles = self.table.text[self.table.head] if self.table.titles else []
        x = -1 - column if column < 0 else self.now[column - 1]
        name = self.extra[x][0] if column < 0 else (titles + [''] * column)[column - 1]
        twice = (titles + [title for title, _, _ in self.extra.values()]).count(name) > 1
        return name if _space.sub('', name) and not twice else column_letters(column if x is None else x + 1)

    def names_of_new_columns(self):
        """A new column is known by its title, the second one with the same title by title, U+0000 and number"""
        seen, names = collections.Counter(), {}
        for place in sorted(self.extra):
            title = self.extra[place][0]
            seen[title] += 1
            names[-1 - place] = 'new ' + title + ('\0%d' % seen[title] if seen[title] > 1 else '')
        return names

    def fits(self, text):
        try:
            encode(text, self.table.letters.name)
            return '\0' not in text
        except MissingLetter:
            return False

    # ------------------------------------------------ rows and cells

    def _rows(self, by_hand):
        table, now, sheet = self.table, self.now, self.sheet
        alive = [c for c in range(table.width) if now[c] is not None]
        known = {now[c]: c for c in alive}
        self.added = collections.defaultdict(dict)                  # what stands in columns that the CSV does not have
        for y, cells in sheet.rows.items():
            for x, cell in cells.items():
                if x not in known:
                    self.added[x][y] = cell
        self.found = rows = [{known[x]: cell for x, cell in sheet.rows.get(y, {}).items() if x in known}
                             for y in range(max(sheet.rows, default=-1) + 1)]
        while rows and not rows[-1]:
            rows.pop()
        self.old_count = len(table.put)
        while self.old_count and not any(v is not None for v in table.put[self.old_count - 1]):
            self.old_count -= 1                                     # blank lines at the end cannot be seen in Excel: they stay
        if not rows and self.old_count:
            raise Refused('sheet-empty')
        pair = match_rows([[row[c] if c < len(row) else None for c in alive] for row in table.put[:self.old_count]],
                          [[self._as_it_was(c, row.get(c)) for c in alive] if row else () for row in rows], table.head)
        shifted = self._shifted(pair, alive)
        named = key_column([[row[c] if c < len(row) else None for c in alive] for row in table.put[table.head + 1:self.old_count]])
        self.name = None if named is None else alive[named]         # the column that names every row, as in match_rows
        filled = [sum(row[c] is not None for c in alive if c < len(row)) for row in table.put[table.head + 1:self.old_count]]
        least = min(filter(None, filled), default=0)                # every row of the list has at least so many filled cells
        areas = [(t, l, min(b, len(rows)), min(r, max(known))) for (t, l), (b, r) in sheet.merged]
        if sum(max(0, b - t + 1) * max(0, r - l + 1) for t, l, b, r in areas) > MAX_CELLS:
            raise Refused('too-large', detail='the merged cells')
        merged = {(y, x) for t, l, b, r in areas for y in range(t, b + 1) for x in range(l, r + 1) if (y, x) != (t, l)}
        last = max([y for y, p in enumerate(pair) if p], default=-1)
        head = next((y for y, p in enumerate(pair) if table.titles and p and p[0] == table.head), -1)
        self.rows, gap, beside = [], False, {y for cells in self.added.values() for y in cells}
        below = sorted(y for y in beside if y >= len(rows))         # rows below the others that have something only in a new column
        for y, cells in [*enumerate(rows)] + [(y, {}) for y in below]:
            source, sure = pair[y] or (None, False) if y < len(rows) else (None, False)
            row = Row(y, source, sure)
            put, raw, text = (table.put[source], table.raw[source], table.text[source]) if source is not None else ([], [], [])
            if source is None and not cells:
                row.kind, gap = 'blank-row', gap or y > last
                before = self.rows[-1] if self.rows else None
                if before and before.kind == 'blank-row' and before.y + before.count == y and not beside & {y, before.y}:
                    before.count += 1
                    continue
            elif source is not None and not cells and any(v is not None for v, x in zip(put, now) if x is not None):
                row.kind = 'emptied-row'
            elif y in shifted:
                row.kind = 'shifted-row'
            elif source is None and any(cell.formula and _wide.search(cell.formula) and not pair[sheet.spilled.get((y, now[c]), y)]
                                        for c, cell in cells.items()):
                row.kind = 'total-row'                              # =SUM(G2:G15), =SUBTOTAL(109,[price]), or =UNIQUE(C2:C15), which
                                                                    # fills more than one row
            elif source is None and (gap or y < head):
                row.kind = 'loose-row'                              # below an empty row, or above the titles
            elif source is None and head >= 0 and all(same(table.put[table.head][c] if c < len(table.put[table.head]) else None, value_of(cells.get(c))) for c in alive):
                row.kind = 'loose-row'                              # the titles once more: another list was pasted with them
            elif source is None and len(cells) <= 2 and len(cells) * 3 <= least:
                row.kind = 'loose-row'                              # nearly empty: a remark, a total, or a formula that was dragged too far
            title = table.titles and source == table.head
            for c in range(max(len(raw), max(cells, default=-1) + 1, 0 if source is not None else self.usual_width)):
                if now[c] is None:
                    row.cells.append(None)
                    continue
                here, cell = c < len(put), cells.get(c)
                was = text[c] if here else None if source is None else ''
                if same(put[c] if here else None, value_of(cell)):  # exactly the value that we put there: the old bytes
                    row.cells.append(raw[c] if here else self.raw_of('', c))
                    continue
                slot = self._slot(cell, self.facts[c], was, title)
                if slot.ask is None and here and cell_text(slot.text) == cell_text(was):
                    row.cells.append(raw[c])                        # 13.50 typed as text is still 13.50
                    continue
                if slot.ask is None:
                    if cell is None and (y, now[c]) in merged:
                        slot.question('merged')
                    elif title and sheet.table:
                        slot.question('titles')                     # "Format as Table" fills empty titles and changes double ones
                slot.old_result(by_hand)
                row.cells.append(slot)
            self.rows.append(row)
        self._alone()
        # the titles must stand on top. Sorting without "my data has headers" moves them, deleting loses them
        first = next((r.source for r in self.rows if r.source is not None and any(table.text[r.source])), None)
        self.head = 'fine' if first == table.head or not table.titles or not self.old_count else 'moved' if head >= 0 else 'gone'
        self._columns(max(known) + 1, by_hand)
        formulas = sum(c.formula is not None for r in rows for c in r.values())
        hidden = sum(y < len(rows) for y in sheet.hidden)
        self.notes += [n for n in (('formulas', formulas), ('hidden-rows', hidden)) if n[1]]

    def _shifted(self, pair, alive):
        """-> the rows in which a cell was deleted or inserted, and all cells behind it moved with it: the same values, but below other
        titles. When it was the first cell, nothing stands where it stood, and the partner is found here"""
        table, taken, out, last = self.table, {p[0] for p in pair if p}, set(), -1
        for y, cells in enumerate(self.found):
            if pair[y]:
                last = pair[y][0]
            if not cells or pair[y] and last == table.head:
                continue
            now = [value_of(cells.get(c)) for c in alive]
            for source in [last] if pair[y] else [i for i in range(last + 1, min(last + 21, self.old_count)) if i not in taken and i != table.head]:
                old = table.put[source]
                far = moved_by([old[c] if c < len(old) else None for c in alive], now)
                if far:
                    pair[y] = source, True
                    taken.add(source)
                    more = len(table.raw[source]) - self.usual_width
                    if not (0 < far <= more or more <= far < 0):    # else a row with a field too many, or one too few, was repaired
                        out.add(y)
                    break
        return out

    def _as_it_was(self, c, cell):
        """Only to find the row: "Convert to number" and the form Text change a whole column, and the rows are still the same. A number
        among texts counts as the only text that is this number, a text among numbers as its number"""
        return self._likely(c, value_of(cell))

    def _likely(self, c, value):
        if self.facts[c].number:
            n = as_number(value) if isinstance(value, str) else None
            return n[0] if n else value
        if not isinstance(value, float):
            return value
        if c not in self.twins:
            found = collections.defaultdict(set)
            for row in self.table.put[self.table.head + 1:]:
                for number in loose_numbers(row[c]) if c < len(row) and row[c] else ():
                    found[number].add(row[c])
            self.twins[c] = {number: texts.pop() for number, texts in found.items() if len(texts) == 1}
        return self.twins[c].get('%.15g' % value, value)

    def _slot(self, cell, facts, was, title):
        if cell is None:
            return Slot('', was, '')
        slot = Slot(decide(cell, facts, was, title, self.shift), was, shown(cell, self.shift), cell.formula is not None)
        if slot.ask is None and not self.fits(slot.text):
            alike = ''.join(ALIKE.get(ch, ch) for ch in slot.text)
            slot.ask, slot.text = Ask('letters', None, alike if self.fits(alike) else None, ''), None
        elif slot.ask:                                              # an answer that this alphabet cannot write is not offered
            slot.ask = slot.ask._replace(**{k: None for k in ('new', 'form') if getattr(slot.ask, k) and not self.fits(getattr(slot.ask, k))})
        return slot

    def _alone(self):
        """One column was sorted, or its cells were pushed up or down, and the other columns stayed: the values are all there,
        but beside other rows"""
        put, moved, count, like = self.table.put, set(), lambda values: collections.Counter((type(v), v) for v in values), self._likely
        if len({c for r in put[self.table.head + 1:self.old_count] for c, v in enumerate(r) if v is not None and self.now[c] is not None}) < 2:
            return                                                  # a list with one column: a value is the whole row
        stood = lambda r, c: same(like(c, put[r.source][c] if c < len(put[r.source]) else None), self._as_it_was(c, self.found[r.y].get(c)))
        places = [[r for r in self.rows if r.source not in (None, self.table.head) and not r.kind and c < len(r.cells) and isinstance(r.cells[c], Slot)
                   and not stood(r, c)] for c in range(self.table.width)]          # only made to a number, or to a text: this one did not move
        whole = max(map(len, places), default=0) >= 3 and all(      # nothing was typed at all: every column still has exactly its old values
            count(like(c, r[c] if c < len(r) else None) for r in put[:self.old_count]) == count(
                [self._as_it_was(c, r.get(c)) for r in self.found] + [None] * (self.old_count - len(self.found))) for c, here in enumerate(places) if self.now[c] is not None)
        for c, here in enumerate(places):
            cells = [(r.source, self._as_it_was(c, self.found[r.y].get(c)), r.cells[c]) for r in here]     # first made to numbers, then sorted: still sorted alone
            if len(cells) < 3 and not (whole and cells):
                continue
            old = lambda i: like(c, put[i][c]) if 0 <= i < self.old_count and i != self.table.head and c < len(put[i]) else None
            pushed = any(sum(v is not None and same(old(i - far), v) for i, v, _ in cells) * 5 >= max(len(cells) * 4, 11)
                         for n in range(1, 21) for far in (n, -n))
            before, new = count(old(i) for i, _, _ in cells), count(v for _, v, _ in cells if v is not None)
            total = sum(new.values())                               # pushed at more than one place: other distances, the same values
            pushed = pushed or sum((new & before).values()) * 5 >= max(total * 4, 11) and len(new) * 2 >= total
            pushed = pushed or self._few_steps(c, len(cells))
            if pushed or whole or before == count(v for _, v, _ in cells):
                moved.add(c)
                for row, (_, _, slot) in zip(here, cells):
                    slot.question('alone')                          # all else in the row is as it was: this is the row, though its number is another one
                    row.sure = row.sure or sum(isinstance(s, str) and s != '' for s in row.cells) * 2 >= sum(v is not None for v in put[row.source])
        if not moved:
            return
        only = lambda i: {c for c, v in enumerate(put[i]) if v is not None and self.now[c] is not None} <= moved
        for row in self.rows:
            if row.source is None and not row.kind and set(self.found[row.y]) <= moved:
                row.kind = 'loose-row'                              # what was pushed below the table is no new row
            row.stays = row.kind == 'emptied-row' and only(row.source)     # it had nothing else than the cell that moved away
        y = max([len(self.found)] + [r.y + r.count for r in self.rows])
        for i in range(max([r.source for r in self.rows if r.source is not None], default=-1) + 1, self.old_count):
            if any(v is not None for v in put[i]) and only(i):      # the same at the end of the list, where nothing stands any more
                self.rows.append(Row(y, i, True))
                self.rows[-1].kind, self.rows[-1].stays, y = 'emptied-row', True, y + 1

    def _few_steps(self, c, changed):
        """Do at most ten deleted or inserted cells explain more than twice as many changed ones? A typed value costs two of them"""
        put, key = self.table.put, lambda v: (type(v), v)           # v: as it was, before "Convert to number"
        known = sorted((r.source, r.y) for r in self.rows if r.source not in (None, self.table.head) and not r.kind)
        last = max((y for _, y in known), default=-1)
        old = [key(self._likely(c, put[i][c] if c < len(put[i]) else None)) for i, _ in known]
        now = [key(self._as_it_was(c, self.found[y].get(c))) for _, y in known]
        below = [key(self._as_it_was(c, self.found[r.y].get(c))) for r in self.rows if last < r.y < len(self.found)]          # what was pushed out of the list

        def cut(cells):                                             # without the empty ones at the end
            return cells[:max([n + 1 for n, (_, v) in enumerate(cells) if v is not None], default=0)]
        below = cut(below)
        return any(steps(cut(old), cut(now + more), min((changed + len(more) - 1) // 2, 10)) is not None for more in ([[], below] if below else [[]]))

    def _columns(self, wide, by_hand):
        """Columns that the CSV does not have. An empty one is no question. A filled one is: every line would get one more field"""
        table, self.extra = self.table, {}
        head = next((r.y for r in self.rows if table.titles and r.source == table.head), -1)
        for x, cells in sorted(self.added.items()):
            inside = any(self.found[y] for y in cells if y < len(self.found))       # something stands beside a row of the list
            beside = x < wide or all(k in self.added for k in range(wide, x))
            self.extra[x] = shown(cells.get(head), self.shift), len(cells), inside and beside
            facts = NewColumn([cell for y, cell in cells.items() if y != head])
            for row in self.rows:
                if row.y in cells:
                    row.more[x] = slot = self._slot(cells[row.y], facts, None, row.y == head)
                    slot.old_result(by_hand)

    def _other_sheets(self, book):
        if len(book.sheets) > 1:
            self.notes.append(('other-sheets', len(book.sheets) - 1))
        copies = {int(n[1]) for n in book.names if n[1] and n[1].isdigit() and _mark.match(n[0])}
        plain = lambda rows: {(y, x): value_of(c) for y, r in rows.items() for x, c in r.items()}
        for name, part in filter(None, [book.tabs[n] for n in sorted(copies) if n < len(book.tabs)]):
            if part != self.places.part and plain(book.sheet(part).rows) != plain(self.sheet.rows):
                self.warnings.append(('copy-differs', name))        # the person may have worked in the copy

    def result(self, answers='suggested', order='old', rest='wait'):
        """answers: None, 'suggested', or [[kind, column, row, answer]]. column counts from 1, or None. row is the row in the
        workbook, or None for all rows. An answer is keep, new, form, empty, out, in, top or {"text": "..."}.
        order: 'old': sorting and moving in Excel does not touch the file, or 'new': the rows as they stand in the sheet.
        rest: while a question is open, 'wait': there is no CSV, or 'stay': the CSV has everything that is clear. A row with an
        open question is then as it was, as a whole, and a new row with one is not there yet: half a row is a wrong row.
        And no old row is removed while a new one waits: perhaps it is the same row, typed over"""
        return Result(self, answers, order, rest)


# ================================================================ 10. the new CSV, its check, and the list of changes

# origins: old column, or -1 - column now for a new one. disk: a row that was added in Excel and written before: its row on the disk
Line = collections.namedtuple('Line', 'fields texts source y origins disk', defaults=(None,))


def named_cells(line, names):
    """-> {column: text}. Columns count from 1. An empty text and none are the same for a person, so empty ones are left out"""
    fields = zip(line.origins, line.texts) if line.origins else enumerate(line.texts)
    cells = sorted(((c, text) for c, text in fields if c is not None and text), key=lambda cell: (cell[0] < 0, abs(cell[0])))
    return {names[c] if c < 0 else str(c + 1): text for c, text in cells}


def _as_key(cells):
    return tuple(sorted(cells.items()))


class Result:
    """csv is None while a question has no answer, except with rest='stay'. waiting: what must wait for an open question: changed cells
    and new rows as in changed and added, and removed rows as in removed. Those three name only what is in the CSV"""

    def __init__(self, review, answers, order='old', rest='wait'):
        self.review, self.table, self.suggested, self.order = review, review.table, answers == 'suggested', order
        self.given = {(a[0], a[1], a[2]): a[3] for a in answers} if isinstance(answers, list) else {}
        self.open, self.asked = 0, collections.OrderedDict()        # asked: (kind, column) -> items
        self.changed, self.added, self.removed, self.waiting = [], [], [], []
        self.free, self.aside, self.emptied = set(), set(), set()   # for the check: fields with a text from an answer, rows that are left out or wait, emptied rows
        self.csv, self.warnings, self.notes, lines = None, list(review.warnings), list(review.notes), self._lines()
        places = self._places(lines)
        lines = [l._replace(disk=place[2]) if place and place[1] else l for l, place in zip(lines, places)]
        now = [place for place in places if place is not None and place[0] < review.old_count]
        self.moved = len(now) - len(_longest_rise(now))
        self.moved_by = self._sorted_by(lines) if self.moved else None
        if order == 'old':
            lines = self._in_old_order(lines, places)
        ends = [self.table.ends[l.source] if l.source is not None else '' for l in lines]
        ends = [e or review.line_end for e in ends]
        if ends and not (self.table.ends and self.table.ends[-1]) and lines[-1].fields != ['']:
            ends[-1] = ''                                           # the old file had no line end at its end. An empty line
                                                                    # needs one, or it is no line
        self.lines = list(zip(lines, ends))
        self._reasons(lines)
        if not self.open or rest == 'stay':
            text = self.table.prefix + ''.join(self.table.separator.join(l.fields) + e for l, e in self.lines)
            self.csv = self.table.letters.mark + encode(text, self.table.letters.name)
            self._check()

    def _places(self, lines):
        """For every row its place in the file, or None when the file does not have it yet. An old row: its number. A row that was added in Excel and
        written before is known by its contents (10.8): behind the old row below which it stands on the disk. Of equal rows first those that stand below
        the same old row as there, then the others in their order"""
        known, above, names = collections.defaultdict(list), -1, self.review.names_of_new_columns()
        for n, (source, cells, *_) in enumerate(self.review.on_disk or ()):
            above = source - 1 if source is not None else above
            if source is None:
                known[_as_key(cells)].append((above, 1, n))
        keys = [_as_key(named_cells(l, names)) if known and l.source is None else None for l in lines]
        places, above = [(l.source, 0, 0) if l.source is not None else None for l in lines], -1
        for n, line in enumerate(lines):
            above = above if line.source is None else line.source
            same = [place for place in known.get(keys[n], ()) if place[0] == above]
            if same:
                places[n] = same[0]
                known[keys[n]].remove(same[0])
        return [place or known.get(key) and known[key].pop(0) or None for place, key in zip(places, keys)]

    def _in_old_order(self, lines, places):
        """Every row of the file stays where it stands in the file, and a new one goes directly behind the row below which it stands in the sheet. In a
        sheet that was sorted, or in which more than half of the rows moved, this row can be any other one. Then it counts only when both have the same value in the column of the sorting, or when
        the row below the new one still follows it in the file. Else the new row goes to the end. Nothing comes above titles that were sorted away: in the
        file they are on top"""
        review, top, end = self.review, (-1, 0, 0), (self.review.old_count - 1, 2, 0)
        by, count = self.moved_by and self.moved_by['column'] - 1, sum(place is not None and place[0] < review.old_count for place in places)
        is_sorted = by is not None or self.moved * 2 > count
        value = lambda line: next((_rank_of_text(text) for text, c in zip(line.texts, line.origins) if c == by and text), None)
        file = sorted(place for place in places if place)
        follows = dict(zip([top] + file, file))
        below, behind = [None] * len(lines), collections.defaultdict(list)
        for n in range(len(lines) - 1, 0, -1):
            below[n - 1] = places[n] or below[n]
        at, above = top, None                                       # the place of the last row of the file, or the end; the row above
        for line, place, next_one in zip(lines, places, below):
            if place:
                at = place
            elif at == top and review.head == 'moved' or is_sorted and follows.get(at, end) != next_one and not (
                    by is not None and above and value(line) and value(line) == value(above)):
                at = end
            behind[at].append(line)
            above = line
        lines = [line for place in sorted(behind) for line in behind[place]]
        added, last, entries = [], None, {row['row'] + n: row for row in self.added for n in range(row.get('count', 1))}
        for line in lines:                                          # the list names them as they stand in the file. Empty rows that stand together are one entry
            if line.source is not None:
                last = None
                continue
            entry = entries[line.y + 1]
            if last and last[0] is entry and last[1] + added[-1].get('count', 1) == line.y + 1:
                added[-1]['count'] = added[-1].get('count', 1) + 1
            else:
                added.append(collections.OrderedDict([('row', line.y + 1), ('cells', entry['cells']), ('look', [])]))
                last = entry, line.y + 1
        self.added = added
        return lines

    def _ask(self, kind, column, row, options, old='', now='', old_row=None):
        """-> (answer, text), or ('open', '') when the person has not decided. column: 1, 2, 3 is a column of the CSV, -4 is a new one in place 4 of
        the sheet. They have other numbers, because an answer for the old column 4 must never count for a new one that stands in place 4"""
        answer = None
        for key in ((kind, column, row), (kind, column, None)):
            if key in self.given and answer is None:
                a = self.given[key]
                if not isinstance(a, dict):
                    answer = next((o for o in options if o and o[0] == a), None)
                elif kind not in NOT_A_CELL and self.review.fits(a['text']):
                    answer = 'text', a['text']
        if answer is None and self.suggested:
            answer = options[0]
        self.open += answer is None
        item = collections.OrderedDict([('row', row), ('old row', old_row), ('old', old), ('now', now), (
            'options', [list(o) for o in options if o]), ('suggested', options[0][0] if options[0] else None), ('answer', answer[0] if answer else None), ('text', answer[1] if answer else None)])
        self.asked.setdefault((kind, column), []).append(item)
        return answer or ('open', '')

    def _lines(self):
        review, table = self.review, self.table
        inside = [x for x, (title, count, can) in review.extra.items()
                  if self._ask('column', -1 - x, None, [('out', '')] + [('in', '')] * can, '', '%s (%d)' % (title, count))[0] == 'in']
        self.columns_in = inside
        self.places = sorted([(x, c) for c, x in enumerate(review.now) if x is not None] + [(x, -1 - x) for x in inside])      # of every field of a row, the same in all rows
        rows, gone = [], set(range(review.old_count))               # rows: (row, its line, changed cells, entry of a new row, does it wait)
        for row in self._rows(inside):
            what, waits = 'new', False
            if row.kind:
                answers = {'blank-row': ['out', 'empty'], 'emptied-row': ['keep', 'out', 'empty'] if row.stays else ['out', 'empty'] + ['keep'] * row.sure,
                           'shifted-row': ['keep', 'new']}.get(row.kind, ['out', 'new'])
                text = table.separator.join([s.now if isinstance(s, Slot) else text_of(s or '') for s in row.cells] + [row.more[x].now for x in inside if x in row.more])
                before = table.separator.join(table.text[row.source]) if row.source is not None else ''
                what = self._ask(row.kind, None, row.y + 1, [(a, '') for a in answers], before, '' if row.kind == 'blank-row' else text,
                                 None if row.source is None else row.source + 1)[0]
                if row.count > 1:
                    self.asked[(row.kind, None)][-1]['count'] = row.count
                if what == 'open':                                  # an old row stays, a new one is not there yet
                    what, waits = ('out', True) if row.source is None else ('keep', False)
                if what == 'keep':
                    self.aside.add(row.y)                           # what stands in the sheet does not count
            if what == 'out':
                self.aside.add(row.y)
                rows.append((row, None, [], None, waits))
            else:
                gone.discard(row.source)
                self.emptied |= {row.source} if what == 'empty' and row.source is not None else set()
                rows.append((row,) + self._line(row, inside, what))
        # A row that waits and is new, or perhaps another one than we think: nobody can say which of the removed rows it is. Then
        # only rows are written that are surely the old ones, with something in them that is still the same, and with their old name: a row
        # that got the name of another one may stand for that one, and the other one would be missing. All others wait together
        same_name = lambda row: review.name is None or row.source == table.head or review.name < len(row.cells) and isinstance(row.cells[review.name], str)
        known = lambda row: row.source is not None and row.sure and any(isinstance(s, str) and text_of(s) for s in row.cells) and same_name(row)
        together = any(waits and not known(row) for row, _, _, _, waits in rows) and bool(
            gone or any(changed and not known(row) for row, _, changed, _, _ in rows))
        lines = []
        for row, line, changed, entry, waits in rows:
            if line is None:
                continue                                            # left out. If it was an old row, it is still in `gone`
            if waits or together and not known(row):
                self.aside.add(row.y)
                self.waiting += changed + ([entry] if entry else [])
                if row.source is not None:                          # as it was, as a whole: what stands in a new column waits too
                    self.waiting += [collections.OrderedDict([
                        ('row', row.y + 1), ('old row', row.source + 1), ('column', -origin), ('old', ''), ('new', text), ('how', 'new'), ('look', [])])
                        for origin, text in zip(line.origins, line.texts) if origin is not None and origin < 0 and text]
                    lines.append(self._old_line(row.source, inside))
            else:
                self.changed += changed
                self.added += [entry] if entry else []
                lines += [line._replace(y=line.y + n) for n in range(row.count)]
        if together:
            self.waiting += [{'old row': i + 1, 'cells': table.text[i]} for i in sorted(gone)]
            lines, gone = self._put_back(lines, sorted(gone), inside), set()
        if review.head != 'fine' and not (review.head == 'moved' and self.order == 'old') and self._ask('head', None, None, [('top', ''), ('new', '')], '', review.head, table.head + 1)[0] in ('top', 'open'):
            old = next((l for l in lines if l.source == table.head), None)
            if old:
                lines.remove(old)
            else:
                old = self._old_line(table.head, inside)
                gone.discard(table.head)
            lines.insert(next((n for n, l in enumerate(lines) if any(l.texts)), len(lines)), old)
        self.removed = [{'old row': i + 1, 'cells': table.text[i]} for i in sorted(gone)]
        return lines + [self._old_line(i, inside) for i in range(review.old_count, len(table.raw))]

    def _rows(self, inside):
        """The rows, now that it is decided which new columns go in. A row that has something only in new columns is an empty row while
        they stay out, and below all others it is none. When one of them goes in, nothing of it may be lost without a word"""
        out = []
        for row in self.review.rows:
            row = row.with_columns([self.review.added[x][row.y] for x in inside if x in row.more])
            if row.kind == 'blank-row':
                if row.y >= len(self.review.found):
                    continue
                if out and out[-1].kind == 'blank-row' and out[-1].y + out[-1].count == row.y:
                    out[-1].count += row.count
                    continue
            out.append(row)
        return out

    def _old_line(self, source, inside):
        """An old row as it was. Only its columns can be others"""
        return self._line(Row(-1, source, True), inside, 'keep')[0]

    def _put_back(self, lines, gone, inside):
        """Removed rows that wait: each one stands behind the nearest old row before it"""
        there, behind, missing, last = {l.source for l in lines}, collections.defaultdict(list), set(gone), -1
        for i in range(self.review.old_count):
            if i in missing:
                behind[last].append(self._old_line(i, inside))
            elif i in there:
                last = i
        out = list(behind[-1])
        for line in lines:
            out.append(line)
            out += behind.pop(line.source, []) if line.source is not None else []
        return out

    def _line(self, row, inside, what):
        """what: new (as it stands in the workbook), empty (all fields empty) or keep (the old fields).
        -> (line, changed cells, entry for a new row or None, does it wait for an answer)"""
        review, table, now = self.review, self.table, self.review.now
        old_raw = table.raw[row.source] if row.source is not None else []
        fields, changed, open_before = [], [], self.open            # fields: (column now, field, origin)
        for c, slot in enumerate(row.cells if what != 'keep' else ()):
            if slot is None:
                continue
            if not isinstance(slot, Slot):
                fields.append((now[c], slot, c))
                continue
            how, text = 'new', slot.text
            if what == 'empty':
                text = ''
            elif slot.ask:
                how, text = self._ask(slot.ask.kind, c + 1, row.y + 1, options_of(slot.ask, slot.old, row.sure), slot.old, slot.now,
                                      None if row.source is None else row.source + 1)
            if how != 'new' or slot.shaped:
                self.free.add((row.y, c))                           # the text comes from the person or from us, not from the cell
            if slot.old is not None and cell_text(text) == cell_text(slot.old):
                fields.append((now[c], old_raw[c] if c < len(old_raw) else review.raw_of('', c), c))
                continue
            fields.append((now[c], review.raw_of(text, c, slot.old), c))
            if row.source is not None and what != 'empty' and how != 'open':
                changed.append(collections.OrderedDict([
                    ('row', row.y + 1), ('old row', row.source + 1), ('column', c + 1), ('old', slot.old), ('new', text_of(fields[-1][1])),
                    ('how', 'formula' if slot.formula and how == 'new' else how), ('look', [])]))
        if what == 'new' and row.source is not None and row.source > table.head and not inside and any(
                text_of(f) for c, f in enumerate(old_raw) if c >= review.usual_width and now[c] is not None) and not any(
                c >= review.usual_width for c in review.found[row.y]) and not any(text_of(f) for _, f, c in fields if c >= review.usual_width):
            fields = [f for f in fields if f[2] < review.usual_width]                   # it had more fields than the others, and now nothing stands there: they go
        more = {}
        for x in inside:                                            # the same questions for the fields that the CSV does not have
            slot = row.more.get(x)
            if slot is not None:
                more[x] = ('new', slot.text) if not slot.ask else self._ask(
                    slot.ask.kind, -1 - x, row.y + 1, options_of(slot.ask, None, False), None, slot.now, None if row.source is None else row.source + 1)
        waits = self.open > open_before
        if what == 'keep':
            fields = [(now[c], field, c) for c, field in enumerate(old_raw) if now[c] is not None]
            self.free |= {(row.y, c) for _, _, c in fields}
        fields.sort(key=lambda f: f[0])
        while row.source is not None and fields and (fields[-1][2] >= len(old_raw) or old_raw == [''] and table.width > 1) and not text_of(fields[-1][1]):
            fields.pop()                                            # an old row gets a field behind its end only when something stands there. An empty line has none at all
        self.free |= {(row.y, -1 - x) for x, (how, _) in more.items() if how != 'new'}
        # Every field stands in its place, below its own title. The row ends with its last field, and with the new columns that follow
        # it directly: a short row stays short. What is missing before the end is an empty field
        have, end = {p: (f, c) for p, f, c in fields}, max([f[0] for f in fields] + [x for x, (_, text) in more.items() if text != ''], default=-1)
        for p, c in self.places if end >= 0 else ():
            if p > end:
                if c >= 0:
                    break
                end = p
        fields = [(p,) + have[p] if p in have else (p, review.raw_of('' if c >= 0 else more.get(p, ('', ''))[1], c if c >= 0 else None), c)
                  for p, c in self.places if p <= end]
        raw = [r for _, r, _ in fields]
        if raw in ([], ['']):                                       # one empty field alone would look like no row at all. No field:
            raw = [''] if old_raw == [''] else ['""']               # the row had only the column that was deleted
        texts, entry = [text_of(r) for r in raw], None
        if row.source is None:
            entry = collections.OrderedDict([('row', row.y + 1), ('cells', texts), ('look', [])] + [('count', row.count)] * (row.count > 1))
        return Line(raw, texts, row.source, row.y if row.y >= 0 else None, [o for _, _, o in fields]), changed, entry, waits

    def _reasons(self, lines):
        """What deserves a second look, in words that need no decision. Nothing here changes what is written"""
        table, review, sheet = self.table, self.review, self.review.sheet
        key = key_column(table.put[table.head + 1:review.old_count])
        names = collections.Counter(t for l in lines for t, origin in zip(l.texts, l.origins) if origin == key) if key is not None else {}

        def strange(text, c):
            """A clear text, but no other one here is like that"""
            facts, out = review.facts[c], []
            if facts.usual and _code_length.match(text) and len(text) != facts.usual or facts.short and _barcode.match(text):
                out.append(['length'])
            if facts.far_year(text):
                out.append(['year'])
            if _edge.match(text) and not facts.edges:
                out.append(['edge'])
            return out
        for change in self.changed:
            old, new, look = change['old'], change['new'], change['look']
            a, b = as_number(old), as_number(new)
            title = table.titles and change['old row'] == table.head + 1
            if title:
                look.append(['title'])
            elif not new:
                look.append(['empty'])
            elif change['column'] == (key or 0) + 1 and names.get(new, 0) > 1:
                look.append(['twice'])
            more = strange(new, change['column'] - 1) if new and not title else []
            if a and b and a[0] and not title and ['length'] not in more:
                if not b[0]:
                    look.append(['zero'])
                elif (a[0] < 0) != (b[0] < 0):
                    look.append(['sign'])
                elif abs(b[0]) >= 10 * abs(a[0]):
                    look.append(['high', int(rounded(abs(b[0] / a[0]), 0))])
                elif abs(a[0]) >= 10 * abs(b[0]):
                    look.append(['low', int(rounded(abs(a[0] / b[0]), 0))])
            if new and _space.sub('', old) == _space.sub('', new):
                look.append(['space'])
                more = [m for m in more if m != ['edge']]
            look += more
            if '\n' in new and '\n' not in old:
                look.append(['break'])
            if change['row'] - 1 in sheet.hidden or review.now[change['column'] - 1] in sheet.hidden_columns:
                look.append(['hidden'])                             # filled down over a filter: also the rows that nobody saw
        full = lambda rows: collections.Counter(tuple(r) for r in rows if any(r))
        once = key is None and max(full(table.text[table.head + 1:review.old_count]).values(), default=0) == 1    # no two rows were equal
        rows = full(l.texts for l in lines) if once else {}
        fresh = {l.y + 1: [(t, o) for t, o in zip(l.texts, l.origins) if t and o is not None and o >= 0] for l in lines if l.source is None and l.y is not None}
        for row in self.added:
            row['look'] += [['twice']] * (once and rows[tuple(row['cells'])] > 1)
            for text, c in fresh.get(row['row'], ()):
                row['look'] += [m for m in [['twice']] * (c == key and names[text] > 1) + strange(text, c) if m not in row['look']]
        total = review.old_count - table.head - 1
        gone = len(self.removed)
        if gone >= 3 and gone * 2 > total or gone >= 10 and gone * 5 > total:
            self.warnings.append(('many-removed', len(self.removed), total))
        rows = len({c['old row'] for c in self.changed})
        if rows >= 10 and rows * 2 > total and len({c['column'] for c in self.changed}) * 2 > table.width:
            self.warnings.append(('most-changed', rows, total))     # perhaps another list was pasted over this one
        if self.moved and self.order == 'old':                      # the rows stand in another order, and some had a double: which one was it?
            value = lambda i: tuple((c, type(v), v) for c, v in enumerate(table.put[i]) if v is not None and review.now[c] is not None)
            equal = collections.Counter(value(i) for i in range(table.head + 1, review.old_count))
            mine = {row['old row'] - 1 for row in self.changed + self.removed}
            twins = sum(i > table.head and value(i) != () and equal[value(i)] > 1 for i in mine)
            if twins:
                self.warnings.append(('equal-rows', twins))
        # things that some programs cannot read, when the file did not have them before
        fields = [f for l in lines for f in l.fields]
        old = [f for row in table.raw for f in row]
        if any(f[:1] == '"' for f in fields) and not any(f[:1] == '"' for f in old):
            self.notes.append(('first-quotes', sum(f[:1] == '"' for f in fields)))
        if any('\n' in f for f in fields) and not any('\n' in f for f in old):
            self.notes.append(('first-breaks', sum('\n' in f for f in fields)))
        if table.letters.name == 'utf-8' and not table.letters.mark and table.data.isascii() and not all(f.isascii() for f in fields):
            self.notes.append(('first-letters', sum(not f.isascii() for f in fields)))

    def _sorted_by(self, lines):
        """The column by which the rows are in order now and were not before. For the words only"""
        by = _sorted_by([[_rank_of_text(t) for t in row] for row in self.table.text],
                        [l.source for l in lines if l.source is not None and self.table.head < l.source < self.review.old_count])
        return collections.OrderedDict([('column', by[0] + 1), ('down', by[1])]) if by else None

    def _check(self):
        """Nothing of the workbook may be missing. And the new CSV is read again: every cell must say what we meant, and what the
        workbook holds"""
        table, review = self.table, self.review
        known = {x: c for c, x in enumerate(review.now) if x is not None}
        # counted here once more, and not taken from the lines: the first field of every line belongs to the first of these columns, and so on
        order = [known.get(x, -1 - x) for x in sorted(list(known) + list(self.columns_in))]
        written = {l.y: set(order[:len(l.fields)]) for l, _ in self.lines if l.y is not None}
        for y, cells in review.sheet.rows.items():
            mine = {known.get(x, -1 - x) for x, cell in cells.items() if (x in known or x in self.columns_in) and value_of(cell) not in (None, '')}
            if y not in self.aside and any((y, origin) not in self.free for origin in mine - written.get(y, set())):
                raise Refused('check-failed', detail='row %d of the sheet has something that is not in the new file' % (y + 1))
        if sorted([l.source for l, _ in self.lines if l.source is not None] + [r['old row'] - 1 for r in self.removed]) != list(range(len(table.raw))):
            raise Refused('check-failed', detail='an old row is missing, or there twice')
        self._check_list(order)
        if self.csv == table.data:
            return
        text = decode(self.csv[len(table.letters.mark):], table.letters.name)[len(table.prefix):]
        again = [[text_of(f) for f in fields] for fields, _ in read_rows(text, table.separator)]
        if again != [list(l.texts) for l, _ in self.lines]:
            raise Refused('check-failed', detail='it does not read as it was meant')
        for (line, _), texts in zip(self.lines, again):
            if line.y is None:
                continue
            for text, origin in zip(texts, order):
                if (line.y, origin) in self.free:
                    continue
                cell = review.sheet.rows.get(line.y, {}).get(review.now[origin] if origin >= 0 else -1 - origin)
                if cell is None:
                    good = text == ''
                elif cell.kind == 'n' and _float.match(text):
                    good = '%.15g' % float(text) == '%.15g' % cell.value
                elif cell.kind == 's':
                    good = cell_text(text) == cell_text(cell.value) or origin >= 0 and table.forms[origin].number and (
                        as_number(text) and as_number(cell.value) and as_number(text)[0] == as_number(cell.value)[0])
                elif cell.kind == 'b':
                    good = text.lower() == ('true' if cell.value else 'false')
                elif cell.kind == 'e':
                    good = False                                    # never without an answer
                else:                                               # a day: counted again, the other way round
                    good = cell.look == 'date' and _iso.match(text) and (cell.value[:10] == text if cell.kind == 'd' else (
                        datetime.date.fromisoformat(text) - datetime.date(1899, 12, 30)).days == cell.value + review.shift)
                if not good:
                    raise Refused('check-failed', detail='row %d, %r' % (line.y + 1, text))

    def _check_list(self, order):
        """What is another one in the new file is in the list of changes, and what is in the list is another one in the new file. order: the
        column of the first field in every line, of the second, and so on"""
        table, now = self.table, self.review.now
        listed = {(e['old row'] - 1, e['column'] - 1): e['new'] for e in self.changed}
        added = [cells for e in self.added for cells in [e['cells']] * e.get('count', 1)]
        if len(listed) != len(self.changed) or added != [l.texts for l, _ in self.lines if l.source is None]:
            raise Refused('check-failed', detail='the list of changes has other rows than the new file')
        if self.order == 'old' and [l.source for l, _ in self.lines if l.source is not None] != sorted(l.source for l, _ in self.lines if l.source is not None):
            raise Refused('check-failed', detail='the old rows do not stand in their order')
        if any(len(line.fields) > max(1, len(order)) for line, _ in self.lines):
            raise Refused('check-failed', detail='a row has more fields than there are columns')
        for line, _ in self.lines:
            if line.source is None:
                continue
            raw, text = table.raw[line.source], table.text[line.source]
            if line.source in self.emptied and line.y is not None and not any(t for t, c in zip(line.texts, order) if c >= 0):
                continue                                            # named as a row that was emptied
            if raw == [''] and table.width > 1:                     # an empty line has no field at all
                if line.fields == ['']:
                    continue
                raw, text = [], []
            elif line.fields == ['""'] and all(now[c] is None for c in range(len(raw))):
                continue                                            # the row had only columns that were deleted
            there = {c: (f, t) for c, f, t in zip(order, line.fields, line.texts)}
            last, gone = order[len(line.fields) - 1] if order else -1, [c for c in range(len(raw)) if c not in there and now[c] is not None]
            if last >= len(raw) and not line.texts[-1] or gone and not any(text[c] for c in gone):
                raise Refused('check-failed', detail='row %d of the old file has more or fewer empty fields at its end' % (line.source + 1))
            for c in range(max([len(raw)] + [c + 1 for c in there])):
                if c < len(now) and now[c] is None:
                    continue                                        # a column that was deleted is named as a column
                old, new = (raw[c], text[c]) if c < len(raw) else ('', ''), there.get(c, ('', ''))
                other = old[0] != new[0] and c in there and c < len(raw) and line.fields != ['""']              # one empty field alone gets its quotes
                if old[1] != new[1] and listed.pop((line.source, c), None) != new[1] or old[1] == new[1] and other:
                    raise Refused('check-failed', detail='row %d, column %d of the old file: not as the list of changes says' % (line.source + 1, c + 1))
        if listed:
            raise Refused('check-failed', detail='the list of changes names a cell that is not another one')
        if not (self.changed or self.added or self.removed or self.moved or self.columns_in or self.emptied) and None not in now and list(now) == sorted(now) and self.csv != table.data:
            raise Refused('check-failed', detail='the new file is another one, and the list of changes is empty')

    def questions(self):
        out = []
        for (kind, column), items in sorted(self.asked.items(), key=lambda q: (KINDS.index(q[0][0]), (q[0][1] or 0) < 0, abs(q[0][1] or 0))):
            out.append(collections.OrderedDict([('kind', kind), ('column', column), ('items', items)]))
        return out

    def report(self):
        """All facts of the change list, without a word of English. Columns and rows count from 1"""
        return collections.OrderedDict([
            ('result', 'waits' if self.csv is None else 'same' if self.csv == self.table.data else 'changed'),
            ('sha256', hashlib.sha256(self.csv).hexdigest() if self.csv is not None else None),
            ('open', self.open), ('changed', self.changed), ('added', self.added), ('removed', self.removed), ('waiting', self.waiting), ('moved', self.moved), ('moved by', self.moved_by), ('order', self.order),
            ('columns added', [x + 1 for x in self.columns_in]), ('questions', self.questions()),
            ('warnings', [list(w) for w in self.warnings]), ('notes', [list(n) for n in self.notes])])


Answered = collections.namedtuple('Answered', 'kind column who answer text')


def _who(review, kind, column, item):
    """What a question is about, in words that are still true after the next save, when rows and new columns stand elsewhere -> (column, who).
    A new column is known by its title"""
    at = column
    if column is not None and column < 0:
        column = review.extra[-1 - column][0]
    if kind in ('head', 'column'):
        return column, [item['now'] if kind == 'head' else column]
    if item['old row'] is not None:
        return column, [item['old row'], item['now']]
    y = item['row'] - 1                                             # a new row: everything that stands in it, formulas as formulas
    cells = dict(review.found[y] if y < len(review.found) else {}, **{review.table.width + x: cells[y] for x, cells in review.added.items() if y in cells})
    asked = None if at is None else at - 1 if at > 0 else review.table.width - 1 - at
    text = lambda c, cell: shown(cell, review.shift) if cell.formula is None else '=' + cell.formula + ('\0' + item['now'] if c == asked else '')
    return column, [[c, text(c, cell)] for c, cell in sorted(cells.items())]            # but the cell of the question with its result: another one is another question


def remember(result):
    """The answers, to be used again after the next save in Excel"""
    return [Answered(q['kind'], *_who(result.review, q['kind'], q['column'], i), i['answer'], i['text'])
            for q in result.questions() for i in q['items'] if i['answer'] is not None]


def answers_again(review, memory, order='old'):
    """-> the answers that still count, for result(). An answer counts only for the same question about the same content, and only when
    it would write the same text as before. Everything else is asked again"""
    known = collections.defaultdict(set)
    for kind, column, who, answer, text in memory:
        known[kind, column, repr(who)].add((answer, text))
    names, answers = collections.Counter(title for title, _, _ in review.extra.values()), []
    while True:                                                     # a column that goes in brings new questions
        more = []
        for q in review.result(answers, order).questions():
            for i in q['items']:
                column, who = _who(review, q['kind'], q['column'], i)
                before = known.get((q['kind'], column, repr(who)), ())
                if i['answer'] is None and len(before) == 1 and not names[column] > 1:                  # two new columns with one title: which one was it?
                    (answer, text), = before
                    if answer == 'text' or [answer, text] in i['options']:
                        more.append([q['kind'], q['column'], i['row'], {'text': text} if answer == 'text' else answer])
        if not [m for m in more if m not in answers]:
            return answers
        answers += more


NOT_A_CELL = ('head', 'column', 'shifted-row', 'emptied-row', 'blank-row', 'total-row', 'loose-row')    # questions without an own text as answer


def _longest_rise(numbers):
    """The rows that kept their order: the longest rising part of these numbers, as places in the list. The others are the rows that moved. Of several
    equally long ones the one that ends with the smallest number, then the same for the number before it, and so on"""
    ends, at, before = [], [], []
    for n, number in enumerate(numbers):
        k = bisect.bisect_left(ends, number)
        before.append(at[k - 1] if k else None)
        ends[k:k + 1], at[k:k + 1] = [number], [n]
    out = at[-1:]
    while out and before[out[-1]] is not None:
        out.append(before[out[-1]])
    return out[::-1]
