"""The program, both pages, Cargo, WinGet and Scoop say the same name and the same sentence: those of texts.csv.

    python3 tests/words.py
"""
import csv
import json
import pathlib
import re
import sys

TOP = pathlib.Path(__file__).resolve().parent.parent


def read(place):
    found = sorted(TOP.glob(place))
    assert len(found) == 1, '%s: %d files' % (place, len(found))
    return found[0].read_text('utf-8')


def main():
    with open(TOP / 'texts.csv', encoding='utf-8-sig', newline='') as file:
        words = {row['key']: (row['english'], row['arabic']) for row in csv.DictReader(file)}
    (name, _), (english, arabic) = words['app.name'], words['app.line']
    scoop, winget = json.loads(read('packaging/scoop/*.json')), read('packaging/winget/*.locale.en-US.yaml')
    cargo = re.search(r'^description = "(.*)"$', read('Cargo.toml'), re.M)
    wrong = [place for place, said, wanted in (
        ('Cargo.toml', cargo and cargo.group(1), english),
        ('Scoop, sentence', scoop['description'], english),
        ('Scoop, name in the Start menu', scoop['shortcuts'][0][1], name),
        ('WinGet, sentence', re.search(r'^ShortDescription: (.*)$', winget, re.M).group(1), english),
        ('WinGet, name', re.search(r'^PackageName: (.*)$', winget, re.M).group(1), name),
        ('README.md', english in read('README.md'), True),
        ('README.ar.md', arabic in read('README.ar.md'), True)) if said != wanted]
    print('\n'.join('other words than in texts.csv: ' + place for place in wrong) or 'the same words everywhere')
    return 1 if wrong else 0


if __name__ == '__main__':
    sys.exit(main())
