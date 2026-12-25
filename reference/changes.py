#!/usr/bin/env python3
"""changes.py: turns the facts of a Result into a list that a person can read, with 5 changes and with 5,000.

groups() gives facts only, for the window, the command line and the tests. words() is one way to say them in English."""
import collections
import itertools
import re

import nomangle_core as core

FEW = 30                                                            # up to here every change has its own line
MANY = 10                                                           # from here a column gets a summary


def name_column(rows):
    """Which column says to a person what a row is? The key column is exact (0104), a person knows "Example Pen, blue". So: the column of
    words with the most letters in which 8 of 10 values are different. No addresses of mails or pages. rows: the texts below the titles"""
    best = None
    letters = lambda s: sum(ch.isalpha() for ch in s)
    for c in range(max(map(len, rows), default=0)):
        names = [r[c] for r in rows if c < len(r) and letters(r[c]) * 2 > len(r[c]) and '@' not in r[c] and '://' not in r[c]]
        if names and len(names) * 10 >= len(rows) * 8 and len(set(names)) * 10 >= len(rows) * 8:
            size = sum(min(40, letters(s)) for s in names) / len(names)
            if size >= 3 and (best is None or size > best[0]):
                best = size, c
    return best[1] if best else None


def groups(result):
    review, table = result.review, result.table
    key = core.key_column(table.put[table.head + 1:review.old_count])
    called = name_column([r for r in table.text[table.head + 1:review.old_count] if any(r)])
    now = {line.y: line.texts for line, _ in result.lines if line.y is not None}
    now.update({w['row'] - 1: w['cells'] for w in result.waiting if 'cells' in w and 'row' in w})

    place = {c: p for p, (_, c) in enumerate(result.places)}        # a new column that goes in moves the others

    def name(row, old_row, column=key):
        """What this row is: the text in the column that names every row, else None"""
        if table.titles and old_row == table.head + 1:
            return None
        texts, at = now.get(row - 1), place.get(column) if row - 1 in now else column
        texts = texts or (table.text[old_row - 1] if old_row else [])
        text = texts[at] if at is not None and at < len(texts) else ''
        return text or (table.text[old_row - 1][column] if column is not None and old_row and column < len(table.text[old_row - 1]) else None) or None

    def named(c, old_row):
        again = called == key or c.get('column') == (called or 0) + 1    # it would be said twice
        row = c.get('row', 0)                                       # 0: a removed row that waits
        return collections.OrderedDict([('name', name(row, old_row)), ('called', None if again else name(row, old_row, called))] + list(c.items()))
    cells = [named(c, c['old row']) for c in result.changed]
    first = [c for c in cells if c['look']]
    rest = [c for c in cells if not c['look']]
    unclear = []
    for q in result.questions():
        answers = collections.Counter(i['answer'] or 'open' for i in q['items'])
        examples = sorted(q['items'], key=lambda i: i['answer'] is not None)[:3]
        unclear.append(collections.OrderedDict([
            ('kind', q['kind']), ('column', q['column']), ('count', sum(i.get('count', 1) for i in q['items'])), ('open', answers['open']),
            ('answers', [[a, answers[a]] for a in sorted(answers) if a != 'open']),
            ('examples', [collections.OrderedDict([('name', name(i['row'], i['old row']) if i['row'] else None),
                                                   ('called', name(i['row'], i['old row'], called) if i['row'] and called != key else None)] + [
                (k, i[k]) for k in ('row', 'old row', 'old', 'now', 'answer')]) for i in examples])]))
    waiting = [named(w, w.get('old row')) for w in result.waiting]
    few = len(cells) <= FEW
    return collections.OrderedDict([
        ('counts', collections.OrderedDict([
            ('cells', len(cells)), ('added', sum(a.get('count', 1) for a in result.added)), ('removed', len(result.removed)),
            ('moved', result.moved), ('columns', len(result.columns_in)), ('unclear', sum(q['open'] for q in unclear)), ('waiting', len(waiting))])),
        ('key', None if key is None else key + 1), ('called', None if called is None else called + 1),
        ('unclear', unclear),
        ('waiting', waiting[:FEW]),
        ('first', first if few else _by_column(first, table)),
        ('cells', rest if few else _by_column(rest, table)),
        ('few', few)])


def _by_column(cells, table):
    columns = collections.OrderedDict()
    for c in sorted(cells, key=lambda c: c['column']):
        columns.setdefault(c['column'], []).append(c)
    return [_column(number, cells) for number, cells in columns.items()]


def _column(number, cells):
    """One line for all changes of a column: how many, up or down, the common step, and three examples"""
    pairs = [(c['old'], c['new']) for c in cells]
    numbers = [(a, b, x, y) for a, b, x, y in ((a, b, core.as_number(a), core.as_number(b)) for a, b in pairs) if x and y]
    same = collections.Counter(pairs)
    out = collections.OrderedDict([
        ('column', number), ('count', len(cells)),
        ('look', [list(k) for k in sorted(collections.Counter(l[0] for c in cells for l in c['look']).items())]),
        ('filled', sum(a == '' for a, _ in pairs)), ('emptied', sum(b == '' for _, b in pairs)),
        ('up', sum(y[0] > x[0] for _, _, x, y in numbers)), ('down', sum(y[0] < x[0] for _, _, x, y in numbers)),
        ('step', _step(numbers) if len(numbers) >= MANY else None),
        ('same', [[a, b, n] for (a, b), n in sorted(same.items(), key=lambda p: (-p[1], p[0]))] if len(same) <= 3 and len(pairs) >= MANY else []),
        ('part', _part(pairs) if len(pairs) >= MANY and not numbers else None),
        ('examples', cells[:3])])
    return out


def _step(numbers):
    """[kind, value, count]: more than half of the numbers went up or down by the same percentage or the same amount"""
    best = None
    for a, b, x, y in sorted(numbers, key=lambda n: -abs(n[2][0]))[:5]:
        if x[0]:
            percent = core.rounded((y[0] / x[0] - 1) * 100, 2)
            fits = sum(core.rounded(o[0] * (1 + float(percent) / 100), n[1]) == core.rounded(n[0], n[1]) for _, _, o, n in numbers)
            if best is None or fits > best[2]:
                best = ['percent', core.number_text(float(percent), 0), fits]
    amounts = collections.Counter(core.number_text(float(core.rounded(y[0] - x[0], max(x[1], y[1]))), 0) for _, _, x, y in numbers)
    amount, count = min(amounts.items(), key=lambda a: (-a[1], a[0]))
    if best is None or count > best[2]:
        best = ['amount', amount, count]
    return best if best[2] * 2 > len(numbers) else None


def _part(pairs):
    """[old, new, count]: the same words were replaced in more than half of the texts, as Find and Replace does it"""
    found = collections.Counter()
    for a, b in pairs:
        left = 0
        while left < min(len(a), len(b)) and a[left] == b[left]:
            left += 1
        right = 0
        while right < min(len(a), len(b)) - left and a[-1 - right] == b[-1 - right]:
            right += 1
        while left and a[left - 1].isalnum():                       # whole words, not letters
            left -= 1
        while right and a[-right].isalnum():
            right -= 1
        found[a[left:len(a) - right], b[left:len(b) - right]] += 1
    (a, b), count = min(found.items(), key=lambda f: (-f[1], f[0]))
    return [a, b, count] if count * 2 > len(pairs) and a else None


# ================================================================ in English

LOOK = {'title': 'the name of the column', 'empty': 'empty now', 'twice': 'stands there twice now', 'zero': 'is 0 now', 'sign': 'plus and minus changed',
        'high': '{n} times as high', 'low': 'only 1/{n} of it', 'space': 'only spaces changed', 'break': 'with a line break',
        'hidden': 'hidden in Excel', 'length': 'longer or shorter than all others here', 'year': 'far away from all other days here',
        'edge': 'begins or ends with a space'}


# every kind of question: what is wrong, in one line. The same sentence stands above the answers in the window
KIND = {
    'apostrophe': "Other values here begin with ', and Excel takes this sign away",
    'head': 'The titles do not stand at the top any more', 'alone': 'Only this column was sorted or pushed down, so its values stand beside other rows now',
    'column': 'The CSV does not have this column', 'error': 'Excel shows an error', 'no-result': 'A formula without a result', 'stale': 'Excel did not calculate again, so the result can be old',
    'long': 'More than 15 digits: Excel has changed the last ones', 'twin': 'The same number, written in another way', 'zeros': 'Shorter than all others, perhaps a zero in front is lost',
    'plus': 'Other numbers here begin with +, and Excel drops this sign',
    'date': 'Excel made a date of it', 'maybe-date': 'This number looks like a date', 'percent': 'A percentage', 'truth': 'Excel made TRUE or FALSE of it',
    'form': 'Excel shows something else than the number in the cell', 'decimals': 'More digits after the point than this column has', 'comma': 'This column writes numbers with commas',
    'spelling': '1.1 and 1.10 are two different things in this column', 'digits': 'Arabic digits, but this column has 0 to 9', 'far': 'More than 10 times as high as any other number here',
    'word': 'This does not fit to the column', 'hidden': 'Holds a character that nobody sees', 'equals': 'Starts with =, and other programs could take it for a formula',
    'letters': 'The alphabet of this file does not have one of these letters', 'merged': 'Cells were merged, and Excel keeps only the first value', 'titles': '"Format as Table" changed the title',
    'shifted-row': 'The cells of this row moved to the left or right, so its values stand below other titles now',
    'emptied-row': 'Every cell of this row is empty now', 'blank-row': 'An empty row between the others', 'total-row': 'This looks like a row with totals', 'loose-row': 'This does not look like a row of the list'}
STAYS = {'keep': '{old} stays', 'empty': 'left empty', 'out': 'left out', 'top': 'put back at the top', 'new': 'written as {now}', 'form': 'written in the form of the column', 'in': 'written', 'text': 'typed by you'}


def count(n, one, more):
    return '%s %s' % (format(n, ','), one if n == 1 else more)


def visible(text):
    """What nobody would see is made visible"""
    if text == '':
        return '(empty)'
    number = lambda m: ''.join('<U+%04X>' % ord(c) for c in m.group())
    text = text.replace('\r\n', '\n').replace('\n', '\u23ce').replace('\t', '\u2192')
    text = re.sub('^ +| +$', lambda m: '\u00b7' * len(m.group()), text)
    return re.sub('[\u0085\u2028\u2029]', number, core._hidden.sub(number, text))


def short(text):
    return text if len(text) <= 60 else text[:57] + '...'


def show(text):
    return short(visible(text))


def show_pair(old, new):
    """The old and the new text beside each other. Would they look the same, both are cut in front instead"""
    both = [visible(old), visible(new)]
    shown = [short(text) for text in both]
    if shown[0] != shown[1] or both[0] == both[1]:
        return shown
    same = next(n for n, (a, b) in enumerate(itertools.zip_longest(*both)) if a != b)
    return [short('...' + text[max(same - 20, 0):]) for text in both]


def head(g, file):
    c = g['counts']
    parts = [count(n, *words) for n, words in (
        (c['cells'], ('cell changed', 'cells changed')), (c['added'], ('row added', 'rows added')), (c['removed'], ('row removed', 'rows removed')),
        (c['columns'], ('column added', 'columns added')), (c['unclear'], ('value is not clear', 'values are not clear'))) if n]
    return '%s: %s' % (file, ', '.join(parts) or ('only the order of the rows is new' if c['moved'] else 'nothing changed'))


def words(result, file='orders.csv', limit=3):
    """The whole list as lines of text. The window shows the same groups in the same order"""
    g, table = groups(result), result.table
    lines = [head(g, file)]
    title = result.review.title
    where = lambda c: 'the titles' if table.titles and c.get('old row') == table.head + 1 else (
        '%s %s' % (title(g['key']), show(c['name'])) if g['key'] and c['name'] else 'row %d' % (c.get('row') or c['old row'])) + (' (%s)' % show(c['called']) if c['called'] else '')

    def cell(c):
        look = ', '.join(LOOK[l[0]].format(n=format(l[1], ',') if len(l) > 1 else '') for l in c['look'])
        return '    %s, %s: %s \u2192 %s%s' % (where(c), title(c['column']), *show_pair(c['old'], c['new']), '   (%s)' % look if look else '')

    def column(c):
        if c['count'] <= limit:                                     # three lines need no summary
            return []
        text = '  %s: %s' % (title(c['column']), count(c['count'], 'cell', 'cells'))
        more = []
        if c['up'] or c['down']:
            more.append('%s up, %s down' % (format(c['up'], ','), format(c['down'], ',')))
        if c['step']:
            kind, value, n = c['step']
            more.append('%s by %s%s' % ('all' if n == c['count'] else 'most', value, ' %' if kind == 'percent' else ''))
        more += ['%s \u2192 %s, %s' % (*show_pair(a, b), count(n, 'time', 'times')) for a, b, n in c['same']]
        if c['part']:
            more.append('"%s" became "%s", %s' % (c['part'][0], c['part'][1], count(c['part'][2], 'time', 'times')))
        more += ['%s %s' % (format(c[k], ','), t) for k, t in (('filled', 'were empty'), ('emptied', 'are empty now')) if c[k]]
        more += ['%s %s' % (format(n, ','), LOOK[k].replace('{n} times as high', '10 times as high or more').replace('only 1/{n} of it', '1/10 or less'))
                 for k, n in c['look'] if k not in ('empty',)]
        return [text + (' (%s)' % ', '.join(more) if more else '')]

    def question(q, i):
        where_now = 'column %s' % core.column_letters(-q['column']) if q['kind'] == 'column' else (
            ', '.join(([where(i)] if i['row'] else []) + ([title(q['column'])] if q['column'] else [])))
        old, now = show_pair(i['old'] or '', i['now']) if q['kind'] != 'blank-row' else ('', '')
        done = STAYS[i['answer']].format(old=old, now=now) if i['answer'] else 'open'
        return '    %s%s   %s' % (where_now, ': Excel has %s' % now if now else '', '(%s)' % done)

    for heading, settled in (('Not clear, please decide', False), ('Decided', True)):
        some = [(q, [i for i in q['examples'] if bool(i['answer']) == settled]) for q in g['unclear'] if (q['count'] > q['open'] if settled else q['open'])]
        if some:
            lines.append('%s:' % heading)
        for q, items in some:
            n = q['count'] - q['open'] if settled else q['open']
            lines.append('  %s%s' % (KIND[q['kind']], '' if n == 1 else ': %s' % count(n, 'case', 'cases')))
            lines += [question(q, i) for i in items] + (['    and %s more' % format(n - len(items), ',')] if n > len(items) else [])
    if g['waiting']:
        n = g['counts']['waiting']
        lines.append('Wait for these answers, because half a row is a wrong row:')
        lines += ['    %s: %s' % (where(w), 'new row' if 'row' in w else 'removed row') if 'cells' in w else cell(w) for w in g['waiting'][:limit if n > FEW else FEW]] + (['    and %s more' % format(n - limit, ',')] if n > FEW else [])
    for name, group in (('Look at these first', g['first']), ('Changed', g['cells'])):
        if group:
            lines.append('%s:' % name)
            for c in group:
                if g['few']:
                    lines.append(cell(c))
                else:
                    lines += column(c) + [cell(e) for e in c['examples'][:limit]]
    for name, rows in (('Added', result.added), ('Removed', result.removed)):
        if rows:
            lines.append('%s:' % name)
            lines += ['    row %d: %s%s' % (r.get('row', r.get('old row')), ' | '.join(map(show, r['cells'])),
                                            '   (%s)' % ', '.join(LOOK[l[0]] for l in r['look']) if r.get('look') else '')
                      for r in sorted(rows, key=lambda r: not r.get('look'))[:FEW if len(rows) <= FEW else limit]]
            if len(rows) > FEW:
                lines.append('    and %s more' % format(len(rows) - limit, ','))
    if result.moved:
        by = result.moved_by
        lines.append('Order: %s%s' % (
            'sorted by %s%s' % (title(by['column']), ', highest first' if by['down'] else '') if by else count(result.moved, 'row stands', 'rows stand') + ' in another place',
            '. The file keeps its old order' if result.order == 'old' else ''))
    return lines
