#!/usr/bin/env python3
"""make_vectors.py: writes the test files in vectors/. Run twice, it gives the same bytes.

    python3 make_vectors.py                          all files
    python3 make_vectors.py --more 200000 5 out.gz   200,000 more random cases with the seed 5, in the form of 10-generated
    python3 make_vectors.py --books folder           every workbook of 7-reader and 8-attacks as an .xlsx file to look into"""
import base64
import gzip
import io
import json
import os
import random
import re
import sys
import zipfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import books as random_books  # noqa: E402
import cases  # noqa: E402
import changes  # noqa: E402
import commit  # noqa: E402
import damage  # noqa: E402
import excel_form as xl  # noqa: E402
import nomangle_core as core  # noqa: E402
import odd_books  # noqa: E402
import second_save  # noqa: E402
import trips  # noqa: E402
import two_doubts  # noqa: E402

OUT = os.environ.get('VECTORS') or os.path.join(HERE, '..', 'vectors')
REAL = os.path.join(OUT, 'real-excel')
READ = re.compile(r'(\[Content_Types\]|xl/workbook|xl/_rels/workbook\.xml|xl/sharedStrings|xl/styles|xl/worksheets/sheet[0-9]+)\.(xml|rels)$')


def read(*path):
    with open(os.path.join(*path), 'rb') as f:
        return f.read()


def data_json(name, data):
    """{"csv": text} when the bytes are the UTF-8 form of the text, else {"csv64": base64}"""
    try:
        text = data.decode('utf-8')
        if '\0' not in text and text[:1] != '\ufeff':
            return {name: text}
    except UnicodeDecodeError:
        pass
    return {name + '64': base64.b64encode(data).decode()}


def line(value):
    return json.dumps(value, ensure_ascii=False, separators=(',', ':'))


def write(name, proves, items, key='cases', **head):
    """One case per line, so that a change of a rule is easy to see in git"""
    head = dict([('proves', proves), ('rules', core.RULES)], **head)
    text = '{' + ',\n '.join('%s: %s' % (json.dumps(k), json.dumps(v, ensure_ascii=False)) for k, v in head.items())
    text += ',\n "%s": [\n%s\n]}\n' % (key, ',\n'.join(map(line, items)))
    json.loads(text)
    save(name, text.encode('utf-8'))
    print('%-26s %7d cases %9d bytes' % (name, len(items), os.path.getsize(os.path.join(OUT, name))))


def write_lines(name, items):
    """JSON lines, packed. The first line says what the file is"""
    out = io.BytesIO()
    with gzip.GzipFile('', 'wb', 9, out, 0) as f:                   # no name and no time in the file: the same bytes every time
        for item in items:
            f.write((line(item) + '\n').encode('utf-8'))
    save(name, out.getvalue())
    print('%-26s %7d cases %9d bytes' % (name, len(items) - 1, len(out.getvalue())))


def save(name, data):
    with open(os.path.join(OUT, name), 'wb') as f:
        f.write(data)


def refused(work):
    try:
        return work()
    except core.Refused as e:
        return {'refused': e.code, 'facts': e.facts}


# ---------------------------------------------------------------- 1. bytes and letters

ARABIC = '\u0627\u0644\u0627\u0633\u0645,\u0627\u0644\u0633\u0639\u0631\r\n\u0645\u062b\u0627\u0644 \u0648\u0627\u062d\u062f,5\r\n'


def letters():
    u = 'name,city\r\nExample,Z\u00fcrich\r\n'
    entry = [
        ('plain ASCII is UTF-8', b'a,b\r\n1,2\r\n', None), ('UTF-8', u.encode(), None), ('UTF-8 with a mark', b'\xef\xbb\xbf' + u.encode(), None),
        ('UTF-16 with a mark', b'\xff\xfe' + u.encode('utf-16-le'), None), ('UTF-16, the other order', b'\xfe\xff' + u.encode('utf-16-be'), None),
        ('UTF-16 without a mark', u.encode('utf-16-le'), None), ('Arabic in UTF-8', ARABIC.encode(), None), ('Arabic in windows-1256', ARABIC.encode('cp1256'), None),
        ('Arabic in windows-1256, on a Western Windows', ARABIC.encode('cp1256'), 'windows-1252'), ('Western letters', u.encode('cp1252'), None),
        ('Western letters on an Arabic Windows', u.encode('cp1252'), 'windows-1256'), ('Polish letters on a Polish Windows', 'name\r\n\u0141\u00f3d\u017a\r\n'.encode('cp1250'), 'windows-1250'),
        ('Russian letters on a Russian Windows', '\u0438\u043c\u044f\r\n\u041f\u0440\u0438\u043c\u0435\u0440\r\n'.encode('cp1251'), 'windows-1251'),
        ('Greek letters on a Greek Windows', '\u03cc\u03bd\u03bf\u03bc\u03b1\r\n'.encode('cp1253'), 'windows-1253'),
        ('an unused byte comes back', b'a\r\nx\x81y\r\n', None), ('an unused byte that has no letter at all', b'a\r\nx\xaay\r\n', 'windows-1253'),
        ('UTF-8 with one Western line', ('a,b\r\n' + '\u00fc\u00f6\u00e4,1\r\n' * 5).encode() + 'M\u00fcller,2\r\n'.encode('cp1252'), None),
        ('UTF-8 mark, but not UTF-8', b'\xef\xbb\xbfa\r\n\xfcx\r\n', None), ('UTF-8 cut in a letter', 'a\r\n\u0645\u062b\u0627\u0644'.encode()[:-1], None),
        ('a letter written too long', b'a\r\n\xc0\xafx\r\n', None), ('half of a pair in UTF-16', b'\xff\xfea\x00\x00\xd8b\x00', None),
        ('UTF-16 with an odd number of bytes', b'\xff\xfea\x00b', None), ('a zero byte', b'a,b\r\n1,\x002\r\n', None), ('only a mark', b'\xef\xbb\xbf', None),
        ('nothing', b'', None), ('a workbook with the name .csv', b'PK\x03\x04rest', None), ('an old workbook', b'\xd0\xcf\x11\xe0rest', None),
        ('a PDF', b'%PDF-1.7\n', None), ('a web page', b'\n <!DOCTYPE html><html>', None), ('a table for Excel as a web page', b'<table><tr><td>1</td></tr></table>', None),
        ('one Arabic letter alone says nothing', b'a\r\n\xe3 5\r\n', None), ('Euro and quotes', 'price\r\n\u20ac 5 \u201cx\u201d\r\n'.encode('cp1252'), None)]
    out = []
    for name, data, system in entry:
        def work():
            t = core.Table(data, system=system)
            text = core.decode(data[len(t.letters.mark):], t.letters.name)
            return {'letters': t.letters.name, 'mark': t.letters.mark.hex(), 'how': t.letters.how, 'text': text}
        out.append(dict({'name': name, 'bytes': base64.b64encode(data).decode(), 'system': system}, **refused(work)))
    tables = {name: core._windows(name)[0] for name in core.WINDOWS}
    write('1-letters.json', 'Which letters a file has, and that they come back byte for byte. "tables" holds the 256 letters of every old '
          'alphabet (null: the byte is an error), "missing" what each alphabet cannot write.', out, tables=tables,
          missing=[[name, c] for name, c in (('windows-1252', '\u0645'), ('windows-1256', '\u06cc'), ('windows-1251', '\u00fc'), ('windows-1252', '\u0000')) if c not in core._windows(name)[1]])


# ---------------------------------------------------------------- 2. texts to fields

FIELDS = [
    ('three fields', 'a,b,c\r\n1,2,3\r\n'), ('line ends LF', 'a,b\n1,2\n'), ('line ends CR', 'a,b\r1,2\r'), ('mixed line ends', 'a,b\r\n1,2\n3,4\r5,6\r\n'),
    ('no line end at the end', 'a,b\r\n1,2'), ('an empty first line', '\r\na,b\r\n1,2\r\n'), ('empty lines in the middle and at the end', 'a,b\r\n\r\n1,2\r\n\r\n\r\n'),
    ('only an empty line', '\r\n'), ('only separators', ',,\r\n,,\r\n'), ('a separator at the very end', 'a,b\r\n1,'), ('one column', 'name\r\nExample\r\nTest\r\n'),
    ('one column with empty fields', 'name\r\n""\r\nTest\r\n'), ('different numbers of fields', 'a,b,c\r\n1\r\n1,2,3,4\r\n1,2\r\n'),
    ('quotes', '"a","b"\r\n"1","2"\r\n'), ('quotes in a field', 'a,b\r\n"say ""yes""",2\r\n'), ('a separator in quotes', 'a,b\r\n"1,5",2\r\n'),
    ('a line break in quotes', 'a,b\r\n"x\r\ny",2\r\n"x\ny",3\r\n'), ('quotes in the middle of a field', 'a,b\r\n5" pipe,2\r\n'),
    ('something after the closing quote', 'a,b\r\n"x"y,2\r\n"x" ,3\r\n'), ('quotes that look closed', 'a,b\r\n"x"y"z",2\r\n'), ('a quote that is never closed', 'a,b\r\n1,2\r\n"x,2\r\n'), ('two quotes at the end close nothing', 'a,b\r\n1,2\r\n3,"5 inch""\r\n'),
    ('only quotes', '"","",""\r\n'), ('three quotes', '""",1\r\n",2\r\n'), ('four quotes', 'a\r\n""""\r\n'), ('spaces before the quotes', 'a,b\r\n "x,y",2\r\n'),
    ('semicolons', 'a;b\r\n1,5;2\r\n'), ('tabs', 'a\tb\r\n1,5\t2;3\r\n'), ('bars', 'a|b\r\n1,5|2\r\n'),
    ('decimal commas and semicolons', '12,50;13,20\r\n1,10;5,00\r\n'), ('commas in every line, but uneven', 'a;b\r\nx, y;1\r\nx;2\r\n'),
    ('decimal commas, and most rows end before the note', 'sku;name;price;note\r\n0104;Tea;1204,50\r\n0105;Salt;1001,20;new\r\n0106;Soap;3300,75\r\n0107;Lamp;12000,00;old\r\n0108;Desk;2250,00;new\r\n0109;Chair;1150,00\r\n0110;Bed;4150,00;new\r\n'),
    ('commas as the thousands sign, and most rows end before the note', 'sku;name;price;note\r\n0104;Tea;1,204.50\r\n0105;Salt;1,001.20;new\r\n0106;Soap;3,300.75\r\n0107;Lamp;12,000.00;old\r\n'),
    ('commas between digits only, and a bar in one row', '1,2\r\n3,4\r\n5|6,7\r\n'),
    ('commas between digits only, and a semicolon in every row but the first', '1,2\r\n3;4,5\r\n5;6,7\r\n'),
    ('commas as the thousands sign', 'a;b\r\n1,000;2\r\n3,000;4\r\n'), ('as many commas as semicolons', 'a,b;c\r\n1,2;3\r\n'), ('no separator at all', 'a b\r\nc d\r\n'),
    ('quoted decimal commas between tabs, and rows with fewer fields', '"no"\t"price"\t"note"\r\n"1"\t"2,50"\t"x"\r\n"2"\r\n"3"\t"0,99"\r\n"4"\t"12,00"\t"y"\t"z"\r\n'),
    ('the right separator, and one field in twelve has something behind its quotes', 'a,b\r\n' + '1,"x"\r\n' * 11 + '2,"x"y\r\n'),
    ('sep= at the top', 'sep=;\r\na;b\r\n1;2,5\r\n'), ('SEP= in big letters', 'SEP=|\na|b\n'), ('sep= alone', 'sep=,'), ('sep= with an unknown sign', 'sep=x\r\na,b\r\n'),
    ('a quote that is never closed, between semicolons', 'a;b;c\n1;2;3\n4;5;6\n7;"x;y\n8;9;10\n'), ('a quote that is never closed, between tabs', 'a\tb\tc\n1\t2\t3\n4\t5\t6\n7\t"x\ty\n8\t9\t10\n'),
    ('a quote that is never closed, between bars', 'a|b|c\n1|2|3\n4|5|6\n7|"x|y\n8|9|10\n'), ('a quote that is never closed, and only decimal commas', 'Item;Price\nA;1,50\nB;2,50\nC;"x;3,50\n'),
    ('no whole row before the quote that is never closed', 'note;"one\ntwo\n'), ('a quote that is never closed with semicolons, but with commas', 'a,b\n1;"x,2\n3,4\n'),
    ('as many semicolons as commas, and only with commas every quote is closed', 'a;b,c\n1;2,3\n4;"x,5\n6;7,8\n'), ('tabs, and more semicolons than tabs', 'a;b;c\t1\n2;3;4\t5\n'),
    ('sep=, then an open quote', 'sep=;\r\na;"b\r\n'), ('a line separator of Unicode is a letter', 'a,b\r\nx\u2028y,2\r\n'), ('spaces and tabs stay', ' a ,\tb\r\n 1 , 2 \r\n'),
    ('an emoji', 'a,b\r\n\U0001F600,2\r\n'), ('titles only', 'a,b,c'), ('the empty text between quotes at the end', 'a,b\r\n1,""')]


def fields_case(name, text):
    def work():
        t = core.Table(text.encode('utf-8'))
        return {'separator': t.separator, 'prefix': t.prefix, 'head': t.head, 'raw': t.raw, 'texts': t.text if t.text != t.raw else None, 'ends': t.ends}
    out = dict({'name': name, 'csv': text}, **refused(work))
    return {k: v for k, v in out.items() if v is not None}


def fields():
    write('2-fields.json', 'The text of a file becomes rows of raw fields, with their quotes, and line ends. All raw fields, separators and line ends put '
          'together again are the text. "texts" stands there only when a text is not its raw field.', [fields_case(n, t) for n, t in FIELDS])


# ---------------------------------------------------------------- 3. fields to cells

CELLS = [
    ('numbers with two decimals', 'price\r\n12.50\r\n0.99\r\n7.00\r\n'), ('whole numbers', 'n\r\n1\r\n20\r\n-3\r\n0\r\n'), ('zeros in front make the column text', 'code\r\n007\r\n12\r\n'),
    ('more than 15 digits', 'ref\r\n1234567890123456\r\n5\r\n'), ('exactly 15 digits', 'ref\r\n123456789012345\r\n5\r\n'), ('11 digits before the point, no more', 'n\r\n12345678901\r\n'),
    ('12 digits stay text', 'n\r\n123456789012\r\n'), ('a word among numbers', 'price\r\n1.50\r\n2.50\r\n3.50\r\n4.50\r\nfree\r\n'), ('too many words', 'price\r\n1.50\r\nfree\r\nnone\r\n'),
    ('one text with a digit', 'price\r\n1.50\r\n2.50\r\n3.50\r\n4.50\r\n5 pieces\r\n'), ('dates', 'day\r\n2026-12-24\r\n'), ('looks like a date to Excel', 'size\r\n1-2\r\n3/4\r\n'),
    ('looks like a power', 'code\r\n1E5\r\n2E10\r\n'), ('versions', 'version\r\n1.1\r\n1.10\r\n1.9\r\n'), ('decimals of different length', 'n\r\n1.5\r\n2.25\r\n3\r\n'),
    ('one zero more is fine when the length is the same', 'n\r\n1.50\r\n2.25\r\n3\r\n'), ('minus zero is a word', 'n\r\n1\r\n2\r\n3\r\n4\r\n-0\r\n'), ('a plus sign', 'n\r\n+5\r\n6\r\n'),
    ('a space', 'n\r\n 5\r\n6\r\n'), ('no digit before the point', 'n\r\n.5\r\n6\r\n'), ('no digit after the point', 'n\r\n5.\r\n6\r\n'), ('decimal commas', 'n\r\n"1,5"\r\n6\r\n'),
    ('thousands', 'n\r\n"1,500"\r\n6\r\n'), ('Arabic digits', 'n\r\n\u0665\r\n6\r\n'), ('percent', 'n\r\n5%\r\n6%\r\n'), ('TRUE and FALSE', 'ok\r\nTRUE\r\nFALSE\r\n'),
    ('a formula is only text', 'x\r\n=1+1\r\n@home\r\n-a\r\n'), ('an empty column', 'a,b\r\n1,\r\n2,\r\n'), ('no titles, zeros in the first line', '007,5\r\n008,6\r\n'),
    ('no titles, only numbers', '1,5.50\r\n2,6.50\r\n'), ('no titles, a day and a phone', 'Example,2026-01-03,+447700900101\r\nTest,2026-01-04,+447700900102\r\n'),
    ('no titles after an empty line', '\r\n10,Example\r\n20,Test\r\n'), ('years as titles', 'item,2025,2026\r\nExample Pen,1.50,2.50\r\n'), ('one title over a number is enough', 'no,2.50\r\n1,3.50\r\n'),
    ('3, 1.5 and 2.25 in one column', 'n\r\n3\r\n1.5\r\n2.25\r\n'), ('1.50, 2 and 3.25 in one column', 'n\r\n1.50\r\n2\r\n3.25\r\n'), ('empty first line', '\r\na,b\r\n1,x\r\n'), ('Arabic titles', '\u0631\u0642\u0645,\u0627\u0633\u0645\r\n1,\u0645\u062b\u0627\u0644\r\n'),
    ('line break in a field', 'a,b\r\n1,"x\r\ny"\r\n'), ('control characters', 'a\r\nx\x01y\r\n_x0041_\r\n'), ('16 digits after a point', 'n\r\n0.1234567890123456\r\n'),
    ('17 digits', 'n\r\n0.30000000000000004\r\n'), ('small numbers', 'n\r\n0.000001\r\n0.000002\r\n'), ('rows of different length', 'a,b,c\r\n1\r\n1,2,3,4\r\n'),
    ('two columns with one name', 'a,a\r\n1,2\r\n'), ]
LONG = [('253 line breaks fit into a cell', ['a\r\n"', ['\n', 253], '"\r\n']), ('254 do not', ['a\r\n"', ['\n', 254], '"\r\n']), ('32,767 letters fit', ['a\r\n', ['x', 32767], '\r\n']),
        ('32,768 do not', ['a\r\n', ['x', 32768], '\r\n']), ('an emoji counts as two', ['a\r\n', ['\U0001F600', 16384], '\r\n']), ('16,383 emojis fit', ['a\r\n', ['\U0001F600', 16383], '\r\n']),
        ('16,384 columns fit', [[',', 16383], 'a\r\n']), ('16,385 do not', [[',', 16384], 'a\r\n']), ('1,048,576 rows fit', [['a\n', 1048576]]), ('one row more does not', [['a\n', 1048577]])]


def cells():
    out = []
    for name, text in CELLS:
        def work():
            t = core.Table(text.encode('utf-8'))
            forms = [['number', f.decimals] if f.number else ['text', f.why, f.row] for f in t.forms]
            return {'titles': t.titles, 'forms': forms, 'right to left': core.right_to_left(t), 'cells': [[c.row + 1, c.column + 1, c.value, c.form] + [True] * c.bold for c in core.cells_of(t)]}
        out.append(dict({'name': name, 'csv': text}, **refused(work)))
    for name, parts in LONG:
        text = ''.join(p if isinstance(p, str) else p[0] * p[1] for p in parts)
        out.append(dict({'name': name, 'csv parts': parts}, **refused(lambda: {'fits': bool(core.Table(text.encode('utf-8')))})))
    sheet = [[path, core.sheet_name(path)] for path in ('orders.csv', 'orders.2026.csv', 'a[1]:b*c?.csv', "'quoted'.csv", 'History.csv', '.csv', 'x' * 40 + '.csv',
                                                        '\u0637\u0644\u0628\u0627\u062a.csv', '\U0001F600' * 20 + '.csv')]
    notes = []
    for name, text, news in (('a new note', 'no;code\r\n1;007\r\n', {}), ('no titles', '1;5.5\r\n2;6.25\r\n', {}), ('a note from a newer version', 'a\r\n1\r\n', {'rules': core.RULES + 1}),
                             ('the CSV has another fingerprint', 'a\r\n1\r\n', {'sha256': '0' * 64}), ('the forms of the note count, not the rules of today', 'a\r\n1\r\n', {'forms': [[False, 0, 'digits', 2]]})):
        table = core.Table(text.encode())
        book, note = core.workbook_bytes(table), dict(table.note(), **news)
        if 'forms' in news:
            book = core.workbook_bytes(core.Table(text.encode(), note))
        notes.append(dict({'name': name, 'csv': text, 'note': note}, **refused(lambda: {'new': core.Review(book, text.encode(), note).result().csv.decode()})))
    write('3-cells.json', 'titles: false when the first row holds data already. For every column: number or text, and why. For every cell: the exact value (JSON number: number cell, JSON text: text cell), its form, and '
          'true when it is bold (the titles). "csv parts": texts, and [text, how often]. Real files: the cells of your workbook must be the cells of real-excel/N-same.xlsx, which Excel saved. '
          'notes: what must be remembered about a CSV, and which note is refused.', out, sheet_names=sheet, notes=notes)


# ---------------------------------------------------------------- 4. numbers, days, forms

def numbers():
    r = random.Random('numbers')
    texts = ['0', '-0', '-0.0', '5', '-5', '+5', '05', '00', '0.5', '.5', '5.', '-.5', '1.10', '1.1', '12345678901', '123456789012', '99999999999.9999', '99999999999.99999', '0.000000000000001',
             '0.0000000000000001', '0.123456789012345', '1.123456789012345', '1e5', '1E5', '0x10', 'inf', 'nan', '1_000', ' 5', '5 ', '5\n', '\u0665', '\uff15', '1,5', '1 000', '--5', '', '-',
             '1.2.3', '0.30000000000000004', '0.1', '0.10', '1.005', '2.675', '1000000.000000001', '4.35', '9007199254740993']
    texts += ['%.*f' % (d, r.random() * 10 ** r.randrange(12)) for d in range(8) for _ in range(20)]
    values = [0.0, 5.0, -5.0, 0.1 + 0.2, 1.1 * 1.1, 2 / 3, 1e14, 999999999999999.0, 1e15, 1.5e-7, 1e-14, 12.5, 100001.0, 1.005, 2.675, 4.35 * 100, 0.5, -0.004, 1 / 7 * 1000, 12345678901234.25, 12345678901234.75, 1000000000000.125, 1000000000000.375]
    values += [round(r.random() * 10 ** r.randrange(9), r.randrange(6)) * r.choice((1, 1, -1)) for _ in range(120)] + [r.random() * 10 ** r.randrange(9) for _ in range(60)]
    days = [0.0, 0.25, 0.5, 0.520833333333333, 0.999999, 1.0, 59.0, 60.0, 61.0, 18264.0, 46380.0, 46380.5, 46380.520833333333, 46380.52091, 73415.0, 2958465.0, 2958466.0, 46380.999999999]
    forms = ['General', '0', '0.00', '@', '#,##0', '#,##0.00', '0%', '0.00%', '0.00E+00', '##0.0E+0', '# ?/?', 'mm-dd-yy', 'd-mmm-yy', 'h:mm', '[h]:mm:ss', 'yyyy\\-mm\\-dd', '[$-409]d\\-mmm\\-yy;@',
             '"$"#,##0.00', '[$\u20ac-407] #,##0.00', '#,##0.00\\ [$SAR]', '#,##0.00_);[Red]\\(#,##0.00\\)', '_-* #,##0.00_-;\\-* #,##0.00_-;_-* "-"??_-;_-@_-', '00000', '000\\-00\\-0000', '0.00 "days"',
             '#,##0.00,', '0.0,,"M"', '"TRUE";"TRUE";"FALSE"', '[>100]0;0.0', ';;;', '"x"@', 'General" kg"', '0.0##', '#', '?0.0', '[Red]0.0', '\u062f.\u0625. #,##0.00', '0.00\\ "\ufdfc"', '[$-ar-SA]0', 'b2yyyy', '[$-1170000]B2dd/mm/yyyy;@', '[$-,1]yyyy/mm/dd']
    out = {
        'as_number: text -> [value, decimals] or null': [[t, core.as_number(t)] for t in dict.fromkeys(texts)],
        'number_text: value, decimals -> text': [[v, d, core.number_text(v, d)] for v in values for d in ((0, 2) if v == int(v) else (0, 3))],
        'rounded: value, decimals -> text': [[v, d, core.rounded(v, d)] for v in values for d in (0, 2)],
        'day_text: number of the day -> text or null': [[v, core.day_text(v)] for v in days],
        'look_of: form -> [look, places]': [[f, core.look_of(f)] for f in forms],
        'built in: number of the form -> [look, places]': [[n, core._built_in.get(n, ('other', None))] for n in range(0, 82)],
        'plain_text: text in the XML -> text': [[t, core.plain_text(t)] for t in ('a', '_x0041_', '_x005F_x0041_', '_x005f_x0041_', '_x41_', '_xD83D__xDE00_', '_xD83D_', 'x_x000D_\ny', '_X0041_')],
        'xml_text: text -> text in the XML': [[t, core.xml_text(t)] for t in ('a&b<c>"d"', '_x0041_', 'x\x01y', 'a\tb\nc', '\ufffe', '_x005F_', '_x0041__x0042_', '_x0041\r')],
        'column_letters: number from 1 -> letters': [[n, core.column_letters(n)] for n in (1, 26, 27, 52, 53, 702, 703, 16384)]}
    text = '{"proves": "The small functions. Every group: its name says what goes in and what comes out.",\n "rules": %d,\n "groups": {\n%s\n}}\n' % (
        core.RULES, ',\n'.join('%s: [\n%s\n]' % (json.dumps(k), ',\n'.join(map(line, v))) for k, v in out.items()))
    json.loads(text)
    save('4-numbers.json', text.encode('utf-8'))
    print('%-26s %7d cases %9d bytes' % ('4-numbers.json', sum(map(len, out.values())), len(text.encode('utf-8'))))


# ---------------------------------------------------------------- 5. what a changed cell becomes

COLUMNS = [
    ('prices', ['12.50', '0.99', '7.00', '120.00']), ('prices and free', ['12.50', '0.99', '7.00', '120.00', '3.10', 'free']), ('whole numbers', ['5', '12', '3', '40']),
    ('order numbers', [str(100001 + n) for n in range(12)]), ('different decimals', ['2.5', '1.25', '3', '10.125']), ('days as numbers', ['46380', '46381', '46400']),
    ('codes', ['1-2', 'MARCH1', '7', 'A-5']), ('codes with zeros', ['00123', '12345', '00007']), ('phones', ['07700900123', '01632960001', '07700900005']),
    ('phones with a plus sign', ['+447700900123', '+441632960001']), ('phones, one without a plus sign', ['+447700900123', '441632960001']),
    ('phones with dashes', ['0770-0900123', '0163-2960001']), ('amounts like 1,234.50', ['1,234.50', '950.00', '12,000.00']), ('amounts in brackets', ['(13.00)', '80.25']), ('1.50, 2 and 3.25', ['1.50', '2', '3.25']), ('long numbers', ['1234567890123456789', '9876543210987654321']),
    ('days 2026-12-24', ['2026-12-24', '2026-01-05']), ('days 24.12.2026', ['24.12.2026', '05.01.2026']), ('days 12/24/2026', ['12/24/2026', '1/5/2026']), ('days nobody can tell', ['01/02/2026', '03/04/2026']),
    ('days 1447-07-05', ['1447-07-05', '1447-07-12']), ('days 20261224', ['20261224', '20260105']), ('decimal commas', ['12,50', '0,99', '1.120,00']), ('versions', ['1.1', '1.10', '2.0']), ('percents', ['5%', '10%']), ('names', ['Example One', 'Test Two']),
    ('true or false', ['TRUE', 'FALSE']), ('formulas as text', ['=1+1', '=2']), ("codes with ' in front", ["'0123", "'0456"]), ('cities', ["'s-Hertogenbosch", 'Utrecht']), ('empty column', [])]
TYPED = [
    ['n', '13.5', '', 2], ['n', '13.0', '', 2], ['n', '13.0'], ['n', '0.0', '', 2], ['n', '-5.0', '', 2], ['n', '13.456', '', 2], ['n', '0.30000000000000004', '', 2, 'A1+B1'], ['n', '4.166666666666667', '', 2, 'A1/3'], ['n', '-1316.6666666666667', '', 2],
    ['n', '5000.0', '', 2], ['n', '1234567890123450.0'], ['n', '1e+20', '', 0], ['n', '46380.0', '', 2], ['n', '46380.0', 'date'], ['n', '46380.5', 'date'], ['n', '0.5', 'date'], ['n', '5.25', 'date'], ['n', '605.0', 'date'], ['n', '0.05', 'percent'],
    ['n', '1234.0', 'pad', 5], ['n', '1234.0', '', 0], ['n', '447700900199.0'], ['n', '447700900123.0'], ['n', '-13.0', '', 2], ['n', '12.5', 'other'], ['n', '7.0', '', 0], ['s', '13.50'], ['s', ' 13.5 '], ['s', '\u00a013.5'], ['s', '1,234.50'], ['s', '12,50'], ['s', '\u0661\u0662'], ['s', 'free'], ['s', 'x'],
    ['s', '0501234567'], ['s', '1e5'], ['s', '2027-01-31'], ['s', '31.01.2027'], ['s', 'a\nb'], ['s', '=1+1'], ['s', 'Example\u200b'], ['s', "'0457"], ['s', '0457', 'mark'], ['s', 's-Hertogenbosch', 'mark'], ['s', 'Leiden'], ['b', True], ['b', False], ['e', '#N/A', '', None, 'A1'], ['e', None, '', None, 'A1'],
    ['d', '2026-12-24T00:00:00', 'date'], ['d', '2026-12-24T10:30:00', 'date']]


def answer_json(got, old, sure):
    if isinstance(got, str):
        return got
    options = core.options_of(got, old, sure)
    return {'ask': got.kind, 'options': [list(o) for o in options if o], 'suggested': options[0][0] if options[0] else None}


def decisions():
    out = []
    for name, texts in COLUMNS:
        t = core.Table(('n,title\r\n' + ''.join('x,"%s"\r\n' % s for s in texts or [''])).encode('utf-8'))
        facts, old = core.Facts(t, 1), texts[0] if texts else ''
        for row, title in (('old', False), ('new', False)) + ((('old', 'title'),) if name in ('prices', 'names') else ()) + ((('old', '2025'), ('old', '007')) if name == 'prices' else ()):
            now = title or (old if row == 'old' else None)
            answers = [[c, answer_json(core.decide(trips.cell_from(c), facts, now, bool(title), 0), now, row == 'old')] for c in TYPED
                       if trips.cell_from(c).value != (core.Table(t.data).put[1][1] if row == 'old' and not title else object())]
            out.append({'name': name, 'texts': texts, 'old': now, 'title': bool(title), 'cells': answers})
    t = core.Table(b'n,title\r\nx,2026-12-24\r\nx,2026-01-05\r\n')
    out.append({'name': 'days in a workbook that counts from 1904', 'texts': ['2026-12-24', '2026-01-05'], 'old': '2026-12-24', 'title': False, 'shift': 1462, 'cells': [
        [c, answer_json(core.decide(trips.cell_from(c), core.Facts(t, 1), '2026-12-24', False, 1462), '2026-12-24', True)] for c in TYPED if c[0] == 'n']})
    write('5-decide.json', 'What a changed cell becomes. "texts" is the column in the CSV, "old" the old text (null: a new row, "title": the cell with the title). cells: '
          '[[kind, value, look, places, formula], the text that is written, or the question with its answers]. Kinds: n number, s text (look "mark": typed with an apostrophe in front, and Excel took it away), b true or false, e error (null: no result), d date as text.', out)
    return out


# ---------------------------------------------------------------- 6. which row is which

# One small list for every decision of the search: when it is taken in another way, this list comes out differently. '-' is an empty cell, '#' an error, and t0 begins the titles
SMALL_LISTS = (
    ('between two known rows the same begins again', '- / 1 / 2 / -', '2 / - / 1'),
    ('and between these once more', '1 / - / 2', '2 / 1 / 2 / -'),
    ('a row that was moved brings the empty row above it', 'b / - / - / a', '- / a / b'),
    ('and the one below it', 'a / b / -', '- / b / - / a'),
    ('an empty row is gone above, and another one came below', '- / 1 / -', '1 / - / -'),
    ('the same name, and less than half of the rest: a guess', '- b - / 1 a a', '- a -'),
    ('the same name, and nothing else: a guess', '- - 1 / a 1 2', '- - 2'),
    ('all but the name: a guess', 'a - - / b a 1', 'a - a / - a 1'),
    ('the name says one row and all the rest another one: the nearer one', '- b / a a', 'a b'),
    ('and here the rest is nearer', '1 1 / 2 -', '2 1'),
    ('both are equally near: the name', '- 2 / 1 1', '- 1 / - - / 1 -'),
    ('a name that stands twice now names no row', '- 2 / - 1', '1 1 / 1 1'),
    ('the titles are no row that got another name', 't0 t1 / - 1 / - 2', 't0 2'),
    ('two of four cells are different: a guess', '1 b 1 1 / - a - -', '- - 1 1 / - - - -'),
    ('another row has as many equal cells: a guess', 't0 t1 / - b', 't0 b / - -'),
    ('two empty cells are not equal cells', 't0 t1 / - -', 't0 - / # -'),
    ('a third of the new row is not enough', 'a - -', '- - - / a a a'),
    ('two rows want one: the one with more equal cells gets it', '- a a', '- a - / 1 a a'),
    ('with equally many the nearer one gets it', '- - / a a / - -', '- a / a -'),
    ('two old rows have equally many: a guess', '- 1 / - 1', '1 1'),
    ('the third best row, when the first two are less than half', '- 1 a 1 / - 2 b 1 / - - - 1', 'a - - 1'),
    ('the eighth best row still counts', '- 1 - / 3 1 - / 3 1 - / 1 1 d / 1 1 c / 2 1 b / 2 1 a / 2 1 e', '3 - - / - - - / 3 - - / - - - / - 1 f'),
    ('the ninth one does not', '5 a 1 / 3 e 1 / 4 f 1 / 8 f 1 / 6 g 1 / 1 h 1 / 2 b 1 / 7 c 1 / - d 1', '- - 1'),
    ('there is nothing to compare: a new row', '- - -', '# - #'),
    ('the empty row between two others is sure', 'a / - / a', '-'),
    ('rows were moved: an empty row comes from elsewhere, the upper one first', 'c / - / a / b / -', 'a / - / b / c'),
    ('an empty row alone was not moved', '- / a / b', 'a / b / -'),
    ('one column still has its old values, the others do not: a new row', '- - -', '1 1 -'),
    ('sorted downwards', '1.5 / 2.5 / 3.5 / 4.5 / 5.5', '5.5 / 4.5 / 3.5 / 2.5 / 1.5'),
    ('sorted upwards, and the titles stay', 't0 / b / - / d / c / a / a', 't0 / a / a / b / c / d / -'),
    ('sorted, and capital letters do not count', 'd / C / b / A / b / a', 'A / a / b / b / C / d'),
    ('sorted, and equal rows keep their order', '- / - / - / 13.75 / 45 / 53', '53 / 45 / - / 13.75 / - / -'),
    ('sorted, and one of two equal rows is gone', 'a / b / c / - / d / d', 'd / - / c / b / a'),
    ('a list of names upside down: typed', '- / 1 / 2 / 3 / 4', '4 / 3 / 2 / 1 / - / -'),
    ('a column with one value everywhere was not sorted', '0.5 - / 66.5 - / 17.75 - / 94 - / - -', '- - / 94 - / 17.75 - / 66.5 - / 0.5 -'),
    ('seven prices in another order, and nothing typed', '61.75 / 58.75 / 85.75 / 7.5 / 52.25 / 37 / 48.5', '7.5 / 37 / 52.25 / 48.5 / 61.75 / 85.75 / 58.75'),
    ('four rows upside down, and a new one among them', '2 1 / 1 2 / 1 3 / - -', '- - / 1 3 / 1 - / 1 2 / 2 1'),
    ('five rows upside down, and two cells typed', 'a - 1 / c - 75.75 / c - 61.25 / b - 2.5 / - - 66.25', '- - 66.25 / b 1 2.5 / c - 61.25 / c - 75.75 / a 2 1'),
    ('many cells of one column typed', 'b 2 / b 3 / a 5 / b 6 / a 2 / a 1 / a 1 / b 5 / b 5 / a 5 / a 2 / b 5 / b 5 / b 4', 'a 6 / b 5 / b 5 / a 6 / b 4 / b 3 / b 6 / b 6 / b 5 / a 2 / b 2 / a 6 / a 5 / a 6'),
    ('one guess alone moves no row', 'a - / b a', '- a / a -'),
    ('without the one guess the move costs more: nothing was moved', 'a - / b a', '# a / a -'),
    ('two guesses do move them', 'b b / a a', '- a / - b'),
    ('one column was typed, though it costs more', '- 1 / - 2 / 1 3 / - - / - -', '- - / 1 - / - 3 / - 2'),
    ('two of three different cells in one column are enough', 't0 t1 / a b / b - / - b', 't0 b / b - / b a / a -'),
    ('a list with names: only when it was the column of the names', 't0 t1 / 2 1 / 1 - / - -', 't0 1 / - - / 1 2 / 2 3'),
    ('a row that went and one that came cost twice on the way', '- - - / - - - / 1 a a', '1 a a / - - - / - - -'),
    ('a way that leaves the straight line by as many rows as it costs cells', 'a / - / b', '- / a / b'),
    ('the same name is enough for a pair on the way', '1 - - / 2 a a', '2 - 1 / 1 - -'),
    ('but no name is not the same name', '1 - 2 / 2 - 1 / - - -', '- - 1 / - a 2'),
    ('a new row costs its cells', 't0 t1 t2', 't0 c c / - - -'),
)


def small_lists():
    cell = lambda text: None if text == '-' else ('e', '#REF!') if text == '#' else float(text) if text[0].isdigit() else text
    rows = lambda text: [[cell(value) for value in row.split()] for row in text.split(' / ')]
    return [(name, rows(old), rows(new)) for name, old, new in SMALL_LISTS]


def long_lists():
    """What only a list with many rows can show: the numbers 64, 65 and 100, and a whole column that was typed anew"""
    marked = lambda kind, amount, first, second: [kind, amount] + [first] * 3 + [second] * 3
    old = [marked('line', 1.0, *marks) for marks in [('x', None)] * 2 + [(None, None)] * 97 + [(None, 'x')] * 2 + [(None, None)]] + [marked('page', 1.0, 'x', 'x')] * 100
    new = [marked('line', 2.0, *marks) for marks in [(None, 'x')] + [(None, None)] * 100 + [('x', None)]]
    out = [('values in many rows: the last 100 of them before the place and the first 100 from there on are looked at', old, new)]

    part = lambda kind, count, code, amount: [[kind, 'x', code, amount]] + [[kind, None, None, amount]] * (count - 1)
    old = part('A', 64, None, 1.0) + part('B', 65, None, 1.0) + [['C', 'x', None, 1.0]] * 66 + [['D', None, 'one', 1.0], ['E', None, 'two', 1.0]]
    out.append(('a value in 64 rows leads to all of them, one in 65 rows does not', old, part('A', 64, 'one', 2.0) + part('B', 65, 'two', 2.0) + [['C', 'x', None, 2.0]] * 56))

    typed = lambda count, price: [[float(y // 2), 'xy'[y % 2], price] for y in range(count)]
    out += [('64 changed rows between two known places: sure', typed(64, 1.0), typed(64, 2.0)), ('65 of them: guesses', typed(65, 1.0), typed(65, 2.0))]

    a, b, c, d, e = ['Pen', 'x', 2.0], ['Pen', 'y', 3.0], ['Bag', 'x', 4.0], ['Pen', 'y', 5.0], ['Cup', 'x', 7.0]
    away = lambda count: ([a, b, c, d, e] + [['gone', 'x', 1.0]] * count, [['new', 'y', 9.0]] * count + [a, d, c, b, e])
    out += [('64 rows away from the straight line: two rows were typed over', *away(64)), ('65 rows are too far: two rows were moved', *away(65))]

    shelves = lambda prices: [['shelf %s' % 'AB'[n % 2], price] for n in range(7) for price in prices]
    out.append(('the prices of seven shelves typed anew, and the first row is gone', shelves((1.0, 2.0, 3.0, 4.0, 5.0)), shelves((5.0, 4.0, 3.0, 2.0, 1.0))[1:]))
    return out


def rows():
    r = random.Random('rows')
    base = [['no', 'name', 'price'], [1.0, 'A', 5.0], [2.0, 'B', 6.0], [3.0, 'C', 7.0], [4.0, 'D', 8.0]]
    entry = [('nothing changed', base, base), ('sorted', base, [base[0], base[4], base[2], base[1], base[3]]), ('one row deleted', base, base[:2] + base[3:]),
             ('a row added in the middle', base, base[:3] + [[9.0, 'N', 1.0]] + base[3:]), ('a price changed', base, base[:3] + [[3.0, 'C', 99.0]] + base[4:]),
             ('the number changed, the rest is the same', base, base[:3] + [[33.0, 'C', 7.0]] + base[4:]), ('sorted, and the price changed', base, [base[0], base[4], [2.0, 'B', 99.0], base[1], base[3]]),
             ('everything in a row changed', base, base[:3] + [[33.0, 'X', 99.0]] + base[4:]), ('a row emptied', base, base[:3] + [[None, None, None]] + base[4:]),
             ('no titles left', base, base[1:]), ('two equal rows, one deleted', [['a'], ['x'], ['x'], ['y']], [['a'], ['x'], ['y']]), ('the same number twice', base, base + [[4.0, 'D2', 8.5]]),
             ('no column that names the rows', [['a', 'b'], ['x', 1.0], ['x', 2.0], ['y', 1.0]], [['a', 'b'], ['y', 1.0], ['x', 2.0], ['x', 9.0]]), ('one column', [['a'], ['x'], ['y'], ['z']], [['a'], ['x'], ['new'], ['z']]),
             ('empty lines', [['a'], [], ['x'], [], ['y']], [['a'], [None], ['y'], [None], ['x']]), ('two rows changed places and both changed', base, [base[0], base[1], [3.0, 'C', 1.0], [2.0, 'B', 2.0], base[4]])]
    two, four = [r[:2] for r in base], [r + [None] for r in base]                      # what "only one cell is different" means, and cells that are errors now
    entry += [('two columns, and the name changed: a guess', two, two[:2] + [[9.0, 'B']] + two[3:]), ('two columns, and the other one changed: the name says it', two, two[:2] + [[2.0, 'X']] + two[3:]),
              ('the name changed, and an empty cell was filled: sure', four, four[:2] + [[9.0, 'B', 6.0, 'new']] + four[3:]),
              ('the name and one more cell changed: a new row', base, base[:2] + [[9.0, 'B', 1.0]] + base[3:]),
              ('two errors, and the last cell is the same: a guess', base, base[:2] + [[('e', '#REF!'), 'B', ('e', '#N/A')]] + base[3:]),
              ('two errors, and the last cell is another one: a new row', base, base[:2] + [[('e', '#REF!'), 'X', ('e', '#N/A')]] + base[3:]),
              ('nothing but errors: a new row', base, base[:2] + [[('e', '#REF!')] * 3] + base[3:]), ('the name and two errors: sure', base, base[:2] + [[2.0, ('e', '#REF!'), ('e', '#N/A')]] + base[3:]),
              ('the name and two days in the strict form: a day is no error, so this is a guess', base, base[:2] + [[2.0, ('d', '2026-12-24'), ('d', '2026-12-25')]] + base[3:])]
    bill = [['kind', 'what', 'amount'], ['invoice', 'One', None], ['line', 'Pen', 2.0], ['invoice', 'Two', None], ['line', 'Pen', 2.0], ['invoice', 'Three', None], ['line', 'Bag', 7.0]]
    other = bill[:4] + [['line', 'Pen', 3.0]] + bill[5:]                               # equal rows, and no column that names them: the place of a row has a meaning
    rise = [['item', 'price']] + [['Pen', float(n)] for n in (1, 2, 3, 4, 5, 6)]
    long = [['item', 'price', 'shelf']] + [[item, float(price), shelf] for item, price, shelf in zip('ABCDABCDABCD', (1, 2, 3, 4, 4, 3, 2, 1, 1, 3, 5, 7), 'xxyyxyxyxxyy')]
    entry += [('equal rows, and the first one changed', bill, bill[:2] + [['line', 'Pen', 5.0]] + bill[3:]),
              ('equal rows, the first one changed, and the last row too', bill, bill[:2] + [['line', 'Pen', 5.0]] + bill[3:6] + [['line', 'Bag', 8.0]]),
              ('equal rows, the first one deleted, and the last row changed', bill, bill[:2] + bill[3:6] + [['line', 'Bag', 8.0]]),
              ('equal rows, the first one changed, and a new row near the end', bill, bill[:2] + [['line', 'Pen', 5.0]] + bill[3:6] + [['line', 'Cup', 4.0]] + bill[6:]),
              ('two rows typed over, so that each one looks like the other: nothing moved', other, other[:2] + [other[4], other[3], other[2]] + other[5:]),
              ('all prices raised by one: nothing deleted and nothing added', rise, rise[:1] + [[item, price + 1] for item, price in rise[1:]]),
              ('a row copied to another place', bill, bill + [bill[2]]), ('an empty row between two rows, and another one emptied', bill, bill[:3] + [[None] * 3] + bill[3:5] + [[None] * 3] + bill[6:]),
              ('a block of four rows moved to the end', long, long[:3] + long[7:] + long[3:7]),
              ('a block of four rows moved to the end, and one of them changed', long, long[:3] + long[7:] + long[3:5] + [['A', 9.0, 'x']] + long[6:7])]
    many = [['a', 'b', 'c', 'd']] + [['xy'[y % 2], 'pqr'[y % 3], float(y % 5), float(y % 7)] for y in range(210)]      # more than 64 free rows have the same value
    entry.append(('210 rows with few values, the last column typed anew, and the first 50 rows moved to the end', many, many[:1] + [row[:3] + [float(y % 4)] for y, row in enumerate(many) if y > 50] +
                  [row[:3] + [float(y % 4)] for y, row in enumerate(many) if 0 < y <= 50]))
    for n in range(400):
        width, count = r.randrange(1, 5), r.randrange(1, 9)
        old = [['t%d' % c for c in range(width)]] + [[float(y) if c == 0 and r.random() < .5 else r.choice(('x', 'y', 'z', 1.0, 2.0, None)) for c in range(width)] for y in range(count)]
        new = [list(row) for row in old]
        for _ in range(r.randrange(4)):
            what, y = r.randrange(5), r.randrange(len(new)) if new else 0
            if what == 0 and new:
                del new[y]
            elif what == 1:
                new.insert(y, [r.choice(('x', 'n', 3.0, None)) for _ in range(width)])
            elif what == 2 and new:
                new[y][r.randrange(width)] = r.choice(('x', 'n', 9.0, None, ('e', '#N/A')))
            elif what == 3:
                new[1:] = r.sample(new[1:], len(new[1:]))
            elif what == 4 and new:
                new.insert(r.randrange(len(new)), new.pop(y))
        entry.append(('random %d' % n, old, new))
    entry = [(name, old, new, -1 if name.startswith('random') and n % 5 == 0 else 0) for n, (name, old, new) in enumerate(entry)]
    out = []
    for name, old, new, head in entry + [(name, old, new, 0 if old[0][0] == 't0' else -1) for name, old, new in small_lists() + long_lists()]:
        pairs = core.match_rows(old, new, head)
        out.append({'name': name, 'titles': head == 0, 'old': old, 'new': new, 'pairs': [None if p is None else [p[0] + 1] + ['guess'] * (not p[1]) for p in pairs]})
    write('6-rows.json', 'Which new row is which old row. Rows of values: text, number, null for empty, ["e", "#N/A"] for an error. titles: the first old row holds the titles. pairs: for every new row '
          'the number of the old row, "guess" when we are not sure, null when it is a new row.', out)


# ---------------------------------------------------------------- 7. reading strange workbooks

CONTAINER = ('not packed', 'a password in the packed file', 'nothing', 'half a file', 'no packed file at all', 'one letter wrong', 'a lie about the size', 'two parts with one name', 'packed in another way',
             'two parts with exactly the same name', 'another name in front of a part than in the list at the end', 'a workbook of the old kind')


def parts_of(data):
    with zipfile.ZipFile(io.BytesIO(data)) as z:
        return {i.filename: z.read(i) for i in z.infolist()}


def sheet_json(sheet):
    return [[y + 1, [[x + 1] + trips.cell_json(c) for x, c in row.items()]] for y, row in sheet.rows.items()]


def books():
    base, out = odd_books.parts(), []
    for entry in odd_books.BOOKS:
        data, result, verdict = odd_books.run(entry)
        case = {'name': entry[0], 'why': entry[3], 'verdict': verdict}
        if entry[0] in CONTAINER:
            case['book64'] = base64.b64encode(data).decode()
        else:
            new = parts_of(data)
            case['parts'] = {}
            for k in list(base) + [k for k in new if k not in base]:
                if new.get(k) != base.get(k):
                    text = new.get(k)
                    try:
                        case['parts'][k] = text if text is None else text.decode('utf-8')
                    except UnicodeDecodeError:
                        case['parts'][k + '|64'] = base64.b64encode(text).decode()
            if entry[0] == 'a bomb':
                case['parts'] = {odd_books.STRINGS + '|spaces': 3000000}
        if len(entry) > 4:
            case['limits'] = entry[4]
        if isinstance(result, core.Refused):
            case['refused'] = result.code
        else:
            book = core.Workbook(data)
            case['cells'] = sheet_json(book.sheet(book.sheets[0][1]))
            case['new'] = result.csv.decode('utf-8') if result.csv is not None else None
        out.append(case)
    write('7-reader.json', 'Workbooks that Excel does not write, or writes rarely: read right or refused, never guessed. book64: the whole file. parts: the parts that are different from "base" '
          '(null: missing, |64: base64, |spaces: so many spaces stand before <sst). Pack them into a zip with "deflated". cells: [row, [[column, kind, value, look, places, formula], ...]]. '
          'new: the CSV that comes out with the suggested answers. verdict and why are for people.', out, csv=odd_books.CSV.decode(), base={k: v.decode() for k, v in base.items()})


# ---------------------------------------------------------------- 8. all attacks, from the workbook to the new CSV

def result_json(result):
    if isinstance(result, core.Refused):
        return {'refused': result.code, 'message': str(result)}
    out = data_json('new', result.csv) if result.csv is not None else {'new': None}
    out['report'] = result.report()
    return out


def attacks(some=None, exact=None, name='8-attacks.jsonl.gz', proves=None):
    some, exact = cases.CASES if some is None else some, cases.EXACT if exact is None else exact
    out = [{'proves': proves or 'Every attack of cases.py: a CSV, the parts of the workbook as Excel saves it after the work, and what must come out. Pack the parts into a zip with "deflated". The note that '
            'NoMangle made when the CSV was opened comes from the CSV itself (system: the old alphabet of that Windows). answers: missing: the suggested ones, []: none. order: missing: old. rest: '
            'missing: wait. allowed: what may happen to columns, missing: added. new: the new CSV, null when a question is open. In the group "whole files" the new CSV was written by hand.', 'rules': core.RULES}]
    whole = [cases.Case('whole files', e.name, e.csv, e.edit, 'by hand', '', {}, dict({'answers': []}, **e.options)) for e in exact]
    for c in some + whole:
        data, result = cases.run(c)
        assert c.verdict != 'by hand' or result.csv == next(e.new for e in cases.EXACT if e.name == c.name), c.name
        case = {'group': c.group, 'name': c.name, 'verdict': c.verdict, 'why': c.why}
        case.update(data_json('csv', c.csv))
        case.update({k: v for k, v in c.options.items()})
        case['parts'] = {k: v.decode('utf-8') for k, v in parts_of(data).items() if READ.match(k)}
        again = odd_books.packed((k, v.encode('utf-8')) for k, v in case['parts'].items())
        case.update(result_json(result))
        short = refused(lambda: core.Review(again, c.csv, core.Table(c.csv, system=c.options.get('system')).note(), c.options.get('allowed', ['added'])).result(
            c.options.get('answers', 'suggested'), c.options.get('order', 'old'), c.options.get('rest', 'wait')).report())
        assert short.get('refused') == case.get('refused') and ('refused' in case or short == case['report']), c.name     # nothing was lost without the other parts
        out.append(case)
    write_lines(name, out)


# ---------------------------------------------------------------- 9. the real Excel

def patch(old, new):
    """-> [[old text, new text]]: replaced in this order, each old text stands there once"""
    cut = lambda s: re.findall(r'<row .*?</row>|<si>.*?</si>|.+?(?=<row |<si>)|.+', s, re.S)
    a, b = cut(old), cut(new)
    top = 0
    while top < min(len(a), len(b)) and a[top] == b[top]:
        top += 1
    low = 0
    while low < min(len(a), len(b)) - top and a[len(a) - 1 - low] == b[len(b) - 1 - low]:
        low += 1
    one, two = ''.join(a[top:len(a) - low]), ''.join(b[top:len(b) - low])
    return one, two


def import_real(folder):
    """Once: from the folder of the trial into vectors/real-excel. The fifth sample has 20,000 rows and three workbooks of 1.6 MB.
    Kept: its CSV (packed), the workbook "after", and "changed" as a list of replacements in it. "same" is left out"""
    hashes = {}
    for f in sorted(os.listdir(folder)):
        data = read(folder, f)
        if f.endswith('.csv'):
            hashes[f] = core.hashlib.sha256(data).hexdigest()
        if f[0] != '5' or f in ('5-after.xlsx', '5-note.json', '5-after.report.json', '5-changed.report.json'):
            with open(os.path.join(REAL, f), 'wb') as g:
                g.write(data)
        elif '-utf8' in f:
            with open(os.path.join(REAL, f + '.gz'), 'wb') as g:
                g.write(pack(data))
    after, changed = parts_of(read(folder, '5-after.xlsx')), parts_of(read(folder, '5-changed.xlsx'))
    edits = {}
    for part in after:
        if READ.match(part) and after[part] != changed[part]:
            a, b = after[part].decode('utf-8'), changed[part].decode('utf-8')
            if part.endswith('sharedStrings.xml'):                  # the numbers in the head, and one text more at the end
                heads = [re.search('count="[0-9]+" uniqueCount="[0-9]+"', x).group() for x in (a, b)]
                edits[part], a = [heads], a.replace(*heads)
                edits[part].append(list(patch(a, b)))
            else:
                edits[part] = [list(patch(a, b))]
            text = after[part].decode('utf-8')
            for old, new in edits[part]:
                assert text.count(old) == 1, (part, old[:200])
                text = text.replace(old, new)
            assert text == changed[part].decode('utf-8'), part
    save('real-excel/5-changed.patch.json', json.dumps({'from': '5-after.xlsx', 'parts': edits}, ensure_ascii=False, indent=1).encode('utf-8'))
    save('real-excel/sha256.json', json.dumps(hashes, indent=1).encode())


def real_excel():
    out = []
    for number in '12345':
        path = next(f for f in sorted(os.listdir(REAL)) if re.match(number + '-(utf8|windows)', f))
        data = read(REAL, path)
        data = gzip.decompress(data) if path.endswith('.gz') else data
        note = core.Table(data).note()
        for stage in ('same', 'changed', 'after', 'sheets', 'column'):
            name = '%s-%s' % (number, stage)
            book, how = os.path.join(REAL, name + '.xlsx'), {}
            if number == '5' and stage == 'changed':
                how = json.loads(read(REAL, '5-changed.patch.json'))
                parts = parts_of(read(REAL, how['from']))
                for part, edits in how['parts'].items():
                    for old, new in edits:
                        assert parts[part].count(old.encode('utf-8')) == 1, (part, old[:80])
                        parts[part] = parts[part].replace(old.encode('utf-8'), new.encode('utf-8'))
                book = odd_books.packed(parts.items())
            elif os.path.exists(book):
                book = read(book)
            else:
                continue
            review = core.Review(book, data, note)
            result = review.result('suggested', 'new')
            want = os.path.join(REAL, name + '.csv')
            same = {'column': number + '-after'}.get(stage, name)
            hashes = json.loads(read(REAL, 'sha256.json'))
            assert core.hashlib.sha256(result.csv).hexdigest() == hashes[same + '.csv'], name
            assert not os.path.exists(want) or read(want) == result.csv, name
            assert review.layout == ({}, [], None), name            # nobody touched the widths, and Excel keeps them as we wrote them
            for result in (result, review.result('suggested', 'old')) if result.moved else (result,):
                new = result.order == 'new'
                case = {'csv': path, 'book': name + ('.xlsx' if not how else '.patch.json'), 'order': 'new' if new else None, 'new': same + '.csv' if new else None, 'report': result.report()}
                out.append({k: v for k, v in case.items() if v is not None})
    write('9-real-excel.json', 'What the real Excel saved (16.118.1 for Mac, 2026-12-24), and the CSV and the changes that must come out, with the suggested answers. Files in real-excel/. '
          'sha256 is the fingerprint of the new CSV. order new: the CSV of the trial, in the file "new". order old: what NoMangle writes when nobody asks for the new order.', out)


# ---------------------------------------------------------------- 10. random cases

ALPHABET = 'ab1,;\t|""\r\n\n 5.\u0645'


def generated(trip_count, soup_count, seed):
    """-> lines. Every line can be made alone: random.Random('seed-number')"""
    out = []
    for n in range(soup_count):
        r = random.Random('soup %s-%d' % (seed, n))
        text = ''.join(r.choice(ALPHABET) for _ in range(r.choice((1, 2, 3, 5, 8, 13, 21, 34))))
        case = fields_case(None, text)
        case.pop('facts', None)
        case['t'] = 'fields'
        out.append(case)
    for n in range(trip_count):
        r = random.Random('%s-%d' % (seed, n))
        data, model, answers, order, result = trips.one(r, sizes=(1, 2, 3, 4, 6, 9), columns=5)
        report = result.report()
        table, letters = result.table, result.table.letters
        case = {'t': 'trip', 'csv': core.decode(data[len(letters.mark):], letters.name)}
        if letters.name != 'utf-8' or letters.mark:
            case.update({'letters': letters.name, 'mark': letters.mark.hex()})
        case.update({'separator': table.separator, 'forms': [f.decimals if f.number else f.why for f in table.forms], 'sheet': model})
        if not table.titles:
            case['titles'] = False
        if answers != 'suggested':
            case['answers'] = answers
        if order != 'old':
            case['order'] = order
        text = lambda r: core.decode(r.csv[len(letters.mark):], letters.name)
        case['new'] = text(result)
        if result.questions():
            case['clear'] = text(result.review.result([], order, 'stay'))
        case['changed'] = [[c['row'], c['old row'], c['column'], c['old'], c['new'], c['how']] + [' '.join(map(str, l)) for l in c['look']] for c in report['changed']]
        case['rows'] = [len(report['added']), [x['old row'] for x in report['removed']], report['moved']]
        case['asked'] = [[q['kind'], q['column'], [[i['row'], [list(o) for o in i['options']], i['suggested']] for i in q['items']]] for q in report['questions']]
        if report['warnings'] or report['notes']:
            case['said'] = report['warnings'] + report['notes']
        out.append({k: v for k, v in case.items() if v not in ([], None)})
    return out


HEAD = {'proves': 'Random files and random work, made with a fixed seed. t = fields: a text and its fields. t = trip: csv (the text of the file. Its bytes: the mark, then the text in these letters, UTF-8 when nothing is said), the sheet after the work (a number: that old row as we put it. [old row or null, '
        '{column: cell}]: with these cells), answers (missing: suggested), order (missing: old), and what must come out: new (the text of the new CSV without its mark), clear (the same without any answer and with rest = stay), changed [row, old row, column, old, '
        'new, how, reasons to look], rows [added, removed old rows, moved], asked [kind, column, [[row, answers, suggested]]], said (warnings and notes). The generator knows the right texts itself, '
        'and the new CSV was read with the csv module of Python.', 'rules': core.RULES}


# ---------------------------------------------------------------- 11. to 13.

def many(count):
    """A list with so many rows, and the same list after all prices went up by 10 percent and three rows by hand"""
    r = random.Random('many')
    old, sheet = ['order_no,customer,city,price\r\n'], [1]
    for n in range(count):
        cents = r.randrange(100, 20000)
        old.append('%d,%s %s,%s,%d.%02d\r\n' % (100001 + n, r.choice(('Example', 'Test', 'Sample')), r.choice(('One', 'Two', 'Three')), r.choice(('North', 'South', 'New Town')), cents // 100, cents % 100))
        value = float(core.rounded(cents / 100 * 1.1, 2))
        sheet.append([n + 2, {'4': ['n', repr(value), '', 2]}])
    sheet[7] = [8, {'4': ['n', repr(12500.0), '', 2]}]
    sheet[8] = [9, {'4': None}]
    sheet[9] = [10, {'2': ['s', 'Example Four'], '4': sheet[9][1]['4']}]
    return ''.join(old).encode(), sheet


def lists():
    out = []
    orders = cases.ORDERS

    def add(name, data, sheet, order='old', answers='suggested', rest='wait'):
        result = core.Review(trips.Model(core.Table(data), sheet), data).result(answers, order, rest)
        case = {'name': name}
        if len(data) < 3000:
            case.update(data_json('csv', data), sheet=sheet)
        else:
            case.update(csv=name + '.csv.gz', sheet=name + '.sheet.json.gz')
        case.update({'order': order, 'answers': answers, 'rest': rest, 'groups': changes.groups(result), 'words': changes.words(result, 'orders.csv')})
        out.append(case)
        return case
    width = core.Table(orders).width
    rows = list(range(1, len(core.Table(orders).raw) + 1))
    add('nothing', orders, rows)
    price = cases.PRICE
    some = list(rows)
    some[2] = [3, {str(price): ['n', '13.5', '', 2]}]
    some[4] = [5, {str(cases.CUSTOMER): ['s', 'Example Nine']}]
    some[6] = [7, {str(price): None}]
    some.append([None, {'1': ['n', '100020.0', '', 0], str(cases.CUSTOMER): ['s', 'Example New']}])
    del some[3]
    add('five changes', orders, some)
    add('sorted, and one price', orders, [1] + [[3, {str(price): ['n', '13.5', '', 2]}]] + rows[3:] + [2])
    add('the same in the new order', orders, [1] + [[3, {str(price): ['n', '13.5', '', 2]}]] + rows[3:] + [2], 'new')
    first = list(rows)
    new = lambda y, *cells: first.__setitem__(y - 1, [y, {str(c): j for c, j in cells}])
    new(1, (cases.CUSTOMER, ['s', 'client']))
    new(2, (price, ['n', '-13.5', '', 2]))
    new(3, (price, ['n', '99.0', '', 2]))
    new(4, (price, ['n', '12.5', '', 2]))
    new(5, (cases.DATE, ['s', '2206-02-16']))
    new(6, (cases.PHONE, ['s', '016329601055']))
    new(7, (cases.CUSTOMER, ['s', 'Example Six ']))
    new(8, (cases.CUSTOMER, ['s', 'Example Ten ']), (price, ['n', '0.0', '', 2]))
    new(9, (cases.CUSTOMER, ['s', 'Two\nlines']), (cases.QTY, None))
    first.append([None, {'1': ['n', '100003.0', '', 0], str(cases.CUSTOMER): ['s', 'Example New'], str(cases.EAN): ['s', '871834567890']}])
    add('everything that can stand first', orders, first)
    open_ones = list(rows)
    open_ones[2] = [3, {str(price): ['n', '99.0', '', 2]}]
    open_ones[4] = [5, {str(price): ['n', '46380.0', 'date'], str(cases.CODE): ['s', '1-4']}]
    open_ones.append([None, {'1': ['n', '100009.0', '', 0], str(cases.CUSTOMER): ['s', 'Example Nine'], str(cases.PHONE): ['n', '7700900109.0', '', 0]}])
    add('two questions, nobody has answered', orders, open_ones, answers=[], rest='stay')
    data, sheet = many(5000)
    save('11-many.csv.gz', pack(data))
    save('11-many.sheet.json.gz', pack(line(sheet).encode()))
    add('11-many', data, sheet)
    write('11-changes.json', 'The list of changes as a person reads it: what is grouped, what stands first, the English lines. The long case has 5,000 changes in 11-many.csv.gz (the CSV) and '
          '11-many.sheet.json.gz (the sheet after the work).', out)
    return out, width


def pack(data):
    out = io.BytesIO()
    with gzip.GzipFile('', 'wb', 9, out, 0) as f:
        f.write(data)
    return out.getvalue()


def harm():
    german = damage.Region(',', ';', 'dmy', '.', 'windows-1252')
    texts = ['007', '0.5', '00.5', '+5', '+441632960001', '1234567890123456', '12345678901', '123456789012', '1-2', '3/4', '13/45', 'MARCH1', 'Mar-1', '1E5', '2e-3', '1.10', '1.0', '12.50', '12,50', '1,234', '1,23',
             '5%', '$5', ' 5', '5 ', 'TRUE', 'true', '=1+1', '-a', '@home', '2026-12-24', '24.12.2026', '12/24/2026', '12:30', '1.2.3', '1-2-3', '(5)', 'abc', '', '0', '-0', '1 000', '\u0665', '0501234567', '10:75', '1.5E3', 'DEC1', 'SEPT2', 'OCT-4']
    out = []
    for name, region in (('en-US', damage.US), ('de-DE', german)):
        for t in texts:
            got = damage.alone(t, region)
            out.append([name, t, list(got) if got else None])
    files = []
    for name, region, text in (('en-US', damage.US, 'code,name,price\r\n0104,Tea,13.50\r\n'), ('en-US', damage.US, 'code;name;price\r\n0104;Tea;13.50\r\n'), ('de-DE', german, 'code,name,price\r\n0104,Tea,13.50\r\n'),
                               ('de-DE', german, 'code;name;price\n0104;Tea;13,50\n'), ('en-US', damage.US, 'sep=;\r\ncode;name\r\n0104;Tea\r\n'), ('de-DE', german, 'code\r\n0104\r\n'),
                               ('en-US', damage.US, '"code"\t"name"\n"0104"\t"Caf\u00e9"\n'), ('en-US', damage.US, '"code","name"\n"0104","Caf\u00e9"\n')):
        found = damage.damage(core.Table(text.encode('utf-8')), region)
        files.append([name, text, [[kind, count] for kind, (count, _) in found['cells'].items()], found['file']])
    write('12-damage.json', 'What Excel alone would make of a text, for the first window ("13 numbers would lose their zeros"). CALCULATED from knowledge of Excel, not compared with a real Excel yet: '
          'chapter 12 of docs/core.md says how to do that. [region, text, [kind, what Excel would save] or null]. files: [region, csv, [[kind, how many cells]], what happens to the file]. sep: this Windows has another separator, so each line stands in one cell, and no cell is counted.', out, files=files, regions={'en-US': damage.US._asdict(), 'de-DE': german._asdict()})


def layouts():
    orders = core.Table(cases.ORDERS)

    def book(edit):
        b = xl.Book(core.workbook_bytes(orders, 'orders'))
        edit(b, b.sheets[0])
        return b.bytes()

    def width(x, w):
        def edit(b, s):
            for c in s.columns:
                if c[0] == x:
                    c[1] = w
        return edit

    def pane(columns, rows):
        def edit(b, s):
            corner = '%s%d' % (core.column_letters(columns + 1), rows + 1)
            new = '<pane%s%s topLeftCell="%s" activePane="bottomRight" state="frozen"/>' % (' xSplit="%d"' % columns if columns else '', ' ySplit="%d"' % rows if rows else '', corner)
            s.frame = re.sub('<pane [^>]*/>', new if columns or rows else '', s.frame)
        return edit
    out = []
    for name, edit in (('nobody touched anything', cases.nothing), ('a column made wider', width(3, 30.7109375)), ('two columns hidden', lambda b, s: s.hidden_columns.update((2, 8))),
                       ('all columns hidden: they are shown again', lambda b, s: s.hidden_columns.update(range(1, 9))), ('one column and the titles stay in place', pane(1, 1)), ('nothing stays in place', pane(0, 0)),
                       ('a column put in, and the price made wider', cases.do(cases.call('insert_column', 4), width(8, 22))), ('hidden, wider and sorted', cases.do(
                           lambda b, s: s.hidden_columns.add(2), width(3, 41), cases.call('sort', cases.PRICE)))):
        data = book(edit)
        review = core.Review(data, cases.ORDERS)
        after = core.workbook_bytes(orders, layout=review.layout)
        sheet = core.Workbook(after)
        sheet = sheet.sheet(sheet.sheets[0][1])
        part = parts_of(data)['xl/worksheets/sheet1.xml'].decode('utf-8')
        out.append({'name': name, 'sheetViews': re.search('<sheetViews>.*?</sheetViews>', part, re.S).group(), 'cols': re.search('<cols>.*?</cols>', part, re.S).group(), 'now': [x + 1 for x in review.now],
                    'layout': {'widths': [[c + 1, w] for c, w in sorted(review.layout.widths.items())], 'hidden': [c + 1 for c in review.layout.hidden], 'frozen': review.layout.frozen},
                    'next': {'widths': [sheet.widths.get(c) for c in range(orders.width)], 'hidden': [c + 1 for c in sorted(sheet.hidden_columns)], 'frozen': sheet.frozen}})
    write('14-layout.json', 'How the person left the sheet: widths, hidden columns and the fixed part. Kept is only what is not as we made it ("own": our widths), and the next export of a CSV with the same titles '
          '("layout_key") gets it. now: where the columns of the CSV stand. next: the new workbook (width null: the column is hidden). It never holds or changes a value.', out,
          csv=cases.ORDERS.decode(), own=core.own_widths(orders), layout_key=core.layout_key(orders))


def saves():
    out = [{'proves': 'A person has answered, works on in Excel and saves again. parts: the workbook after the first save, answers: what was answered. memory: what we keep of it, [kind, column, what it is about, answer, '
            'text]. parts then: the parts that the second save has changed. count: the answers that still count. asked: the questions that come again. new: the CSV after the second save, null while a question is open. All '
            'texts were written by hand.', 'rules': core.RULES}]
    for s in cases.SAVES:
        one, two, answers, result = cases.saved_twice(s)
        one, two = ({k: v.decode('utf-8') for k, v in parts_of(b).items() if READ.match(k)} for b in (one, two))
        memory = core.remember(core.Review(odd_books.packed((k, v.encode('utf-8')) for k, v in one.items()), s.csv).result(s.answers))
        out.append({'name': s.name, 'csv': s.csv.decode(), 'parts': one, 'answers': s.answers, 'memory': [list(m) for m in memory], 'parts then': {k: v for k, v in two.items() if one.get(k) != v}, 'count': answers,
                    'asked': s.asked, 'new': s.new and s.new.decode()})
    write_lines('15-answers.jsonl.gz', out)


def breaking():
    steps, found = commit.breaks()
    late_steps, late = commit.late()
    write('13-commit.json', 'Writing the CSV, broken off at every step on the disk. before, half, after: the power is gone before the step, in the middle of it (half a file), after it. '
          'error: the system says no. lost, gone, vanished: the worst end of a swap, no file has the name of the CSV (the old one has its second name; and the power is gone too; and the second one '
          'was cleaned up). other: another program writes right behind us. In "late" another program writes in the last moment before the swap. The CSV is always the complete old file, the complete '
          'new one, or what the other program wrote, and that one is never lost. "moved away, after the next start": nothing was written, and later somebody moves the CSV away or deletes it: '
          'it does not come back. commit.py also breaks off the next start at each of its steps.',
          found, steps=steps, late=late, late_steps=late_steps, messages=commit.STOPS)


def whole_books():
    write_lines('16-books.jsonl.gz', [random_books.HEAD] + list(random_books.make(150, 2026)))


def second_saves():
    write_lines('17-second-save.jsonl.gz', [{'proves': second_save.PROVES, 'rules': core.RULES}] + second_save.cases())


def more_attacks():
    again, wrong = two_doubts.checked()
    assert not wrong, 'the rules and two_doubts.py say two different things'
    attacks(again, [], '18-two-doubts.jsonl.gz', two_doubts.PROVES)


def texts():
    write('0-messages.json', 'Every refusal with its code and its English message. {names} are filled in.', [[k, v] for k, v in core.REFUSALS.items()], kinds=list(core.KINDS))


def main():
    if '--real' in sys.argv:
        return import_real(sys.argv[sys.argv.index('--real') + 1])
    if '--more' in sys.argv:
        at = sys.argv.index('--more')
        count, seed, path = int(sys.argv[at + 1]), sys.argv[at + 2], sys.argv[at + 3]
        with gzip.open(path, 'wt', encoding='utf-8', compresslevel=6) as f:
            for item in [HEAD] + generated(count * 2 // 3, count - count * 2 // 3, seed):
                f.write(line(item) + '\n')
        return
    if '--books' in sys.argv:
        folder = sys.argv[sys.argv.index('--books') + 1]
        os.makedirs(folder, exist_ok=True)
        for n, (name, data) in enumerate([(e[0], odd_books.run(e)[0]) for e in odd_books.BOOKS] + [(c.name, cases.run(c)[0]) for c in cases.CASES]):
            with open(os.path.join(folder, '%03d %s.xlsx' % (n, re.sub('[^A-Za-z0-9 ,-]', '_', name)[:60])), 'wb') as f:
                f.write(data)
        return
    for work in (texts, letters, fields, cells, numbers, decisions, rows, books, attacks, real_excel, lists, harm, breaking, layouts, saves, whole_books, second_saves, more_attacks):
        work()
    write_lines('10-generated.jsonl.gz', [HEAD] + generated(6800, 5200, 2026))


if __name__ == '__main__':
    main()
