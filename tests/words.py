"""The program, both pages, the forms, Cargo, WinGet and Scoop use the same words: those of texts.csv.

    python3 tests/words.py

The name, the one sentence that says what it does (also in the package for the Store), every button that a page or a form names, and the commands.
"""
import csv
import json
import pathlib
import re
import sys

TOP = pathlib.Path(__file__).resolve().parent.parent
FORMS = '.github/ISSUE_TEMPLATE/'
ENGLISH, ARABIC = 0, 1
# Where a person reads: "press this", the button must have exactly these words
BUTTONS = (('README.md', 'home.sample', ENGLISH), ('README.ar.md', 'home.sample', ARABIC),
           ('README.md', 'b.undo.more', ENGLISH), ('README.ar.md', 'b.undo.more', ARABIC),
           (FORMS + 'wrong-csv.yml', 'b.undo.more', ENGLISH), (FORMS + 'wrong-csv-ar.yml', 'b.undo.more', ARABIC))
COMMANDS = 'cli.help.open', 'cli.help.check', 'cli.help.undo', 'cli.help.remove'


def read(place):
    found = sorted(TOP.glob(place))
    assert len(found) == 1, '%s: %d files' % (place, len(found))
    return found[0].read_text('utf-8')


def on_the_button(text):
    """The words as a person sees them: Windows takes a single & for the key that belongs to the button"""
    return re.sub('&(.)', r'\1', text)


def the_sentence(language):
    return re.search('<data name="Description"[^>]*><value>(.*)</value>', read('packaging/store/Strings/%s/Resources.resw' % language)).group(1)


def commands(page):
    """Every command of ours that stands on a page as code, without what a terminal does with its output"""
    return {(a or b).split(' | ')[0] for a, b in re.findall(r'`(nomangle [^`]*)`|<code dir="ltr">(nomangle [^<]*)</code>', page)}


def main():
    with open(TOP / 'texts.csv', encoding='utf-8-sig', newline='') as file:
        words = {row['key']: (row['english'], row['arabic']) for row in csv.DictReader(file)}
    (name, _), (english, arabic) = words['app.name'], words['app.line']
    scoop, winget = json.loads(read('packaging/scoop/*.json')), read('packaging/winget/*.locale.en-US.yaml')
    cargo = re.search(r'^description = "(.*)"$', read('Cargo.toml'), re.M)
    typed = {re.split('  +', words[key][ENGLISH])[0].format(exe='nomangle') for key in COMMANDS}
    wrong = [place for place, said, wanted in [
        ('Cargo.toml', cargo and cargo.group(1), english),
        ('Scoop, sentence', scoop['description'], english),
        ('Scoop, name in the Start menu', scoop['shortcuts'][0][1], name),
        ('WinGet, sentence', re.search(r'^ShortDescription: (.*)$', winget, re.M).group(1), english),
        ('WinGet, name', re.search(r'^PackageName: (.*)$', winget, re.M).group(1), name),
        ('the package for the Store, English', the_sentence('en-us'), english),
        ('the package for the Store, Arabic', the_sentence('ar'), arabic),
        ('README.md', english in read('README.md'), True),
        ('README.ar.md', arabic in read('README.ar.md'), True),
        ('README.md, commands', commands(read('README.md')), typed),
        ('README.ar.md, commands', commands(read('README.ar.md')), typed),
    ] + [('%s, button %s' % (place, key), '**%s**' % on_the_button(words[key][language]) in read(place), True)
         for place, key, language in BUTTONS] if said != wanted]
    print('\n'.join('other words than in texts.csv: ' + place for place in wrong) or 'the same words everywhere')
    return 1 if wrong else 0


if __name__ == '__main__':
    sys.exit(main())
