#!/usr/bin/env python3
"""damage.py: what Excel alone would change when somebody opens the CSV with a double click and saves it.

Calculated from known behaviour, with English month names. It was NOT compared with a real Excel yet: chapter 12 of docs/core.md
says how to do that. When in doubt a cell is not counted, so the list says "at least"."""
import calendar
import collections
import re

import nomangle_core as core

Region = collections.namedtuple('Region', 'decimal list dates sign letters')
# decimal sign, list separator, order of a short date (dmy, mdy or ymd), its sign, old alphabet of this Windows
US = Region('.', ',', 'mdy', '/', 'windows-1252')
MONTHS = 'jan feb mar apr may jun jul aug sep oct nov dec'.split()
_month = '(jan(?:uary)?|feb(?:ruary)?|mar(?:ch)?|apr(?:il)?|may|june?|july?|aug(?:ust)?|sept?(?:ember)?|oct(?:ober)?|nov(?:ember)?|dec(?:ember)?)'
_named = re.compile('(?:%s[ -]?([0-9]{1,2})|([0-9]{1,2})[ -]?%s)\\Z' % (_month, _month), re.I)
_parts = re.compile('([0-9]{1,4})([-/])([0-9]{1,2})(?:\\2([0-9]{1,4}))?\\Z')


def general(value):
    """A number in the form General, as Excel saves it into a CSV: at most 11 characters, from 100,000,000,000 on with a power"""
    if not value:
        return '0'
    if abs(value) >= 1e11 or abs(value) < 1e-4:
        mantissa, power = ('%.5e' % value).split('e')
        mantissa = mantissa.rstrip('0').rstrip('.')
        return '%sE%s%02d' % (mantissa, power[0], int(power[1:]))
    room = 10 - len('%d' % abs(int(value)))                         # digits after the point: 11 characters with the point itself
    return core.number_text(float(core.rounded(value, max(0, room))), 0)


def alone(text, region=US):
    """-> (kind, text after Excel or None) or None when Excel leaves the text as it is"""
    if text[:1] == '=' and len(text) > 1:
        return 'formula', None
    t = text.strip(' ')
    n = t.replace(region.decimal, '.') if region.decimal != '.' and '.' not in t else t if region.decimal == '.' else ''
    if re.match(r'[+-]?[0-9]+(\.[0-9]+)?([eE][+-]?[0-9]{1,2})?\Z', n):
        if n[0] == '-' and not float(n) or not re.search('[eE]', n) and 0 < abs(float(n)) < 1e-4:
            return None                                             # -0 and tiny numbers: not sure what Excel writes
        after = general(float(n)).replace('.', region.decimal)
        if re.search('[eE]', n):                                    # Excel gives such a cell the form 0.00E+00
            after = re.sub('E([+-])([0-9])\\Z', 'E\\g<1>0\\2', '%.2E' % float(n)).replace('.', region.decimal)
        if after == text:
            return None
        whole = re.match('[0-9]*', n.lstrip('+-')).group()
        kind = ('spaces' if t != text else 'power' if re.search('[eE]', n) else 'plus' if n[0] == '+' else 'zeros' if len(whole) > 1 and whole[0] == '0' else
                'long' if len(whole) > 11 or not n[-1] == '0' or '.' not in n else 'trail')
        return kind, after
    after = _date(t, region)
    return ('date', after[0]) if after and after[0] != text else None


def _date(t, region):
    """-> [text after Excel, or None when the year decides] or None: no date"""
    m = _named.match(t)
    if m:
        month = MONTHS.index((m.group(1) or m.group(4))[:3].lower())
        number = int(m.group(2) or m.group(3))
        day = 1 <= number <= calendar.monthrange(2024, month + 1)[1]
        return ['%d-%s' % (number, MONTHS[month].title()) if day else '%s-%02d' % (MONTHS[month].title(), number)]
    m = _parts.match(t)
    if not m:
        return None
    a, b, c = m.group(1), m.group(3), m.group(4)
    if c is None:
        if len(a) > 2:
            return None
        day, month = (int(a), int(b)) if region.dates == 'dmy' else (int(b), int(a))
        if 1 <= month <= 12 and 1 <= day <= calendar.monthrange(2024, month)[1]:
            return ['%d-%s' % (day, MONTHS[month - 1].title())]
        return [None] if 1 <= min(day, month) <= 12 and max(day, month) <= 99 and min(day, month) > 0 else None
    if len(a) == 4 and len(c) <= 2:
        year, month, day = int(a), int(b), int(c)
    elif len(a) <= 2 and len(c) in (2, 4) and region.dates != 'ymd':
        day, month = (int(a), int(b)) if region.dates == 'dmy' else (int(b), int(a))
        year = int(c) if len(c) == 4 else 2000 + int(c) if int(c) < 30 else 1900 + int(c)
    else:
        return None
    if not (1900 <= year <= 9999 and 1 <= month <= 12 and 1 <= day <= calendar.monthrange(year, month)[1]):
        return None
    s = region.sign
    return ['%04d%s%02d%s%02d' % (year, s, month, s, day) if region.dates == 'ymd' else
            '%02d%s%02d%s%04d' % (day, s, month, s, year) if region.dates == 'dmy' else '%d%s%d%s%04d' % (month, s, day, s, year)]


def damage(table, region=US):
    """-> {'cells': {kind: [count, [[row, column, before, after], up to 3]]}, 'file': [kinds]}. When this Windows has another separator than the file,
    Excel does not split the lines: each one stands in one cell, a zero in front of it is a letter among others, and nothing is counted"""
    together = table.width > 1 and table.separator != region.list and not table.prefix
    cells = collections.OrderedDict((k, [0, []]) for k in ('zeros', 'plus', 'long', 'date', 'power', 'trail', 'formula', 'spaces'))
    for y, row in enumerate(table.text if not together else ()):
        for c, text in enumerate(row):
            found = alone(text, region)
            if found:
                cells[found[0]][0] += 1
                if len(cells[found[0]][1]) < 3:
                    cells[found[0]][1].append([y + 1, c + 1, text, found[1]])
    file = []
    if not table.letters.mark and not table.data.isascii() and table.letters.name != region.letters:
        file.append('letters')
    if together:
        file.append('sep')
    needed = re.compile('[' + re.escape(region.list) + '"\r\n]|\\A | \\Z')
    if not together and any(f[:1] == '"' and not needed.search(t) for raw, text in zip(table.raw, table.text) for f, t in zip(raw, text)):
        file.append('quotes')
    if any(e not in ('\r\n', '') for e in table.ends):
        file.append('lines')
    return collections.OrderedDict([('cells', collections.OrderedDict((k, v) for k, v in cells.items() if v[0])), ('file', file)])
