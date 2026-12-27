#!/usr/bin/env python3
"""Checks texts.csv, the only place for the words of the program. It writes nothing.

    python3 -I tools/make_texts.py --check

Columns: key, english, arabic, where. Forms for numbers: a key that ends with .one .two .few .many .other. An empty cell means: use .other.
Every name that the rules in reference/ can hand to a window must have its words, too.
"""
import csv
import re
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent.parent
FORMS = ('one', 'two', 'few', 'many', 'other')
# A text on a button must fit; the limits are generous and only there to find mistakes.
SHORT = {'b.': 26, 'changed.write.': 26, 'changed.answer.': 26}
# Buttons that stand together in one window: the letter after & must be a different one for each, in both languages.
TOGETHER = ('changed.answer.other changed.write.other b.later b.copy changed.always', 'changed.answer.other changed.write.other changed.close.go', 'wait.close.stay wait.close.go',
            'changed.answer.other b.show b.undo b.hide', 'decided.again b.close', 'b.retry b.close', 'b.open.file b.undo.more', 'undo.do b.cancel', 'remove.do b.cancel',
            'no.check-after.do b.show', 'no.csv-lost.do b.show')
# In the Arabic Excel this word is "formula", so it must not mean "way of writing". Allowed: the format of a file, and powers of ten.
FORMULA, NOT_CELLS = 'صيغ', ('no.not-xlsx', 'damage.power')


def read():
    with open(HERE / 'texts.csv', encoding='utf-8-sig', newline='') as f:
        rows = list(csv.reader(f))
    assert rows[0] == ['key', 'english', 'arabic', 'where'], rows[0]
    return rows[1:]


def holes(text):
    return sorted(re.findall(r'\{[a-z]+\}', text))


def check(rows):
    bad, table = [], {}
    for r in rows:
        if len(r) != 4:
            bad.append('not 4 columns: %r' % r)
            continue
        key, en, ar, _ = r
        if key in table:
            bad.append('twice: ' + key)
        table[key] = (en, ar)
    for key, (en, ar) in table.items():
        base, _, form = key.rpartition('.')
        counted = form in FORMS and base + '.other' in table
        if counted and form != 'other':
            for lang, text in (('english', en), ('arabic', ar)):
                if form == 'one' and lang == 'english' and not text and table[base + '.other'][0]:
                    bad.append('no english form for one: ' + key)
            other = table[base + '.other']
            for text, whole in ((en, other[0]), (ar, other[1])):
                if text and not set(holes(text)) <= set(holes(whole)):
                    bad.append('unknown {} in ' + key)
                # {n} may only be missing where the word itself says the number
                if text and set(holes(whole)) - set(holes(text)) - {'{n}'}:
                    bad.append('missing {} in ' + key)
                if text and form in ('few', 'many') and '{n}' in whole and '{n}' not in text:
                    bad.append('number missing in ' + key)
        elif not en or not ar:
            bad.append('empty: ' + key)
        elif holes(en) != holes(ar):
            bad.append('different {} in %s: %s / %s' % (key, holes(en), holes(ar)))
        if counted and form == 'other' and '{n}' in ar:
            for f in ('one', 'two', 'few', 'many'):
                if base + '.' + f not in table and not re.search(r'[(:]\s*\{n\}|\{n\}\s*[)]', ar) \
                        and base not in ('why.high',):
                    bad.append('arabic form missing: %s.%s' % (base, f))
        for lang, text in (('english', en), ('arabic', ar)):
            if text.count('<a>') != text.count('</a>'):
                bad.append('link not closed: ' + key)
            if '  ' in text and not key.startswith('cli.'):
                bad.append('two spaces: ' + key)
            if text != text.strip() and key not in ('part.join', 'form.join'):
                bad.append('space at the edge: ' + key)
            if '"' in text or "'" in text and 'apostrophe' not in key:           # that question is about the sign itself
                bad.append('straight quotation mark in %s (%s)' % (key, lang))
            if re.search('[\u0660-\u0669\u06f0-\u06f9]', text):
                bad.append('arabic digits in ' + key)
            if text.count('&') > 1:
                bad.append('two access keys in ' + key)
            for start, limit in SHORT.items():
                if key.startswith(start) and len(text.replace('&', '')) > limit:
                    bad.append('too long for a button: ' + key)
        if re.search('[\u0600-\u06ff]', en):
            bad.append('arabic letters in the english text: ' + key)
        if ar and not re.search('[\u0600-\u06ff]', ar) and key not in (
                'app.name', 'part.head', 'shell.openwith', 'sample.file', 'cli.undo.line',
                'cli.check.file', 'cli.error', 'changed.sum', 'changed.sum.same'):
            bad.append('no arabic letters: ' + key)
        # after Arabic letters 14-5 is shown as 5-14, unless it stands between two U+200E marks
        if re.search(r'\d[-+]\d', re.sub('\u200e[^\u200e]*\u200e', '', ar)):
            bad.append('number that would turn around in the arabic text: ' + key)
        if re.search('[,;?]', re.sub(r'\{[a-z]+\}|<[^>]*>|\d,\d', '', ar)):
            bad.append('latin comma or question mark in the arabic text: ' + key)
    for window in TOGETHER:
        for lang in (0, 1):
            letters = [m.group(1).lower() for m in (re.search('&(.)', table[key][lang]) for key in window.split()) if m]
            if len(letters) != len(set(letters)):
                bad.append('the same access key twice in one window: ' + window)
    bad += ['this word means formula in the Arabic Excel: ' + key for key, (_, ar) in table.items() if FORMULA in ar and key not in NOT_CELLS]
    return bad, table


def names_of_the_rules(table):
    """The programs in reference/ are read as text and not run"""
    files = ('nomangle_core', 'changes', 'damage', 'commit')
    source = {f: (HERE / 'reference' / (f + '.py')).read_text(encoding='utf-8') for f in files}

    def names(file, block, each=r"'([a-z-]+)'"):
        return list(dict.fromkeys(re.findall(each, re.search(block, source[file], re.S | re.M).group(1), re.M)))
    kinds = names('nomangle_core', r'^KINDS = \((.*?)\)')
    wanted = {
        'questions': ['q.%s.%s' % (k, part) for k in kinds for part in ('note', 'head', 'why')],
        'refusals': ['no.' + c for c in names('nomangle_core', r'^REFUSALS = \{(.*?)^\}', r"^    '([a-z-]+)':")],
        'stops while writing': ['no.' + c for c in names('commit', r'^STOPS = \{(.*?)^\}', r"^    '([a-z-]+)':")],
        'reasons for a second look': ['why.' + c for c in names('changes', r'^LOOK = \{(.*?)\}$', r"'([a-z-]+)':")],
        'kinds of damage': ['damage.' + c for c in names('damage', r"for k in \(('zeros'.*?)\)\)") + re.findall(r"file\.append\('([a-z-]+)'\)", source['damage'])],
        'notes and warnings': ['note.' + c for c in ['formulas', 'hidden-rows'] + re.findall(r"(?:notes|warnings)\.append\(\('([a-z-]+)'", source['nomangle_core'])],
    }
    have = set(table) | {k.rpartition('.')[0] for k in table if k.endswith('.other')}
    bad = ['no words for %s: %s' % (what, key) for what, keys in wanted.items() for key in keys if key not in have]
    known = {k for keys in wanted.values() for k in keys}
    bad += ['words for an unknown question: ' + key for key in table if key.startswith('q.') and key.split('.')[1] not in kinds]
    bad += ['words for an unknown reason: ' + key for key in table if key.startswith('why.') and '.'.join(key.split('.')[:2]) not in known]
    print('names in the rules: ' + ', '.join('%d %s' % (len(keys) if what != 'questions' else len(kinds), what) for what, keys in wanted.items()))
    return bad


if __name__ == '__main__':
    bad, table = check(read())
    bad += names_of_the_rules(table)
    for line in bad:
        print(line)
    print('%d texts, %d problems' % (len(table), len(bad)))
    sys.exit(1 if bad else 0)
