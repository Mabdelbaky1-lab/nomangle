#!/usr/bin/env python3
"""odd_books.py: workbooks that Excel does not write, or writes rarely. Each one is read right or refused, never guessed.

    python3 odd_books.py        runs all and shows every one with another verdict"""
import io
import os
import struct
import sys
import warnings
import zipfile
import zlib

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import nomangle_core as core  # noqa: E402

CSV = b'no,name,price\r\n100001,Example One,12.50\r\n100002,"Example, Two",0.99\r\n'
SHEET, STRINGS, BOOK, RELS, STYLES = ('xl/worksheets/sheet1.xml', 'xl/sharedStrings.xml', 'xl/workbook.xml',
                                      'xl/_rels/workbook.xml.rels', 'xl/styles.xml')
MAIN, STRICT = 'http://schemas.openxmlformats.org/spreadsheetml/2006/main', 'http://purl.oclc.org/ooxml/spreadsheetml/main'


def parts():
    with zipfile.ZipFile(io.BytesIO(core.workbook_bytes(core.Table(CSV), 'orders'))) as z:
        return {i.filename: z.read(i) for i in z.infolist()}


def packed(files, method=zipfile.ZIP_DEFLATED):
    out = io.BytesIO()
    with warnings.catch_warnings(), zipfile.ZipFile(out, 'w') as z:
        warnings.simplefilter('ignore')                             # two parts with one name: that is what we want
        for name, data in files:
            info = zipfile.ZipInfo(name, (2026, 1, 1, 0, 0, 0))
            info.compress_type = method
            z.writestr(info, data)
    return out.getvalue()


def book(*edits, method=zipfile.ZIP_DEFLATED):
    """edits: (part, old text, new text). The old text must be there"""
    files = parts()
    for part, old, new in edits:
        old, new = (x.encode() if isinstance(x, str) else x for x in (old, new))
        assert old in files[part], (part, old)
        files[part] = files[part].replace(old, new)
    return packed(files.items(), method)


def without(*names):
    return packed([(k, v) for k, v in parts().items() if k not in names])


def more(name, data):
    return packed(list(parts().items()) + [(name, data)])


PRICE = '<c r="C2" s="3"><v>12.5</v></c>'
NAME = '<c r="B2" s="2" t="s"><v>3</v></c>'
ONE = '<si><t>Example One</t></si>'


def price(cell):
    return book((SHEET, PRICE, cell))


def name(cell):
    return book((SHEET, NAME, cell))


def text(si):
    return book((STRINGS, ONE, si))


def patched(data, at, new):
    return data[:at] + new + data[at + len(new):]


def lying():
    """The head of the file says that a part is small. It is not"""
    data = book()
    at = data.index(b'PK\x01\x02')
    while data[at + 46:at + 46 + len(SHEET)] != SHEET.encode():
        at = data.index(b'PK\x01\x02', at + 4)
    return patched(data, at + 24, struct.pack('<I', 100))


def locked():
    data = book()
    at = data.index(b'PK\x01\x02')
    out = data
    while at >= 0:
        out = patched(out, at + 8, struct.pack('<H', struct.unpack('<H', out[at + 8:at + 10])[0] | 1))
        at = data.find(b'PK\x01\x02', at + 4)
    return out


# name, workbook, verdict (same / changed old -> new / the code of a refusal), why, limits
BOOKS = [
    ('as NoMangle writes it', book, 'same', 'the plain case'),
    ('not packed', lambda: book(method=zipfile.ZIP_STORED), 'same', 'allowed'),
    ('no cell numbers', lambda: book((SHEET, ' r="A2"', ''), (SHEET, ' r="B2"', ''), (SHEET, ' r="C2"', ''), (SHEET, '<row r="2">', '<row>')),
     'same', 'r may be missing: the next place counts'),
    ('strict form', lambda: packed([(k, v.replace(MAIN.encode(), STRICT.encode()).replace(
        b'http://schemas.openxmlformats.org/officeDocument/2006/relationships', b'http://purl.oclc.org/ooxml/officeDocument/relationships'))
        for k, v in parts().items()]), 'same', '"Strict Open XML Spreadsheet" in the list of file types of Excel'),
    ('names with a prefix', lambda: book((SHEET, '<', '<x:'), (SHEET, '<x:/', '</x:'), (SHEET, '<x:?xml', '<?xml'), (SHEET, 'xmlns="', 'xmlns:x="')),
     'same', '<x:c> is <c>'),
    ('text inside the cell', lambda: name('<c r="B2" s="2" t="inlineStr"><is><t>Example One</t></is></c>'), 'same', 'Excel reads this form, other programs write it'),
    ('text in the cell as result', lambda: name('<c r="B2" s="2" t="str"><v>Example One</v></c>'), 'same', 'a saved result without its formula'),
    ('partly bold', lambda: text('<si><r><t>Exam</t></r><r><rPr><b/></rPr><t>ple One</t></r></si>'), 'same', 'several runs are one text'),
    ('reading aid', lambda: text('<si><t>Example One</t><rPh sb="0" eb="1"><t>EGUZAMPURU</t></rPh><phoneticPr fontId="1"/></si>'), 'same',
     'Japanese Excel saves how a word is read. It is no part of the text'),
    ('escaped letters', lambda: text('<si><t>Example_x0020_One</t></si>'), 'same', '_x0020_ is a space'),
    ('a real _x0020_', lambda: text('<si><t>Example_x005F_x0020_One</t></si>'), 'changed Example One -> Example_x0020_One', '_x005F_ is the underscore'),
    ('two halves of a letter', lambda: text('<si><t>_xD83D__xDE00_</t></si>'), 'changed Example One -> \U0001F600', 'one letter outside the first 65,536'),
    ('half a letter', lambda: text('<si><t>a_xD83D_b</t></si>'), 'changed Example One -> a\ufffdb', 'the replacement character, as every reader shows it'),
    ('spaces kept', lambda: text('<si><t xml:space="preserve"> Example One </t></si>'), 'changed Example One ->  Example One ', 'spaces belong to the text'),
    ('line break CR LF in the XML', lambda: text('<si><t>Example\r\nOne</t></si>'), 'changed Example One -> Example\nOne', 'Excel for Mac writes it so. XML makes LF of it'),
    ('signs with names', lambda: text('<si><t>A &amp; B &lt;C&gt; &#65; &#x628;</t></si>'), 'changed Example One -> A & B <C> A \u0628', 'a reader gives this text in pieces'),
    ('number with E', lambda: price('<c r="C2" s="3"><v>1.25E+1</v></c>'), 'same', '1.25E+1 is 12.5'),
    ('number with 17 digits', lambda: price('<c r="C2" s="3"><v>12.500000000000002</v></c>'), 'same',
     'a calculated 12.5. Excel shows 15 digits, and so many are written: 12.50'),
    ('spaces around a number', lambda: price('<c r="C2" s="3"><v> 12.5 </v></c>'), 'same', 'white space around a number says nothing'),
    ('minus zero', lambda: price('<c r="C2" s="3"><v>-0</v></c>'), 'changed 12.50 -> 0.00', 'a calculated zero can have a sign. In a CSV it has none'),
    ('the largest number of a computer', lambda: price('<c r="C2" s="3"><v>1.7976931348623157E+308</v></c>'), 'asked long', ''),
    ('a day with 300 digits', lambda: book((SHEET, PRICE, PRICE.replace('12.5', '1E300')), (STYLES, 'numFmtId="2"', 'numFmtId="14"')), 'asked long', 'no reader may stop at it'),
    ('empty value', lambda: price('<c r="C2" s="3"><v></v></c>'), 'changed 12.50 -> ', 'an empty cell'),
    ('only a form', lambda: price('<c r="C2" s="3"/>'), 'changed 12.50 -> ', 'an empty cell'),
    ('text type without a text', lambda: name('<c r="B2" s="2" t="s"/>'), 'changed Example One -> ', 'an empty cell'),
    ('formula', lambda: price('<c r="C2" s="3"><f>12+0.5</f><v>12.5</v></c>'), 'same', 'the result is the old value'),
    ('formula for many cells', lambda: price('<c r="C2" s="3"><f t="shared" si="0"/><v>13.5</v></c>'), 'changed 12.50 -> 13.50', 'only the result counts'),
    ('formula that fills three cells', lambda: price('<c r="C2" s="3" cm="1"><f t="array" ref="C2:C4">A2:A4*13.5</f><v>13.5</v></c>'), 'changed 12.50 -> 13.50', 'C3 and C4 are results too, and have no formula in the file'),
    ('formula that fills a wrong place', lambda: price('<c r="C2" s="3"><f t="array" ref="C2:nowhere">A2*13.5</f><v>13.5</v></c>'), 'broken', ''),
    ('formula without a result', lambda: price('<c r="C2" s="3"><f>12+0.5</f></c>'), 'asked no-result', 'a program without a calculator saved the workbook'),
    ('error as text', lambda: price('<c r="C2" s="3" t="e"><v>#REF!</v></c>'), 'asked error', ''),
    ('new kind of error', lambda: price('<c r="C2" s="3" t="e"><v>#PYTHON!</v></c>'), 'asked error', 'errors get new names from time to time'),
    ('date as text', lambda: price('<c r="C2" s="3" t="d"><v>2026-12-24</v></c>'), 'asked date', 'only the strict form has this kind'),
    ('no list of texts', lambda: without(STRINGS), 'broken', 'cells point to it'),
    ('no list of texts, and none used', lambda: packed([(k, v if k != SHEET else v[:v.index(b'<sheetData>')] + b'<sheetData/></worksheet>') for k, v in parts().items() if k != STRINGS]),
     'sheet-empty', 'the missing part is no problem, the empty sheet is'),
    ('no styles', lambda: without(STYLES), 'broken', 'style 3 is not there'),
    ('no sheet part', lambda: without(SHEET), 'broken', ''),
    ('no workbook part', lambda: without(BOOK), 'not-xlsx', 'a .docx or another packed file'),
    ('a workbook of the old kind', lambda: b'\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1' + bytes(504), 'not-xlsx', '.xls, or an .xlsx with a password'),
    ('a password in the packed file', locked, 'not-xlsx', ''),
    ('nothing', lambda: b'', 'not-complete', 'Excel starts with an empty file'),
    ('half a file', lambda: book()[:1500], 'not-complete', 'Excel is still writing'),
    ('no packed file at all', lambda: CSV, 'not-complete', ''),
    ('one letter wrong', lambda: patched(book(), book().index(b'PK\x03\x04', 2000) + 60, b'\0\0\0\0'), 'broken', 'the checksum of a part does not fit'),
    ('a lie about the size', lying, 'broken', 'the part is longer than the file says'),
    ('two parts with one name', lambda: more('XL/Worksheets/Sheet1.xml', parts()[SHEET]), 'broken', 'two readers could take different ones'),
    ('two parts with exactly the same name', lambda: more(SHEET, parts()[SHEET].replace(b'12.5', b'99')), 'broken', 'a reader that keeps the parts by name sees only the last one'),
    ('another name in front of a part than in the list at the end', lambda: patched(book(), book().index(SHEET.encode()) + len('xl/worksheets/sheet'), b'2'), 'broken', ''),
    ('packed in another way', lambda: book(method=zipfile.ZIP_BZIP2), 'broken', 'Excel uses only "stored" and "deflated"'),
    ('cut XML', lambda: packed([(k, v[:-30] if k == SHEET else v) for k, v in parts().items()]), 'broken', ''),
    ('XML that ends behind a row', lambda: packed([(k, v[:v.index(b'</row>', v.index(b'<row r="2"')) + 6] if k == SHEET else v) for k, v in parts().items()]), 'broken',
     'a reader in steps sees only the end of the file, and row 3 is lost without a word'),
    ('something behind the last end', lambda: book((SHEET, '</worksheet>', '</worksheet><worksheet/>')), 'broken', ''),
    ('a text behind the last end', lambda: book((SHEET, '</worksheet>', '</worksheet>99')), 'broken', ''),
    ('an end that does not fit', lambda: price('<c r="C2" s="3"><v>12.5</f></c>'), 'broken', ''),
    ('the same attribute twice', lambda: price('<c r="C2" s="3" s="2"><v>12.5</v></c>'), 'broken', 'which one?'),
    ('the same attribute twice, in an element that nobody needs', lambda: book((SHEET, '<sheetFormatPr ', '<sheetFormatPr x="1" x="2" ')), 'broken',
     'some readers tell it only when somebody asks for the attributes'),
    ('the sign < in an attribute', lambda: price('<c r="C2" s="3" x="a<b"><v>12.5</v></c>'), 'broken', ''),
    ('a name that begins with a digit', lambda: price('<c r="C2" s="3" 7x="1"><v>12.5</v></c>'), 'broken', ''),
    ('a control character as it is', lambda: text(b'<si><t>Example\x01 One</t></si>'), 'broken', 'Excel writes _x0001_'),
    ('half a letter as a number', lambda: text('<si><t>Example &#xD83D;</t></si>'), 'broken', ''),
    ('the end of a raw text without its beginning', lambda: text('<si><t>Example ]]> One</t></si>'), 'broken', ''),
    ('XML with a list of names', lambda: book((STRINGS, '<sst ', '<!DOCTYPE sst [<!ENTITY a "Example One"><!ENTITY b "&a;&a;&a;&a;">]><sst ')), 'broken', 'the way to a bomb of a few bytes'),
    ('a file from outside', lambda: book((STRINGS, '<sst ', '<!DOCTYPE sst [<!ENTITY a SYSTEM "file:///etc/hosts">]><sst '), (STRINGS, ONE, '<si><t>&a;</t></si>')), 'broken', ''),
    ('a comment in a number', lambda: price('<c r="C2" s="3"><v>1<!-- -->2.5</v></c>'), 'broken', 'a reader in pieces would see 1 or 2.5'),
    ('raw text in the XML', lambda: text('<si><t>Example <![CDATA[Two]]></t></si>'), 'broken', 'Excel does not write CDATA'),
    ('a name that nobody knows', lambda: text('<si><t>Example &one;</t></si>'), 'broken', ''),
    ('another alphabet', lambda: packed([(k, v.decode().replace('UTF-8', 'UTF-16').encode('utf-16') if k == STRINGS else v) for k, v in parts().items()]), 'broken', 'Excel writes UTF-8'),
    ('letters that are no UTF-8', lambda: text(b'<si><t>Example \xe9</t></si>'), 'broken', ''),
    ('another language', lambda: book((SHEET, MAIN, 'http://example.com/other')), 'broken', 'no spreadsheet'),
    ('text number too high', lambda: name('<c r="B2" s="2" t="s"><v>9999</v></c>'), 'broken', ''),
    ('text number below zero', lambda: name('<c r="B2" s="2" t="s"><v>-1</v></c>'), 'broken', 'Python would take the last text'),
    ('text number with a sign', lambda: name('<c r="B2" s="2" t="s"><v>+3</v></c>'), 'broken', ''),
    ('style number too high', lambda: price('<c r="C2" s="99"><v>12.5</v></c>'), 'broken', 'nobody knows if it is a date'),
    ('number with an underscore', lambda: price('<c r="C2" s="3"><v>1_2.5</v></c>'), 'broken', 'Python would read 12.5'),
    ('no number', lambda: price('<c r="C2" s="3"><v>nan</v></c>'), 'broken', 'Rust and Python both read nan'),
    ('without end', lambda: price('<c r="C2" s="3"><v>1E999</v></c>'), 'broken', ''),
    ('decimal comma', lambda: price('<c r="C2" s="3"><v>12,5</v></c>'), 'broken', 'the file format knows only the point'),
    ('unknown kind of cell', lambda: price('<c r="C2" s="3" t="z"><v>12.5</v></c>'), 'broken', ''),
    ('neither true nor false', lambda: price('<c r="C2" s="3" t="b"><v>2</v></c>'), 'broken', ''),
    ('two values', lambda: price('<c r="C2" s="3"><v>12.5</v><v>99</v></c>'), 'broken', 'which one?'),
    ('an element in a value', lambda: price('<c r="C2" s="3"><v>12<x/>.5</v></c>'), 'broken', ''),
    ('a text beside the value', lambda: price('<c r="C2" s="3">99<v>12.5</v></c>'), 'broken', ''),
    ('a space that nobody sees beside the value', lambda: price('<c r="C2" s="3">\u00a0<v>12.5</v></c>'), 'broken', 'only space, tab and line ends say nothing there'),
    ('a sign that XML does not have', lambda: text('<si><t>Example&#0; Two</t></si>'), 'broken', ''),
    ('a prefix that nobody declared', lambda: price('<c r="C2" s="3" y:z="1"><v>12.5</v></c>'), 'broken', 'no correct XML'),
    ('an element in a text', lambda: text('<si><t>Example<b/> Two</t></si>'), 'broken', ''),
    ('a cell from another namespace', lambda: price('<x:c xmlns:x="urn:x" r="C2" s="3"><v>13.5</v></x:c>'), 'broken', 'it only looks like a cell'),
    ('a value from another namespace', lambda: price('<c r="C2" s="3"><x:v xmlns:x="urn:x">13.5</x:v></c>'), 'broken', ''),
    ('a text without a namespace', lambda: text('<si xmlns=""><t>Example One</t></si>'), 'broken', ''),
    ('a text between two rows', lambda: book((SHEET, '<row r="3">', '99<row r="3">')), 'broken', 'nobody knows what it says'),
    ('a text beside a text', lambda: text('<si>new <t>Example One</t></si>'), 'broken', ''),
    ('two texts in one', lambda: text('<si><t>Example</t><t> One</t></si>'), 'broken', 'Excel writes one text, or runs'),
    ('a text and runs', lambda: text('<si><t>Example</t><r><t> One</t></r></si>'), 'broken', ''),
    ('an unknown element beside a text', lambda: text('<si><t>Example One</t><x/></si>'), 'broken', 'perhaps it is a part of the text'),
    ('an unknown element between the texts', lambda: book((STRINGS, ONE, '<x/>' + ONE)), 'broken', 'cells count the texts, and all behind it would be others'),
    ('an unknown element between the cell forms', lambda: book((STYLES, '<xf numFmtId="49" fontId="0"', '<x/><xf numFmtId="49" fontId="0"')), 'broken', 'cells count the forms too'),
    ('a number form in a wrapping that we do not know', lambda: book((SHEET, PRICE, PRICE.replace('12.5', '13.5')), (STYLES, 'numFmtId="2"', 'numFmtId="164"'), (
        STYLES, '<fonts ', '<numFmts count="1"><x:new xmlns:x="urn:x"><numFmt numFmtId="164" formatCode="0.00"/></x:new></numFmts><fonts ')), 'asked form', 'an unknown form is asked, not refused'),
    ('an extension behind the cells of a row', lambda: price(PRICE + '<extLst><ext uri="{0}"/></extLst>'), 'same', 'allowed there, and never a value'),
    ('a chart in front', lambda: book((BOOK, '<sheet name', '<sheet name="Chart1" sheetId="9" r:id="rId9"/><sheet name'), (
        RELS, '<Relationship Id="rId1"', '<Relationship Id="rId9" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/chartsheet" Target="chartsheets/sheet1.xml"/>'
        '<Relationship Id="rId1"')), 'same', 'a sheet with only a chart has no cells'),
    ('the same cell twice', lambda: price(PRICE + '<c r="C2" s="3"><v>99</v></c>'), 'broken', 'which one?'),
    ('cells in the wrong order', lambda: book((SHEET, NAME + PRICE, PRICE + NAME)), 'broken', ''),
    ('a cell with an empty place', lambda: price('<c r="" s="3"><v>12.5</v></c>'), 'broken', 'no place at all is allowed, an empty one is not'),
    ('a cell of another row', lambda: price('<c r="C3" s="3"><v>12.5</v></c>'), 'broken', ''),
    ('small letters', lambda: price('<c r="c2" s="3"><v>12.5</v></c>'), 'broken', 'Excel writes C2'),
    ('the same row twice', lambda: book((SHEET, '<row r="3">', '<row r="2">'), (SHEET, 'A3', 'A2'), (SHEET, 'B3', 'B2'), (SHEET, 'C3', 'C2')), 'broken', ''),
    ('row 0', lambda: book((SHEET, '<row r="1">', '<row r="0">')), 'broken', ''),
    ('row 5,000,000', lambda: book((SHEET, '<row r="3">', '<row r="5000000">')), 'broken', 'the trial needed 61 seconds and 4 GB for this one'),
    ('a row number with 40 digits', lambda: book((SHEET, '<row r="3">', '<row r="%s">' % ('9' * 40))), 'broken', ''),
    ('column 16,385', lambda: price('<c r="XFE2" s="3"><v>12.5</v></c>'), 'broken', 'the last column is XFD'),
    ('two tables of cells', lambda: book((SHEET, '</sheetData>', '</sheetData><sheetData><row r="9"><c r="A9"><v>1</v></c></row></sheetData>')), 'broken', ''),
    ('a sheet from outside', lambda: book((RELS, 'Target="worksheets/sheet1.xml"', 'Target="http://example.com/a.xml" TargetMode="External"')), 'sheet-gone', 'nothing is loaded from a network'),
    ('a sheet above the packed file', lambda: book((RELS, 'worksheets/sheet1.xml', '../../../../etc/hosts')), 'broken', 'only names inside the packed file count'),
    ('a sheet with a full name', lambda: book((RELS, 'worksheets/sheet1.xml', '/xl/worksheets/sheet1.xml')), 'same', 'other programs write it so'),
    ('a bomb', lambda: packed([(k, v.replace(b'<sst ', b' ' * 3000000 + b'<sst ') if k == STRINGS else v) for k, v in parts().items()]), 'too-large',
     '3 MB of spaces in a few kB. The limit is 2 GB, here 1 MB', {'unpacked': 1000000}),
    ('many parts', lambda: packed(list(parts().items()) + [('a%d' % n, b'') for n in range(20)]), 'too-large', 'the limit is 10,000, here 20', {'parts': 20}),
    ('a long text', lambda: text('<si><t>%s</t></si>' % ('a' * 5000)), 'too-large', 'the limit is 1,048,576 letters, here 1,000', {'string': 1000}),
    ('many cells', book, 'too-large', 'the limit is 30,000,000, here 5', {'cells': 5}),
    ('marks of another CSV', lambda: book((BOOK, '_nm_' + core.Table(CSV).sha256[:8], '_nm_00000000')), 'other-file', 'a workbook of yesterday'),
    ('marks as in the trial', lambda: book((BOOK, '_nm_%s_' % core.Table(CSV).sha256[:8], '_nm_')), 'same', 'names without a fingerprint'),
    ('no marks, right titles', lambda: book((BOOK, '_nm_', 'other_')), 'same', 'the only sheet with exactly the same titles'),
    ('no marks, other titles', lambda: book((BOOK, '_nm_', 'other_'), (STRINGS, '<t>name</t>', '<t>names</t>')), 'sheet-unknown', ''),
    ('one mark missing', lambda: book((BOOK, "<definedName name=\"_nm_%s_c00003\" hidden=\"1\">'orders'!$C:$C</definedName>" % core.Table(CSV).sha256[:8], '')), 'marks-broken', ''),
    ('two marks on one column', lambda: book((BOOK, '$C:$C', '$B:$B')), 'marks-broken', ''),
    ('a mark on two columns', lambda: book((BOOK, '$C:$C', '$C:$D')), 'marks-broken', ''),
    ('a mark on a part of a column', lambda: book((BOOK, '$C:$C', '$C$2:$C$3')), 'marks-broken', 'a mark is always a whole column'),
    ('a mark without its end', lambda: book((BOOK, '$C:$C', '$C')), 'marks-broken', ''),
    ('a mark on all rows of a column', lambda: book((BOOK, '$C:$C', '$C$1:$C$1048576')), 'same', 'the same place, as other programs write it'),
    ('an element in a mark', lambda: book((BOOK, '$C:$C', '$C:<x/>$C')), 'broken', ''),
    ('the sheet has another name', lambda: book((BOOK, 'orders', 'Table 1')), 'same', 'the marks follow the sheet'),
    ('the sheet has the name of an error', lambda: book((BOOK, 'orders', '#REF!')), 'same', "'#REF!'!$A:$A is a sheet, #REF!$A:$A is a deleted one"),
    ('two lists of texts', lambda: packed([(k, v.replace(b'</Relationships>', b'<Relationship Id="rId99" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/sharedStrings" Target="more.xml"/></Relationships>')
                                                 if k == RELS else v) for k, v in parts().items()] + [('xl/more.xml', parts()[STRINGS].replace(b'Example One', b'Example Two'))]), 'broken', 'which one counts would be a guess'),
    ('two lists of forms', lambda: packed([(k, v.replace(b'</Relationships>', b'<Relationship Id="rId99" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="more.xml"/></Relationships>')
                                                 if k == RELS else v) for k, v in parts().items()] + [('xl/more.xml', parts()[STYLES])]), 'broken', ''),
    ('a sheet without a name', lambda: book((BOOK, '<sheet name="orders"', '<sheet')), 'broken', ''),
]
LIMITS = {'unpacked': 'MAX_UNPACKED', 'parts': 'MAX_PARTS', 'string': 'MAX_STRING', 'cells': 'MAX_CELLS'}


def run(entry):
    """-> (workbook bytes, Result or Refused, verdict)"""
    data, limits = entry[1](), entry[4] if len(entry) > 4 else {}
    before = {k: getattr(core, LIMITS[k]) for k in limits}
    for k, v in limits.items():
        setattr(core, LIMITS[k], v)
    try:
        if 'cells' in limits:                                       # the CSV itself has more cells than this limit
            core.Workbook(data).sheet(SHEET)
        result = core.Review(data, CSV).result('suggested')
        asked = [q['kind'] for q in result.questions()]
        verdict = 'asked ' + ', '.join(asked) if asked else 'same' if result.csv == CSV else 'changed %s -> %s' % (
            result.changed[0]['old'], result.changed[0]['new']) if len(result.changed) == 1 else 'more'
    except core.Refused as e:
        result, verdict = e, e.code
    finally:
        for k, v in before.items():
            setattr(core, LIMITS[k], v)
    return data, result, verdict


if __name__ == '__main__':
    wrong = 0
    for entry in BOOKS:
        data, result, verdict = run(entry)
        if verdict != entry[2]:
            wrong += 1
            print('%s: %r. Expected: %r (%s)' % (entry[0], verdict, entry[2], result if isinstance(result, core.Refused) else ''))
    print('%d workbooks, %d with another verdict' % (len(BOOKS), wrong))
    sys.exit(bool(wrong))
