#!/usr/bin/env python3
"""Checks everything that people read on GitHub: do English and Arabic say the same, does Arabic read from the right, do links, pictures
and forms exist, has every promise its test, and is nothing private on a page?

    python3 -I tools/check_pages.py [FOLDER] [--release] [--never word,word]

FOLDER      the project. Without it: the one in which this script lies
--release   for the last look: a mark (REPEAT), a name (OWNER) or a day (CHANGELOG.md) that is still open is a mistake. Without it they are only listed
--never     words that must not stand on any page, for example a real name
"""
import argparse
import re
import sys
import unicodedata
from pathlib import Path

PAIRS = (('README.md', 'README.ar.md'), ('docs/RULES.md', 'docs/RULES.ar.md'))
ALONE = ('SECURITY.md', 'CONTRIBUTING.md', 'CHANGELOG.md', 'PRIVACY.md', 'docs/TESTED.md', 'docs/core.md')
FORMS = ('.github/ISSUE_TEMPLATE/wrong-csv.yml', '.github/ISSUE_TEMPLATE/wrong-csv-ar.yml')
SETTINGS = ('.github/ISSUE_TEMPLATE/config.yml',)
OURS = 'https://github.com/Mabdelbaky1-lab/nomangle/'
# A release shows CHANGELOG.md on another page, so there a link to a file needs its whole address
FILE_OF_OURS = OURS + 'blob/main/'
# Pages of our own that GitHub makes. Everything else below OURS must be a file here
MADE_BY_GITHUB = ('releases/latest/download/nomangle.exe', 'security/advisories/new', 'actions/workflows/build.yml/badge.svg',
                  'issues', 'commits/main/PRIVACY.md')
NEVER = ('/users/', 'c:\\users')
AI = ('AI tools helped in the process.', 'ساعدت أدوات الذكاء الاصطناعي في العمل.')
ARABIC = '[\u0621-\u064a]'
SAME_NUMBER = (('titles', r'^#+ '), ('rows in tables', r'^\|'), ('entries in lists', r'^(?:- |\d+\. )'), ('pictures', r'<img '),
               ('links', r'\]\([^)]+\)'))


def without_code(text):
    """-> the text without comments and blocks of code, and the blocks of code"""
    text, block = re.sub(r'<!--.*?-->', '', text, flags=re.S), r'^```.*?^```$'
    return re.sub(block, '', text, flags=re.S | re.M), re.findall(block, text, flags=re.S | re.M)


def anchors(body):
    """The names that GitHub gives to the titles of a page"""
    def anchor(title):
        title = re.sub(r'\]\([^)]*\)|<[^>]*>', '', title).lower()
        return ''.join(c for c in title if c.isalnum() or c in ' -_' or unicodedata.category(c)[0] == 'M').strip().replace(' ', '-')
    return {anchor(title) for title in re.findall(r'^#+ (.+)$', body, flags=re.M)}


def links(body):
    return re.findall(r'\]\(([^)\s]+)\)', body) + re.findall(r'(?:src|srcset|href)="([^"]+)"', body)


def exists(path, top):
    """With the same big and small letters: Windows and macOS do not mind them, GitHub does"""
    path = path.resolve()
    return path == top or top in path.parents and path.exists() and path.name in [p.name for p in path.parent.iterdir()] and exists(path.parent, top)


def wrong_file(target, title, link, top):
    """-> what is wrong with a link to this file and title, or None"""
    if not exists(target, top):
        return 'file is missing: ' + link
    if title and title not in anchors(without_code(target.read_text('utf-8'))[0]):
        return 'no title for the link ' + link
    return None


def wrong_link(link, page, top):
    """-> what is wrong with a link of this page, or None"""
    if link.startswith(FILE_OF_OURS):
        place, _, title = link[len(FILE_OF_OURS):].partition('#')
        return wrong_file(top / place, title, link, top)
    if link.startswith(OURS):
        place = link[len(OURS):]
        form = re.fullmatch(r'issues/new\?template=([\w.-]+)', place)
        if form:
            place = '.github/ISSUE_TEMPLATE/' + form.group(1)
        elif place.startswith('actions/workflows/') and place not in MADE_BY_GITHUB:
            place = '.github/workflows/' + place[len('actions/workflows/'):]
        return None if place in MADE_BY_GITHUB or exists(top / place, top) else 'our own page does not exist: ' + link
    if link.startswith('https://'):
        return None
    if re.match(r'\w+:', link):
        return 'only https: ' + link
    place, _, title = link.partition('#')
    return wrong_file((top / page).parent / place if place else top / page, title, link, top)


def common(page, text, body, top, never):
    """What holds for every page"""
    found = [w for w in (wrong_link(link, page, top) for link in links(body)) if w]
    found += ['must not be on a page: ' + word for word in never if word in text.lower()]
    found += ['an address: ' + mail for mail in re.findall(r'[\w.+-]+@[\w-]+\.[\w.]+', text)]
    if sum(text.count(line) for line in AI) != page.startswith('README'):
        found.append('the one line about AI stands once in each README, and nowhere else')
    for tag in re.findall(r'<img [^>]*>', body):
        if 'icon.svg' not in tag and len((re.search(r'alt="([^"]*)"', tag) or [0, ''])[1]) < 40:
            found.append('a picture without a description: ' + tag[:80])
    return found


def direction(body):
    """GitHub sets the direction of each paragraph by its first letter, and shows 2E+12 as 12+2E when nobody says where it begins"""
    found, inside = [], False
    for line in body.split('\n'):
        if line.startswith('<div dir="rtl">'):
            inside = True
        elif line.startswith('</div>'):
            inside = False
        elif not inside:
            if re.search(ARABIC, line) and not line.startswith('<p'):
                found.append('Arabic outside of <div dir="rtl">: ' + line[:60])
        elif '`' in line:
            found.append('code without a direction: ' + line[:60])
        elif line and not line.startswith(('|', '<p')):
            first = re.search(r'[A-Za-z\u0621-\u064a]', re.sub(r'<[^>]*>|\]\([^)]*\)', '', line))
            if not first or not re.match(ARABIC, first.group()):
                found.append('starts with a Latin letter, so it would stand on the left: ' + line[:60])
    return found


def difference(english, arabic):
    """What one of the two languages has and the other one does not"""
    found = [] if english[1] == arabic[1] else ['the blocks of code are different']
    for what, look in SAME_NUMBER:
        a, b = (len(re.findall(look, page[0], flags=re.M)) for page in (english, arabic))
        if a != b:
            found.append('%s: %d in English, %d in Arabic' % (what, a, b))
    return found


def shape(form):
    """What a form asks for, without its words"""
    return re.findall(r'^ *-? *(?:type|id|required|render|labels):.*$', form, flags=re.M)


def rows(text, title):
    """The rows of the first table below a title, without the two lines of its head: a list of cells for each row"""
    below = re.split(r'^#+ ' + re.escape(title) + '$', text, flags=re.M)[1:]
    table = re.search(r'^\|(?: *:?-+:? *\|)+\n((?:\|.*\n?)*)', below[0], flags=re.M) if below else None
    return [[cell.strip() for cell in line.strip().strip('|').split('|')] for line in table.group(1).splitlines()] if table else []


def kept_words(readme, page):
    """What the README says about tests must stand in docs/TESTED.md: each program with its version and day, and a test for each "It never ..." """
    done, named = rows(page, 'What was tested'), rows(readme, 'Tested with')
    found = ['no date in docs/TESTED.md: ' + ' | '.join(row) for row in done if not re.match(r'\d+ \w+ 20\d\d$', row[0])]
    found += ['not in docs/TESTED.md: %s, %s' % tuple(row[:2]) for row in named if row[1] and not any(
        row[1] == line[0] and all(number in line[1] for number in re.findall(r'\d+(?:\.\d+)+', row[0])) for line in done)]
    proofs = {row[0]: row[1] for row in rows(page, 'What it never does')}
    never = re.findall(r'^- (It never [^.:]*)', readme, flags=re.M)
    found += ['no test in docs/TESTED.md for: ' + words for words in never if '](' not in proofs.get(words, '')]
    if not named or not never:
        found.append('the table "Tested with" or the list "What it never does" is gone')
    return found


def open_marks(name, text):
    """The marks that wait for the finished program, the places that wait for the name of the account, and a version that waits for its day"""
    marks = ['REPEAT ' + n for n in sorted(set(re.findall(r'REPEAT (\d+)', text)), key=int)]
    newest = re.search(r'^## (.*)$', text, flags=re.M)
    no_day = name == 'CHANGELOG.md' and not (newest and re.search(r'\(\d+ \w+ 20\d\d\)$', newest.group(1)))
    return (marks or ['REPEAT'] * ('REPEAT' in text)) + ['OWNER'] * ('OWNER' in text) + ['the day of the newest version'] * no_day


def main():
    words = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    words.add_argument('folder', nargs='?', default=Path(__file__).resolve().parent.parent, type=Path)
    words.add_argument('--release', action='store_true')
    words.add_argument('--never', default='')
    given = words.parse_args()
    top, never = given.folder.resolve(), NEVER + tuple(word for word in given.never.lower().split(',') if word)
    pages = [page for pair in PAIRS for page in pair] + list(ALONE)
    names = pages + list(FORMS + SETTINGS)
    wrong = [name + ': is missing' for name in names if not (top / name).is_file()]
    texts = {name: (top / name).read_text('utf-8') for name in names if (top / name).is_file()}
    parts = {name: without_code(text) for name, text in texts.items()}

    for name, text in texts.items():
        body = parts[name][0] if name in pages else ' '.join('](%s)' % link for link in re.findall(r'https?://[^\s)]+', text))
        wrong += ['%s: %s' % (name, what) for what in common(name, text, body, top, never)]
    for english, arabic in PAIRS:
        if english in parts and arabic in parts:
            wrong += ['%s: %s' % (arabic, what) for what in direction(parts[arabic][0])]
            wrong += ['%s, %s: %s' % (english, arabic, what) for what in difference(parts[english], parts[arabic])]
    if all(form in texts for form in FORMS) and shape(texts[FORMS[0]]) != shape(texts[FORMS[1]]):
        wrong.append('the two forms do not ask for the same: %s, %s' % FORMS)
    if 'README.md' in texts and 'docs/TESTED.md' in texts:
        wrong += ['README.md: ' + what for what in kept_words(parts['README.md'][0], texts['docs/TESTED.md'])]

    for name, text in texts.items():
        marks = ', '.join(open_marks(name, text))
        if marks and given.release:
            wrong.append('%s: still open: %s' % (name, marks))
        elif marks:
            print('open in %s: %s' % (name, marks))
    for line in wrong:
        print(line)
    print('%d pages and forms, %d words, %d mistakes' % (len(texts), sum(len(re.findall(r'\w+', body)) for body, _ in parts.values()), len(wrong)))
    return 1 if wrong else 0


if __name__ == '__main__':
    sys.exit(main())
