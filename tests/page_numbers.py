"""Do the numbers on the first page come out again, in both languages? Then nobody has to believe them, and none gets old without a word.

    python3 tests/page_numbers.py

- sample/ and compare/ are made again and must have the same bytes
- the table "One price changed", the numbers above it and the two lines for Git are read from these files
- the output of "check" is put together from texts.csv and the rules
- every number in the list "How the program is tested" is counted in vectors/
- the limits are those of the rules

What only a person can measure stands in docs/TESTED.md, with its day.
"""
import csv
import gzip
import json
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

TOP = Path(__file__).resolve().parent.parent
sys.path[:0] = [str(TOP / 'reference'), str(TOP / 'tests')]
import damage                                                                       # noqa: E402
import excel_form                                                                   # noqa: E402
import nomangle_core as core                                                        # noqa: E402
from examples import tables                                                         # noqa: E402

# page, end of the names of its files, titles of its parts, page about the rules
PAGES = (('README.md', '', 'One price changed', 'Tested with', 'What it cannot do', 'docs/RULES.md'),
         ('README.ar.md', '-ar', 'تغيير سعر واحد', 'جُرّب مع', 'ما لا يستطيعه', 'docs/RULES.ar.md'))
SCRIPTS = 'sample/make_sample.py', 'compare/calculate_excel.py'
ROW, PRICE = 5, 5                                                                   # cell E5 of the sample: 13.50 becomes 14
SHOWN = 1, 2, 4, 5, 7                                                               # its columns that the table shows, then the line ends


def read(place):
    return (TOP / place).read_text('utf-8')


def part(page, title):
    """The text below a title, up to the next one of the same size, without comments"""
    return re.sub('<!--.*?-->', '', page.split('\n## %s\n' % title)[1].split('\n## ')[0], flags=re.S)


def numbers(text):
    return {int(n.replace(',', '')) for n in re.findall(r'\d+(?:,\d{3})*', re.sub(r'\]\([^)]*\)', '', text))}


def made_again():
    """-> a sentence for each file in sample/ and compare/ that its script does not make again, byte for byte"""
    with tempfile.TemporaryDirectory() as folder:
        for script in SCRIPTS:
            copy = Path(folder, script)
            copy.parent.mkdir()
            shutil.copy(TOP / script, copy)
            subprocess.run([sys.executable, '-I', str(copy)], check=True, stdout=subprocess.DEVNULL)
        for script in SCRIPTS:
            for made in Path(folder, script).parent.glob('*.csv'):
                place = made.relative_to(folder)
                if not (TOP / place).is_file() or (TOP / place).read_bytes() != made.read_bytes():
                    yield '%s makes another %s' % (script, place.as_posix())


def with_nomangle(old):
    """The sample after somebody has typed 14 over the price, saved and written"""
    table = core.Table(old)
    book = excel_form.Book(core.workbook_bytes(table, 'sample'))
    book.type(book.sheets[0], ROW, PRICE, '14')
    return core.Review(book.bytes(), old, table.note()).result().csv


def differences(old, new):
    """-> how many lines of the file are different, and how many values except the price"""
    lines = sum(a != b for a, b in zip(old.split(b'\n'), new.split(b'\n')))
    pairs = enumerate(zip(core.Table(old).text, core.Table(new).text), 1)
    values = {(y, x) for y, rows in pairs for x, (a, b) in enumerate(zip(*rows), 1) if a != b}
    return lines, len(values - {(ROW, PRICE)})


def one_price(text, end):
    """-> what is wrong in the part "One price changed" """
    old, ours, excel = ((TOP / (place % end)).read_bytes() for place in (
        'sample/sample-products%s.csv', 'compare/with-nomangle%s.csv', 'compare/excel-alone%s.calculated.csv'))
    if ours != with_nomangle(old):
        yield 'compare/with-nomangle%s.csv is not what the rules make of the sample' % end
    if differences(old, ours) != (1, 0):
        yield 'with NoMangle more than one line is different'
    if not set(differences(old, excel)) <= numbers(text.split('\n|')[0]):
        yield 'Excel alone changes %d lines and %d other values' % differences(old, excel)
    files = [core.Table(data) for data in (old, ours, excel)]
    want = [[file.raw[ROW - 1][x - 1] for file in files] for x in SHOWN] + [[{'\n': 'LF', '\r\n': 'CRLF'}[file.ends[ROW - 1]] for file in files]]
    said = [[re.sub(r'<[^>]*>|[`*]', '', cell) for cell in row[1:]] for row in tables(text)[0]]
    if said != want:
        yield 'the table should be %s' % want


def for_git(page):
    """-> is the part with the output of "git diff" the one line that is different?"""
    old, new = ((TOP / place).read_text('utf-8').split('\n')[ROW - 1] for place in ('sample/sample-products.csv', 'compare/with-nomangle.csv'))
    return '```diff\n-%s\n+%s\n```' % (old, new) in page


def output_of_check(words):
    """The lines that "check" prints for the sample"""
    name = 'sample-products.csv'
    table = core.Table((TOP / 'sample' / name).read_bytes())
    found = damage.damage(table)
    form = ('UTF-8', words['form.sep.comma'], words['form.quotes.all'], words['form.lines'].format(kind='LF'))
    yield words['cli.check.form'].format(file=name, rows=len(table.text), columns=table.width, form=words['form.join'].join(form))
    yield words['damage.head.other'].format(file=name, n=sum(count for count, _ in found['cells'].values()))
    for kind, (count, first) in sorted(found['cells'].items(), key=lambda item: -item[1][0]):      # like the window: the most first
        row, column, old, new = first[0]
        yield words['cli.check.line'].format(what=words['damage.' + kind], n=count, old=old, new=new, row=row, col=table.text[0][column - 1])
    for kind in found['file']:
        old, new = {'quotes': (table.raw[1][0], table.text[1][0]), 'lines': ('LF', 'CRLF')}[kind]
        yield words['cli.check.file'].format(what=words['damage.' + kind], old=old, new=new)
    yield words['cli.check.end'].format(exe='nomangle', file=name)


def counted():
    """The numbers of the list "How the program is tested", from the test files themselves"""
    def lines(name):
        with gzip.open(TOP / 'vectors' / name, 'rt', encoding='utf-8') as file:
            return [json.loads(line) for line in file][1:]                          # the first line says what the file proves
    real, reader, writing = (json.loads(read('vectors/' + name)) for name in ('9-real-excel.json', '7-reader.json', '13-commit.json'))
    trips = [case for case in lines('10-generated.jsonl.gz') if case['t'] == 'trip']
    return {len({case['book'] for case in real['cases']}), len(reader['cases']), len(writing['cases']), len(writing['late']),
            len(lines('8-attacks.jsonl.gz')), len(lines('18-two-doubts.jsonl.gz')), len(trips)}


def mistakes_on(page, words, end, price, tested, cannot, rules):
    """-> a sentence for everything on one page that does not come out again"""
    yield from one_price(part(page, price), end)
    if not for_git(page):
        yield 'the two lines of "git diff" are not those of the files'
    block, wanted = re.search(r'^> nomangle check .*\n((?:.+\n)+?)```$', page, flags=re.M), list(output_of_check(words))
    if not block or block.group(1).splitlines() != wanted:
        yield 'the output of "check" should be:\n' + '\n'.join(wanted)
    listed, tests = numbers('\n'.join(re.findall(r'^- .*$', part(page, tested), flags=re.M))), counted()
    if listed != tests:
        yield 'the numbers of the tests should be %s, and are %s' % (sorted(tests), sorted(listed))
    first = numbers(re.search(r'^- .*$', part(page, cannot), flags=re.M).group())
    limits = {core.MAX_ROWS, core.MAX_COLUMNS, core.MAX_TEXT, core.MAX_BREAKS, core.MAX_BYTES >> 20, core.MAX_CELLS // 1000000}
    if first != limits:
        yield 'the limits should be %s, and are %s' % (sorted(limits), sorted(first))
    kinds = len(json.loads(read('vectors/0-messages.json'))['kinds'])
    if kinds not in numbers(read(rules)):
        yield '%s: there are %d kinds of questions' % (rules, kinds)


def main():
    with open(TOP / 'texts.csv', encoding='utf-8-sig', newline='') as file:
        words = {row['key']: row['english'] for row in csv.DictReader(file)}
    wrong = list(made_again())
    for name, *about in PAGES:
        wrong += ['%s: %s' % (name, what) for what in mistakes_on(read(name), words, *about)]
    print('\n'.join(wrong) or 'all numbers on both pages come out again')
    return 1 if wrong else 0


if __name__ == '__main__':
    sys.exit(main())
