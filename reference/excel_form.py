#!/usr/bin/env python3
"""excel_form.py: writes workbooks in the form in which Excel saves them. A tool for the tests, not a part of NoMangle.

It is NOT Excel. It loads the workbook that NoMangle wrote, does what a person would do, and saves. The frame of every
part (header lines, theme, styles, order of the elements) is taken from a workbook that the real Excel 16.118.1 for Mac
saved on 24 December 2026: vectors/real-excel/1-same.xlsx. test_reference.py proves that this program gives the same
sheet and the same strings as the real Excel, element by element, for all files in vectors/real-excel.

What a person's typing becomes (dates, percent, 1e5 ...) is written from knowledge of the English Excel. It was not
measured with the real one. Therefore the tests always try both: Excel changes the number form of the cell, or keeps it.
"""
import collections
import datetime
import io
import os
import re
import zipfile
from xml.sax.saxutils import escape

HERE = os.path.dirname(os.path.abspath(__file__))
FRAME = os.path.join(HERE, '..', 'vectors', 'real-excel', '1-same.xlsx')
BUILT_IN = {'General': 0, '0': 1, '0.00': 2, '#,##0': 3, '#,##0.00': 4, '0%': 9, '0.00%': 10, '0.00E+00': 11, 'm/d/yy': 14,
            'd-mmm-yy': 15, 'd-mmm': 16, 'mmm-yy': 17, 'h:mm AM/PM': 18, 'h:mm:ss AM/PM': 19, 'h:mm': 20, 'h:mm:ss': 21,
            'm/d/yy h:mm': 22, '[h]:mm:ss': 46, '@': 49}


class Err(str):
    """An error value such as #N/A"""


class Iso(str):
    """A date in the strict form of the format: <c t="d"><v>2026-12-24T00:00:00</v></c>"""


class Rich(tuple):
    """A text in several runs, the second one bold and red: Rich(('one ', 'two'))"""


Formula = collections.namedtuple('Formula', 'text result area')     # result None: no stored result. area: 'G2:G9', it fills these cells
Formula.__new__.__defaults__ = (None,)
Cell = collections.namedtuple('Cell', 'value style')


def letters(n):
    """1 -> A, 27 -> AA"""
    out = ''
    while n:
        n, rest = divmod(n - 1, 26)
        out = chr(65 + rest) + out
    return out


def number_of(text):
    n = 0
    for ch in text:
        n = n * 26 + ord(ch) - 64
    return n


def place(address):
    m = re.match(r'([A-Z]+)([0-9]+)\Z', address)
    return int(m.group(2)), number_of(m.group(1))


def serial(year, month, day, hour=0, minute=0):
    return float((datetime.date(year, month, day) - datetime.date(1899, 12, 30)).days) + (hour * 60 + minute) / 1440


class Sheet:
    def __init__(self, name, frame):
        self.name, self.rows, self.columns = name, [], []            # rows: [{column: Cell}], columns: [[number, width, style]]
        self.frame = frame                                          # the <sheetViews>...</sheetFormatPr> of the real file
        self.hidden, self.merged, self.filter, self.sorted = set(), [], None, None
        self.ignored, self.table, self.hidden_columns = None, False, set()

    def cell(self, y, x):
        return self.rows[y - 1].get(x) if 0 < y <= len(self.rows) else None

    def value(self, y, x):
        c = self.cell(y, x)
        v = c.value if c else None
        v = v.result if isinstance(v, Formula) else v
        return ''.join(v) if isinstance(v, Rich) else v

    def style(self, y, x):
        """Its own form, else that of its column"""
        c = self.cell(y, x)
        return c.style if c else next((s for n, _, s in self.columns if n == x), 0)


class Book:
    def __init__(self, data):
        with zipfile.ZipFile(io.BytesIO(data)) as z:
            part = {n: z.read(n).decode('utf-8') for n in z.namelist()}
        with zipfile.ZipFile(FRAME) as z:
            self.frame = {n: z.read(n).decode('utf-8') for n in z.namelist()}
        sheet, style = part['xl/worksheets/sheet1.xml'], part['xl/styles.xml']
        self.forms = {int(i): undo_xml(c) for i, c in re.findall('<numFmt numFmtId="([0-9]+)" formatCode="([^"]*)"/>', style)}
        self.xfs = re.findall('<xf [^>]*/>', re.search('<cellXfs.*?</cellXfs>', style, re.S).group(0))
        self.strings = [undo_text(t) for t in re.findall(r'<si><t[^>]*>(.*?)</t></si>', part['xl/sharedStrings.xml'], re.S)]
        first = Sheet(undo_xml(re.search('<sheet name="([^"]*)"', part['xl/workbook.xml']).group(1)),
                      re.search('<sheetViews>.*</sheetViews>', sheet, re.S).group(0))
        first.columns = [[int(a), w, int(s)] for a, w, s in
                         re.findall('<col min="([0-9]+)" max="[0-9]+" width="([0-9.]+)" style="([0-9]+)"', sheet)]
        for y, body in re.findall('<row r="([0-9]+)">(.*?)</row>', sheet, re.S):
            first.rows.append({})
            assert int(y) == len(first.rows)
            for col, s, kind, v in re.findall('<c r="([A-Z]+)[0-9]+" s="([0-9]+)"(?: t="(s)")?><v>([^<]*)</v></c>', body):
                first.rows[-1][number_of(col)] = Cell(self.strings[int(v)] if kind else float(v), int(s))
        first.ignored = 'A1:%s%d' % (letters(max(1, len(first.columns))), 1048576)
        self.sheets = [first]
        # hidden names: name -> [sheet, column or None when the column is gone]
        self.names = collections.OrderedDict(
            (n, [first, number_of(c)]) for n, c in re.findall(r'<definedName name="([^"]*)" hidden="1">[^<]*!\$([A-Z]+):', part['xl/workbook.xml']))
        self.local_names, self.manual, self.stale = [], False, False
        self.form_stays = False                                     # True: a typed date keeps the number form of the cell

    # ------------------------------------------------ number forms

    def style_with(self, form, like=0):
        """The number of a cell form: like the given one, but with another number form"""
        if form in BUILT_IN:
            number = BUILT_IN[form]
        else:
            number = next((i for i, f in self.forms.items() if f == form), None)
            if number is None:
                number = max([163] + list(self.forms)) + 1
                self.forms[number] = form
        xf = re.sub('numFmtId="[0-9]+"', 'numFmtId="%d"' % number, self.xfs[like])
        if 'applyNumberFormat' not in xf and number:
            xf = xf.replace(' xfId="0"', ' xfId="0" applyNumberFormat="1"')
        if xf not in self.xfs:
            self.xfs.append(xf)
        return self.xfs.index(xf)

    def form_of(self, style):
        number = int(re.search('numFmtId="([0-9]+)"', self.xfs[style]).group(1))
        return self.forms.get(number) or next((f for f, i in BUILT_IN.items() if i == number), '?')

    # ------------------------------------------------ what a person does

    def put(self, sheet, y, x, value, form=None):
        """Any value, as after pasting. form: the number form that comes with it"""
        while len(sheet.rows) < y:
            sheet.rows.append({})
        style = sheet.style(y, x)
        number = lambda v: float(v) if isinstance(v, int) and not isinstance(v, bool) else v
        value = value._replace(result=number(value.result)) if isinstance(value, Formula) else number(value)
        if isinstance(value, (str, Rich)) and not isinstance(value, (Err, Iso)) and value not in self.strings:
            self.strings.append(value)                              # Excel numbers its texts in the order in which they come
        sheet.rows[y - 1][x] = Cell(value, style if form is None else self.style_with(form, style))

    def type(self, sheet, y, x, typed):
        """What the English Excel makes of typed text (from knowledge, not measured)"""
        form = self.form_of(sheet.style(y, x))
        if typed == '':
            return self.put(sheet, y, x, None)
        if typed[0] == "'" and len(typed) > 1:                      # the first ' says "this is text". It is a part of the form then
            self.put(sheet, y, x, typed[1:])
            xf = self.xfs[sheet.rows[y - 1][x].style].replace(' quotePrefix="1"', '').replace(' xfId="0"', ' xfId="0" quotePrefix="1"')
            if xf not in self.xfs:
                self.xfs.append(xf)
            sheet.rows[y - 1][x] = Cell(typed[1:], self.xfs.index(xf))
            return
        if form == '@':
            return self.put(sheet, y, x, typed)
        value, new = understand(typed)
        if isinstance(value, str) and not isinstance(value, Err):
            return self.put(sheet, y, x, value)
        self.put(sheet, y, x, value, None if new is None or (self.form_stays and form != 'General') else new)

    def insert_row(self, sheet, y):
        """The new row takes the forms of the row above it, as the real one did in the trial"""
        above = sheet.rows[y - 2] if 1 < y <= len(sheet.rows) + 1 else {}
        plain = {n: s for n, _, s in sheet.columns}
        sheet.rows.insert(y - 1, {x: Cell(None, c.style) for x, c in above.items() if c.style != plain.get(x, 0)})
        sheet.hidden = {h + (h >= y) for h in sheet.hidden}

    def delete_row(self, sheet, y):
        del sheet.rows[y - 1]
        sheet.hidden = {h - (h > y) for h in sheet.hidden if h != y}

    def clear_row(self, sheet, y):
        """The Delete key: the contents go, the row stays"""
        sheet.rows[y - 1] = {x: Cell(None, c.style) for x, c in sheet.rows[y - 1].items()}

    def push(self, sheet, y, x, way, count=1):
        """Delete so many cells with "Shift cells left" or "up", or insert empty ones with "Shift cells right" or "down". Not for the titles"""
        rows = sheet.rows
        if way in ('left', 'right'):
            row = rows[y - 1]
            far = -count if way == 'left' else count
            rows[y - 1] = {k + far * (k >= x): c for k, c in row.items() if way == 'right' or not x <= k < x + count}
            return
        column = [row.pop(x, None) for row in rows[y - 1:]]
        column = column[count:] if way == 'up' else [None] * count + column
        rows += [{} for _ in range(len(column) - len(rows[y - 1:]))]
        for row, c in zip(rows[y - 1:], column):
            if c:
                row[x] = c

    def move_row(self, sheet, y, to):
        sheet.rows.insert(to - 1, sheet.rows.pop(y - 1))

    def sort(self, sheet, x, top=2, bottom=None, columns=None, descending=False):
        """Numbers, then text, then TRUE/FALSE, then errors, empty cells always last. Equal rows keep their order.
        columns: only these columns are sorted, the others stay (the classic mistake)."""
        bottom = bottom or len(sheet.rows)

        def rank(row):
            v = row[x].value if x in row else None
            v = v.result if isinstance(v, Formula) else ''.join(v) if isinstance(v, Rich) else v
            return (None if v is None else (2, v) if isinstance(v, bool) else (3, '') if isinstance(v, Err)
                    else (0, v) if isinstance(v, float) else (1, str(v).lower()))
        body = sheet.rows[top - 1:bottom]
        full = [r for r in body if rank(r) is not None]
        full.sort(key=rank, reverse=descending)
        body2 = full + [r for r in body if rank(r) is None]
        if columns is not None:
            body2 = [dict([(k, c) for k, c in a.items() if k not in columns] + [(k, c) for k, c in b.items() if k in columns])
                     for a, b in zip(body, body2)]
        sheet.rows[top - 1:bottom] = body2
        sheet.sorted = (top, bottom, x)

    def _columns(self, sheet, new_place):
        """new_place(old column number) -> new number or None"""
        sheet.rows = [{new_place(k): c for k, c in row.items() if new_place(k)} for row in sheet.rows]
        sheet.columns = sorted([[new_place(n), w, s] for n, w, s in sheet.columns if new_place(n)])
        for name in self.names.values():
            if name[0] is sheet and name[1]:
                name[1] = new_place(name[1])

    def insert_column(self, sheet, x):
        """The new column takes the form of the column on its left"""
        left = next((c for c in sheet.columns if c[0] == x - 1), None)
        self._columns(sheet, lambda k: k + (k >= x))
        if left:
            sheet.columns = sorted(sheet.columns + [[x, left[1], left[2]]])
            for row in sheet.rows:
                if x - 1 in row and row[x - 1].style != left[2]:
                    row[x] = Cell(None, row[x - 1].style)

    def delete_column(self, sheet, x):
        self._columns(sheet, lambda k: None if k == x else k - (k > x))

    def move_column(self, sheet, x, to):
        order = [n for n, _, _ in sheet.columns if n != x]
        order.insert(to - 1, x)
        self._columns(sheet, lambda k: order.index(k) + 1 if k in order else k)

    def merge(self, sheet, area):
        """Only the first cell keeps its value, as Excel says in its warning"""
        (top, left), (bottom, right) = map(place, area.split(':'))
        for y in range(top, bottom + 1):
            for x in range(left, right + 1):
                if (y, x) != (top, left):
                    self.put(sheet, y, x, None)
        sheet.merged.append(area)

    def copy_sheet(self, sheet, name):
        """Excel gives the hidden names a second time, only for the copy"""
        new = Sheet(name, sheet.frame.replace(' tabSelected="1"', ''))
        new.rows, new.columns, new.ignored = [dict(r) for r in sheet.rows], [list(c) for c in sheet.columns], sheet.ignored
        self.sheets.append(new)
        self.local_names += [(n, len(self.sheets) - 1, new, x) for n, (s, x) in self.names.items() if s is sheet]
        return new

    def add_sheet(self, name):
        for s in self.sheets:
            s.frame = s.frame.replace(' tabSelected="1"', '')
        self.sheets.append(Sheet(name, '<sheetViews><sheetView tabSelected="1" workbookViewId="0"/></sheetViews>'))
        return self.sheets[-1]

    def delete_sheet(self, sheet):
        self.sheets.remove(sheet)

    # ------------------------------------------------ saving

    def parts(self, numbers='17', epoch1904=False, strict=False, names=True):
        """numbers: '17' (68.400000000000006), '15' (68.4) or 'E' (6.84E1). The real Excel mixes the first two."""
        frame, table, uses = self.frame, collections.OrderedDict((s, i) for i, s in enumerate(self.strings)), [0]
        used = set()

        def item(v):
            t = lambda p: '<t%s>%s</t>' % (' xml:space="preserve"' if p[:1] in ' \t\n\r' or p[-1:] in ' \t\n\r' else '', text_out(p))
            if isinstance(v, Rich):
                return ''.join('<r>%s%s</r>' % ('<rPr><b/><sz val="11"/><color rgb="FFFF0000"/><rFont val="Calibri"/><family val="2"/>'
                                                '</rPr>' if i % 2 else '', t(p)) for i, p in enumerate(v))
            return t(v)

        def figure(v):
            if v == int(v) and abs(v) < 1e15:
                return '%d' % v
            if numbers == 'E' or abs(v) >= 1e21 or abs(v) < 1e-4:
                digits, power = ('%.16e' % v if numbers != '15' else '%.14e' % v).split('e')
                digits = digits.rstrip('0').rstrip('.')
                return '%sE%d' % (digits, int(power))
            return '%.17g' % v if numbers == '17' else '%.15g' % v

        def cell(y, x, c):
            v, f = c.value, ''
            head = '<c r="%s%d"%s' % (letters(x), y, ' s="%d"' % c.style if c.style else '')
            if isinstance(v, Formula):
                f, v = '<f%s>%s</f>' % (' t="array" ref="%s"' % v.area if v.area else '', escape(v.text)), v.result
                if v is None:
                    return head + '>%s</c>' % f
                if isinstance(v, str) and not isinstance(v, (Err, Iso)):
                    return head + ' t="str">%s<v>%s</v></c>' % (f, text_out(v))
            if v is None:
                return head + '/>'
            if isinstance(v, bool):
                return head + ' t="b">%s<v>%d</v></c>' % (f, v)
            if isinstance(v, Err):
                return head + ' t="e">%s<v>%s</v></c>' % (f, escape(v))
            if isinstance(v, Iso):
                return head + ' t="d">%s<v>%s</v></c>' % (f, v)
            if isinstance(v, float):
                return head + '>%s<v>%s</v></c>' % (f, figure(v))
            uses[0] += 1
            used.add(v)
            return head + ' t="s"><v>%s</v></c>' % (('\0%d\0' % table.setdefault(v, len(table))))

        pages = []
        for s in self.sheets:
            lines, last = [], max([y for y, r in enumerate(s.rows, 1) if r] or [1])
            block = collections.defaultdict(lambda: [16385, 0])     # Excel counts "spans" for sixteen rows together
            for y, row in enumerate(s.rows, 1):
                if row:
                    b = block[(y - 1) // 16]
                    b[0], b[1] = min(b[0], min(row)), max(b[1], max(row))
            for y, row in enumerate(s.rows, 1):
                if row or y in s.hidden:
                    spans = ' spans="%d:%d"' % tuple(block[(y - 1) // 16]) if row else ''
                    lines.append('<row r="%d"%s%s x14ac:dyDescent="0.2">%s</row>' % (
                        y, spans, ' hidden="1"' if y in s.hidden else '', ''.join(cell(y, x, row[x]) for x in sorted(row))))
            wide = max([max(r) for r in s.rows if r] or [1])
            real = frame['xl/worksheets/sheet1.xml']
            columns = []
            for n, w, st in s.columns:                              # neighbours with the same width and form are one <col>
                hidden = ' hidden="1"' if n in s.hidden_columns else ''
                if columns and columns[-1][1] == n - 1 and columns[-1][2:] == [w, st, hidden]:
                    columns[-1][1] = n
                else:
                    columns.append([n, n, w, st, hidden])
            pages.append(real[:real.index('<dimension')] + '<dimension ref="%s"/>' % (
                'A1:%s%d' % (letters(wide), last) if (wide, last) != (1, 1) else 'A1') + s.frame +
                re.search('<sheetFormatPr[^>]*/>', real).group(0) +
                ('<cols>%s</cols>' % ''.join('<col min="%d" max="%d" width="%s" style="%d"%s customWidth="1"/>' % tuple(c) for c in columns)
                 if columns else '') + '<sheetData>%s</sheetData>' % ''.join(lines) +
                ('<autoFilter ref="%s"/>' % s.filter if s.filter else '') +
                ('<sortState ref="A%d:%s%d" xmlns:xlrd2="http://schemas.microsoft.com/office/spreadsheetml/2017/richdata2"><sortCondition '
                 'ref="%s1"/></sortState>' % (s.sorted[0], letters(wide), s.sorted[1], letters(s.sorted[2])) if s.sorted else '') +
                ('<mergeCells count="%d">%s</mergeCells>' % (len(s.merged), ''.join('<mergeCell ref="%s"/>' % a for a in s.merged)) if s.merged else '') +
                re.search('<pageMargins[^>]*/>', real).group(0) +
                ('<ignoredErrors><ignoredError sqref="%s" numberStoredAsText="1"/></ignoredErrors>' % s.ignored if s.ignored else '') +
                ('<tableParts count="1"><tablePart r:id="rId1"/></tableParts>' if s.table else '') + '</worksheet>')
        # strings that nobody uses any more are dropped, the others keep their order
        order = [s for s in table if s in used]
        new = {table[s]: i for i, s in enumerate(order)}
        pages = [re.sub('\0([0-9]+)\0', lambda m: str(new[int(m.group(1))]), p) for p in pages]
        real = frame['xl/sharedStrings.xml']
        strings = re.match(r'(.*?<sst [^>]*?) count=', real, re.S).group(1) + ' count="%d" uniqueCount="%d">' % (uses[0], len(order)) + ''.join(
            '<si>%s</si>' % item(s) for s in order) + '</sst>'

        real = frame['xl/styles.xml']
        styles = real.replace(re.search('<cellXfs.*?</cellXfs>', real, re.S).group(0), '<cellXfs count="%d">%s</cellXfs>' % (len(self.xfs), ''.join(self.xfs)))
        styles = re.sub('<numFmts.*?</numFmts>', '', styles)
        if self.forms:
            styles = styles.replace('<fonts ', '<numFmts count="%d">%s</numFmts><fonts ' % (len(self.forms), ''.join(
                '<numFmt numFmtId="%d" formatCode="%s"/>' % (i, escape(f, {'"': '&quot;'})) for i, f in sorted(self.forms.items()))), 1)

        quoted = lambda n: "'%s'" % n.replace("'", "''") if re.search(r'\W|\A[0-9]', n) else n
        area = lambda sheet, x: '%s!%s' % (escape(quoted(sheet.name)), '$%s:$%s' % (letters(x), letters(x)) if x else '#REF!') if sheet in self.sheets else '#REF!'
        lines = [(n, 0, '<definedName name="%s" hidden="1">%s</definedName>' % (n, area(s, x))) for n, (s, x) in self.names.items()]
        lines += [(n, 1, '<definedName name="%s" localSheetId="%d" hidden="1">%s</definedName>' % (n, i, area(s, x))) for n, i, s, x in self.local_names]
        lines = ''.join(l for _, _, l in sorted(lines, key=lambda l: (l[0], l[1]))) if names else ''
        book = frame['xl/workbook.xml']
        book = re.sub('<sheets>.*</sheets>', lambda m: '<sheets>%s</sheets>' % ''.join('<sheet name="%s" sheetId="%d" r:id="rId%d"/>' % (
            escape(s.name, {'"': '&quot;'}), i, i) for i, s in enumerate(self.sheets, 1)), book)
        book = re.sub('<definedNames>.*</definedNames>', lambda m: '<definedNames>%s</definedNames>' % lines if lines else '', book, flags=re.S)
        if epoch1904:
            book = book.replace('<workbookPr ', '<workbookPr date1904="1" ')
        if self.manual:
            book = book.replace('<calcPr calcId="0"/>', '<calcPr calcId="191029" calcMode="manual"%s/>' % (' calcOnSave="0"' if self.stale else ''))

        n = len(self.sheets)
        kind = 'http://schemas.openxmlformats.org/officeDocument/2006/relationships/'
        rels = frame['xl/_rels/workbook.xml.rels']
        rels = rels[:rels.index('<Relationship ')] + ''.join('<Relationship Id="rId%d" Type="%s" Target="%s"/>' % r for r in sorted(
            [(i, kind + 'worksheet', 'worksheets/sheet%d.xml' % i) for i in range(1, n + 1)] +
            [(n + 1, kind + 'theme', 'theme/theme1.xml'), (n + 2, kind + 'styles', 'styles.xml'), (n + 3, kind + 'sharedStrings', 'sharedStrings.xml')],
            key=lambda r: ((r[0] - 1) // 3, -r[0]))) + '</Relationships>'     # Excel writes them in threes, backwards
        types = frame['[Content_Types].xml'].replace('<Override PartName="/xl/theme', ''.join(
            '<Override PartName="/xl/worksheets/sheet%d.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>' % i
            for i in range(2, n + 1)) + '<Override PartName="/xl/theme')
        out = collections.OrderedDict([
            ('[Content_Types].xml', types), ('_rels/.rels', frame['_rels/.rels']), ('xl/workbook.xml', book), ('xl/_rels/workbook.xml.rels', rels)])
        for i, page in enumerate(pages, 1):
            out['xl/worksheets/sheet%d.xml' % i] = page
            if self.sheets[i - 1].table:                            # Format as Table (from knowledge, not measured)
                self._table_parts(out, i)
        out.update([('xl/theme/theme1.xml', frame['xl/theme/theme1.xml']), ('xl/styles.xml', styles), ('xl/sharedStrings.xml', strings),
                    ('docProps/core.xml', frame['docProps/core.xml']), ('docProps/app.xml', frame['docProps/app.xml'])])
        if strict:                                                  # "Strict Open XML Spreadsheet" in the Save As window
            for name in out:
                for a, b in (('http://schemas.openxmlformats.org/spreadsheetml/2006/main', 'http://purl.oclc.org/ooxml/spreadsheetml/main'),
                             ('http://schemas.openxmlformats.org/officeDocument/2006/relationships', 'http://purl.oclc.org/ooxml/officeDocument/relationships')):
                    out[name] = out[name].replace(a, b)
            out['xl/workbook.xml'] = out['xl/workbook.xml'].replace('<workbookPr ', '<workbookPr dateCompatibility="0" ')
        return out

    def _table_parts(self, out, number):
        sheet = self.sheets[number - 1]
        wide, names = max(sheet.rows[0]), [str(sheet.value(1, x) or '') for x in range(1, max(sheet.rows[0]) + 1)]
        out['xl/worksheets/_rels/sheet%d.xml.rels' % number] = (
            '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/'
            'relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/table" '
            'Target="../tables/table1.xml"/></Relationships>')
        area = 'A1:%s%d' % (letters(wide), len(sheet.rows))
        out['xl/tables/table1.xml'] = (
            '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n<table xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" '
            'id="1" name="Table1" displayName="Table1" ref="%s" totalsRowShown="0"><autoFilter ref="%s"/><tableColumns count="%d">%s</tableColumns>'
            '<tableStyleInfo name="TableStyleMedium2" showFirstColumn="0" showLastColumn="0" showRowStripes="1" showColumnStripes="0"/></table>' % (
                area, area, wide, ''.join('<tableColumn id="%d" name="%s"/>' % (i, escape(n, {'"': '&quot;'})) for i, n in enumerate(names, 1))))
        out['[Content_Types].xml'] = out['[Content_Types].xml'].replace(
            '</Types>', '<Override PartName="/xl/tables/table1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.table+xml"/></Types>')

    def bytes(self, **how):
        return pack(self.parts(**how))


def pack(parts, level=9):
    out = io.BytesIO()
    with zipfile.ZipFile(out, 'w', zipfile.ZIP_DEFLATED, compresslevel=level) as z:
        for name, content in parts.items():
            info = zipfile.ZipInfo(name, (2026, 12, 24, 12, 0, 0))
            info.compress_type = zipfile.ZIP_DEFLATED
            z.writestr(info, content if isinstance(content, bytes) else content.encode('utf-8'))
    return out.getvalue()


def undo_xml(s):
    return s.replace('&lt;', '<').replace('&gt;', '>').replace('&quot;', '"').replace('&amp;', '&')


def undo_text(s):
    return re.sub('_x([0-9A-Fa-f]{4})_', lambda m: chr(int(m.group(1), 16)), undo_xml(s))


def text_out(s, line_break='\r\n'):
    """The real Excel for Mac writes a line break inside a cell as the two raw bytes CR LF. An XML reader must make one LF of them."""
    s = re.sub('(?=_x[0-9A-Fa-f]{4}_)', '_x005F', s)
    return escape(re.sub('[\x00-\x08\x0b-\x1f\ufffe\uffff]', lambda m: '_x%04X_' % ord(m.group()), s)).replace('\n', line_break)


MONTHS = 'jan feb mar apr may jun jul aug sep oct nov dec'.split()


def understand(typed):
    """What the English (US) Excel holds after typing this into a cell that is not text -> (value, number form or None)"""
    t = typed.strip()
    m = re.match(r'([+-]?)([$]?)([0-9]{1,3}(?:,[0-9]{3})+|[0-9]*)(\.[0-9]*)?(?:[eE]([+-]?[0-9]+))?(%?)\Z', t)
    if m and (m.group(3) or len(m.group(4) or '') > 1):
        sign, money, whole, part, power, percent = m.groups()
        digits = whole.replace(',', '') + (part or '')
        kept = keep_15(digits)
        value = float(sign + kept + ('e' + power if power else ''))
        value = value / 100 if percent else value
        form = ('0.00%' if part else '0%') if percent else '$#,##0.00' if money else '#,##0.00' if ',' in whole else '0.00E+00' if power else None
        return value, form
    m = re.match(r'([0-9]{4})-([0-9]{1,2})-([0-9]{1,2})\Z', t)
    if m:
        return serial(*map(int, m.groups())), 'm/d/yy'
    m = re.match(r'([0-9]{1,2})[/-]([0-9]{1,2})(?:[/-]([0-9]{4}))?\Z', t)
    if m and 1 <= int(m.group(1)) <= 12 and 1 <= int(m.group(2)) <= 28:
        return serial(int(m.group(3) or 2026), int(m.group(1)), int(m.group(2))), 'm/d/yy' if m.group(3) else 'd-mmm'
    m = re.match(r'([A-Za-z]{3,9}) ?-?([0-9]{1,2})\Z', t)
    if m and m.group(1)[:3].lower() in MONTHS:
        return serial(2026, MONTHS.index(m.group(1)[:3].lower()) + 1, int(m.group(2)) or 1), 'd-mmm'
    m = re.match(r'([0-9]{1,2}):([0-9]{2})\Z', t)
    if m:
        return (int(m.group(1)) * 60 + int(m.group(2))) / 1440, 'h:mm'
    if t.upper() in ('TRUE', 'FALSE'):
        return t.upper() == 'TRUE', None
    if re.match(r'#(N/A|DIV/0!|REF!|VALUE!|NAME\?|NUM!|NULL!)\Z', t):
        return Err(t), None
    return typed, None


def keep_15(digits):
    """Excel keeps 15 digits of a typed number, the others become 0"""
    out, seen = '', 0
    for ch in digits:
        if ch == '.':
            out += ch
            continue
        if seen or ch != '0':
            seen += 1
        out += ch if seen <= 15 else '0'
    return out
