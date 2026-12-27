"""Has every number on the first page a source, in both languages? Then nobody has to believe it, and none gets old without a word.

    python3 tests/page_numbers.py

- sample/ and compare/ are made again and must have the same bytes
- the table "One price changed", the two lines for Git and the output of "check" are put together from these files, from texts.csv and
  from the rules, and must stand on the page letter for letter
- all the rest is read paragraph by paragraph, and its numbers must be those of `sources`: from the sample, the rules, the test files
  and the sample windows. A paragraph with a number that has no source is a mistake

What only a person can measure stands in docs/TESTED.md, with its day.
"""
import collections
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
import commit                                                                       # noqa: E402
import damage                                                                       # noqa: E402
import excel_form                                                                   # noqa: E402
import nomangle_core as core                                                        # noqa: E402
from examples import PRICES, after, tables                                          # noqa: E402

PAGES = ('README.md', '', 'docs/RULES.md'), ('README.ar.md', '-ar', 'docs/RULES.ar.md')     # with the end of the names of its files
SCRIPTS = 'sample/make_sample.py', 'compare/calculate_excel.py'
ROW, PRICE, TYPED = 5, 5, '14'                                                      # somebody types 14 into E5 of the sample
OWNER = 'Mabdelbaky1-lab'
SHOWN = 1, 2, 4, 5, 7                                                               # its columns that the table shows, then the line ends

# All numbers of one paragraph, and those that may stand there too, both as a text around them. maybe: not every page has this paragraph
Source = collections.namedtuple('Source', 'numbers also maybe', defaults=('', False))


def read(place):
    return (TOP / place).read_text('utf-8')


def values(text):
    """Each number with everything that belongs to it: 0104, 2E+12, 1-2, 12:00, 16.118.1. Only 1,048,576 loses its commas"""
    return {re.sub(r',(?=\d{3})', '', number) for number in re.findall(r'\d(?:[\d.,:+E-]*\d)?', text)}


def paragraphs(page):
    """What a person reads, each point of a list and each row of a table alone. A picture is its description; addresses and comments are gone"""
    page = re.sub(r'<!--.*?-->', '', page, flags=re.S)
    page = re.sub(r'<img [^>]*alt="([^"]*)"[^>]*>', r'\1', page)
    page = re.sub(r'<[^>]*>|(?<=\])\([^)]*\)', '', page)
    return re.split(r'\n\s*\n|\n(?=- |\|)', re.sub(r'^\d+\. ', '- ', page, flags=re.M))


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


def three_files(end):
    """-> the sample, after NoMangle, after Excel alone"""
    return [(TOP / (place % end)).read_bytes() for place in (
        'sample/sample-products%s.csv', 'compare/with-nomangle%s.csv', 'compare/excel-alone%s.calculated.csv')]


def with_nomangle(old):
    """The sample after somebody has typed over the price, saved and written"""
    table = core.Table(old)
    book = excel_form.Book(core.workbook_bytes(table, 'sample'))
    book.type(book.sheets[0], ROW, PRICE, TYPED)
    return core.Review(book.bytes(), old, table.note()).result().csv


def differences(old, new):
    """-> how many lines of the file are different, and how many values except the price"""
    lines = sum(a != b for a, b in zip(old.split(b'\n'), new.split(b'\n')))
    pairs = enumerate(zip(core.Table(old).text, core.Table(new).text), 1)
    cells = {(y, x) for y, rows in pairs for x, (a, b) in enumerate(zip(*rows), 1) if a != b}
    return lines, len(cells - {(ROW, PRICE)})


def price_table(end):
    """The rows of the table "One price changed", without their titles"""
    files = [core.Table(data) for data in three_files(end)]
    return [[file.raw[ROW - 1][x - 1] for file in files] for x in SHOWN] + [[{'\n': 'LF', '\r\n': 'CRLF'}[file.ends[ROW - 1]] for file in files]]


def for_git():
    """What "git diff" shows after the price has changed"""
    old, new = (data.decode().split('\n')[ROW - 1] for data in three_files('')[:2])
    return '```diff\n-%s\n+%s\n```' % (old, new)


def output_of_check(words):
    """What "check" prints for the sample"""
    name = 'sample-products.csv'
    table = core.Table((TOP / 'sample' / name).read_bytes())
    found = damage.damage(table)
    form = ('UTF-8', words['form.sep.comma'], words['form.quotes.all'], words['form.lines'].format(kind='LF'))
    lines = [words['cli.check.form'].format(file=name, rows=len(table.text), columns=table.width, form=words['form.join'].join(form)),
             words['damage.head.other'].format(file=name, n=sum(count for count, _ in found['cells'].values()))]
    for kind, (count, first) in sorted(found['cells'].items(), key=lambda item: -item[1][0]):      # like the window: the most first
        row, column, old, new = first[0]
        lines.append(words['cli.check.line'].format(what=words['damage.' + kind], n=count, old=old, new=new, row=row, col=table.text[0][column - 1]))
    for kind in found['file']:
        old, new = {'quotes': (table.raw[1][0], table.text[1][0]), 'lines': ('LF', 'CRLF')}[kind]
        lines.append(words['cli.check.file'].format(what=words['damage.' + kind], old=old, new=new))
    return '```\n> nomangle check %s\n%s\n```' % (name, '\n'.join(lines + [words['cli.check.end'].format(exe='nomangle', file=name)]))


def window(name, *numbers):
    """-> those of the numbers that one of the sample windows shows. The pictures are made of these windows"""
    shown = values(re.search(r'\n( *)fn %s\(.*?\n\1}\n' % name, read('crates/flow/src/samples.rs'), flags=re.S).group())
    return ' '.join(number for number in numbers if number in shown)


def tests():
    """The list "How the program is tested", counted in the test files themselves"""
    def lines(name):
        with gzip.open(TOP / 'vectors' / name, 'rt', encoding='utf-8') as file:
            return [json.loads(line) for line in file][1:]                          # the first line says what the file proves
    real, reader, writing = (json.loads(read('vectors/' + name)) for name in ('9-real-excel.json', '7-reader.json', '13-commit.json'))
    return [Source('%d' % len({case['book'] for case in real['cases']})),
            Source('%d %d %d' % (len(lines('8-attacks.jsonl.gz')), len(lines('18-two-doubts.jsonl.gz')), len(reader['cases']))),
            Source('%d' % sum(case['t'] == 'trip' for case in lines('10-generated.jsonl.gz'))),
            Source('%d %d' % (len(writing['cases']), len(writing['late'])))]


def sources(end, rules):
    """-> where the numbers come from, in the order of the page"""
    old, ours, excel = three_files(end)
    table, asked = core.Table(old), '14-5'
    product, size = table.text[ROW - 1], damage.damage(table)['cells']['date'][1][0][2]
    question = re.search('"ask" =>.*', read('crates/flow/src/samples.rs')).group()
    limits = core.MAX_ROWS, core.MAX_COLUMNS, core.MAX_TEXT, core.MAX_BREAKS, core.MAX_BYTES >> 20, core.MAX_CELLS // 1000000
    return [
        Source(' '.join(text for code in (product[0], product[3]) for text in (code, damage.alone(code)[1])) + ' ' + size),
        Source('Windows 10, Windows 11'),
        Source('Windows 11'),
        Source('', '2 cells changed', maybe=True),                                  # the picture, until the film is there
        Source('%d %s %s' % (len(table.text), product[PRICE - 1], TYPED)),
        Source('%d %d' % differences(old, excel), '%d' % differences(old, ours)[0]),
        *(Source(str(row)) for row in price_table(end) if values(str(row))),
        Source('%s into E%d' % (TYPED, ROW)),
        Source(window('changed_300', '300', '100', '0.00').replace('0.00', '0')),
        Source(window('changed_300', '100', '298', '5')),
        Source('', question),
        Source(asked if after(PRICES, asked)[0] == 'asked' else 'no question any more'),
        Source(str(commit.KEEP)),
        Source(window('damage', '614', '402', '230', '31', '7')),
        Source('a study from 2016'),
        Source('', 'Windows-1256', maybe=True),
        Source(re.search(r'\(on (Windows \d+) under', read('texts.csv')).group(1)),       # where the command stands, as the first window says it
        Source(' '.join(map(str, limits))),
        Source('', str(tables(read(rules))[2])),                                    # tests/examples.py plays them through the rules
        Source('', re.search(r'^version = "(\d+)', read('Cargo.toml'), flags=re.M).group(1), maybe=True),
        *(Source('', str(row), maybe=True) for row in tables(read('docs/TESTED.md'))[0]),
        Source('%s Windows 10' % re.search(r'^version = "(.+?)"', read('Cargo.toml'), flags=re.M).group(1)),      # not tested yet
        *tests(),
        Source('Microsoft 365, Excel 2024'),
        Source('read on 25 December 2026'),
        Source('0 1 2 3 4'),                                                        # how a command ends; tests/windows expects 0, 2 and 4
        Source('SHA256'),
        Source(OWNER)]                                                              # in the command that checks the download


def without_source(page, wanted):
    """-> a sentence for each paragraph whose numbers are not those of its source"""
    wanted = collections.deque(wanted)
    for paragraph in filter(values, paragraphs(page)):
        fits = False
        while wanted and not fits:
            source = wanted.popleft()
            fits = values(source.numbers) <= values(paragraph) <= values(source.numbers + ' ' + source.also)
            if not source.maybe:
                break
        if not fits:
            yield '%s has no source, or it says something else: %s' % (', '.join(sorted(values(paragraph))), ' '.join(paragraph.split())[:90])
    if any(not source.maybe for source in wanted):
        yield 'fewer paragraphs with numbers than sources'


def mistakes_on(page, words, end, rules):
    """-> a sentence for everything on one page that does not come out again"""
    old, ours, _ = three_files(end)
    if ours != with_nomangle(old) or differences(old, ours) != (1, 0):
        yield 'compare/with-nomangle%s.csv is not what the rules make of the sample, or more than one line is different' % end
    said = [[re.sub(r'<[^>]*>|[`*]', '', cell) for cell in row[1:]] for row in tables(page)[0]]
    if said != price_table(end):
        yield 'the table should be %s' % price_table(end)
    for block in (for_git(), output_of_check(words)):
        if block not in page:
            yield 'this is not on the page:\n' + block
        page = page.replace(block, '')
    yield from without_source(page, sources(end, rules))


def mistakes_elsewhere():
    """-> a sentence for each other page on which a number of the rules is another one"""
    kinds = len(json.loads(read('vectors/0-messages.json'))['kinds'])
    for _, _, rules in PAGES:
        if str(kinds) not in values(read(rules)):
            yield '%s: there are %d kinds of questions' % (rules, kinds)
    for page in ('CHANGELOG.md', 'docs/core.md'):
        if set(re.findall(r'newest (\d+)', read(page))) != {str(commit.KEEP)}:
            yield '%s: the very first and the newest %d versions stay' % (page, commit.KEEP)


def main():
    with open(TOP / 'texts.csv', encoding='utf-8-sig', newline='') as file:
        words = {row['key']: row['english'] for row in csv.DictReader(file)}
    wrong = [*made_again(), *mistakes_elsewhere()]
    for name, *about in PAGES:
        wrong += ['%s: %s' % (name, what) for what in mistakes_on(read(name), words, *about)]
    print('\n'.join(wrong) or 'every number on both pages has its source')
    return 1 if wrong else 0


if __name__ == '__main__':
    sys.exit(main())
