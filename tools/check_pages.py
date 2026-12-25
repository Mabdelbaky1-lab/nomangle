#!/usr/bin/env python3
"""Checks the two pages for GitHub: do they say the same, does the Arabic page read in the right direction, do links and pictures
exist, and is nothing private in them?

    python3 -I tools/check_pages.py [FOLDER] [--never word,word]

FOLDER: where README.md and README.ar.md are, default: github. --never: words that must not be on the pages, for example a real name.
Files that another part of the project brings (LICENSE, tests) are listed, not counted as mistakes."""
import re
import sys
from pathlib import Path

ARGS, NEVER = sys.argv[1:], ['/users/', 'c:\\users']
if '--never' in ARGS:
    NEVER += ARGS.pop(ARGS.index('--never') + 1).lower().split(',')
    ARGS.remove('--never')
HERE = Path(ARGS[0]) if ARGS else Path(__file__).resolve().parent.parent / 'github'
LATER = ('LICENSE', 'tests/windows/exe.py')
ARABIC = '[\u0621-\u064a]'


def parts(text):
    """-> the text without comments and blocks of code, and the blocks of code"""
    text = re.sub(r'<!--.*?-->', '', text, flags=re.S)
    return re.sub(r'^```.*?^```$', '', text, flags=re.S | re.M), re.findall(r'^```.*?^```$', text, flags=re.S | re.M)


def links(text):
    return re.findall(r'\]\(([^)\s]+)\)', text) + re.findall(r'(?:src|srcset|href)="([^"]+)"', text)


def anchor(title):
    return re.sub(r'\s', '-', re.sub(r'[^\w\s-]', '', title.lower()).strip())


def check(name, text):
    bad, (body, code) = [], parts(text)
    titles = [anchor(t) for t in re.findall(r'^#+ (.+)$', body, flags=re.M)]
    for link in links(body):
        if link.startswith('#'):
            if link[1:] not in titles:
                bad.append('no title for the link ' + link)
        elif not link.startswith('http') and not (HERE / link).exists():
            (later if link in LATER else bad).append('%s: file is missing: %s' % (name, link))
    if body.count('AI tools helped in the process.') + body.count('ساعدت أدوات الذكاء الاصطناعي في العمل.') != 1:
        bad.append('the one line about AI must be there once')
    for word in NEVER:
        if word in text.lower():
            bad.append('must not be on the page: ' + word)
    for mail in re.findall(r'[\w.+-]+@[\w-]+\.[\w.]+', text):
        bad.append('an address: ' + mail)
    for tag in re.findall(r'<img [^>]*>', body):
        if 'icon.svg' not in tag and len((re.search(r'alt="([^"]*)"', tag) or [0, ''])[1]) < 40:
            bad.append('a picture without a description: ' + tag[:80])
    return bad, body, code


def arabic(body):
    """GitHub sets the direction of each paragraph by its first letter"""
    bad, inside = [], False
    for number, line in enumerate(body.split('\n'), 1):
        if line.startswith('<div dir="rtl">'):
            inside = True
        elif line.startswith('</div>'):
            inside = False
        elif inside and '`' in line:
            bad.append('code without a direction: ' + line[:60])
        elif inside and line and not line.startswith(('|', '<p')):
            first = re.search(r'[A-Za-z\u0621-\u064a]', re.sub(r'<[^>]*>|\]\([^)]*\)', '', line))
            if not first or not re.match(ARABIC, first.group()):
                bad.append('starts with a Latin letter, so it would stand on the left: ' + line[:60])
    return bad


later, texts = [], {n: (HERE / n).read_text(encoding='utf-8') for n in ('README.md', 'README.ar.md')}
wrong, found = [], {}
for name, text in texts.items():
    bad, body, code = check(name, text)
    wrong += ['%s: %s' % (name, b) for b in bad]
    found[name] = (body, code)
wrong += ['README.ar.md: ' + b for b in arabic(found['README.ar.md'][0])]
en, ar = found['README.md'], found['README.ar.md']
if en[1] != ar[1]:
    wrong.append('the blocks of code are different in the two pages')
for what, look in (('titles', r'^#+ '), ('rows in tables', r'^\|'), ('entries in lists', r'^(?:- |\d\. )'), ('pictures', r'<img ')):
    a, b = (len(re.findall(look, body, flags=re.M)) for body in (en[0], ar[0]))
    if a != b:
        wrong.append('%s: %d in English, %d in Arabic' % (what, a, b))
marks = [sorted(set(re.findall(r'REPEAT (\d+)', t))) for t in texts.values()]
for line in wrong + sorted(set(later)):
    print(line)
print('open marks: REPEAT %s (English), %s (Arabic)' % tuple(', '.join(m) or 'none' for m in marks))
print('%d words, %d mistakes' % (len(re.findall(r'\w+', en[0])), len(wrong)))
sys.exit(1 if wrong else 0)
