#!/usr/bin/env python3
"""nomangle.py: the reference on the command line. For tests and attacks, not the product.

    python3 nomangle.py open  orders.csv orders.xlsx --note orders.json      writes the workbook for Excel
    python3 nomangle.py back  orders.xlsx orders.csv new.csv --note orders.json     lists the changes, writes new.csv
    python3 nomangle.py check orders.csv                                     what Excel alone would damage

back: --answers suggested | file.json   answers the questions, as [[kind, column, row or null, answer], ...]
      --order old | new                 after sorting in Excel: the rows in their old or in their new order
      --rest wait | stay                a question is open. wait: nothing is written. stay: only its row waits
      --report file.json                all facts of the change list
Exit code 0: done, 2: refused, 4: a question is open, 3: anything unexpected."""
import argparse
import json
import os
import sys
import traceback

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))  # -I leaves the folder out
import changes  # noqa: E402
import damage  # noqa: E402
import nomangle_core as core  # noqa: E402


def read(path):
    with open(path, 'rb') as f:
        return f.read()


def write(path, data):
    with open(path, 'wb') as f:
        f.write(data)


def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__.split('\n')[0])
    p.add_argument('what', choices=('open', 'back', 'check'))
    p.add_argument('files', nargs='+')
    p.add_argument('--note')
    p.add_argument('--letters')
    p.add_argument('--separator')
    p.add_argument('--answers')
    p.add_argument('--order', default='old', choices=('new', 'old'))
    p.add_argument('--rest', default='wait', choices=('wait', 'stay'))
    p.add_argument('--columns', default='added', help='what may happen to columns: added, moved, deleted, with commas')
    p.add_argument('--report')
    a = p.parse_args(argv)
    try:
        if a.what == 'open':
            table = core.Table(read(a.files[0]), letters=a.letters, separator=a.separator)
            write(a.files[1], core.workbook_bytes(table, core.sheet_name(a.files[0])))
            if a.note:
                write(a.note, json.dumps(table.note()).encode())
            print('%s, separator %r, %d rows, %d columns' % (table.letters.name, table.separator, len(table.raw), table.width))
        elif a.what == 'check':
            table = core.Table(read(a.files[0]), letters=a.letters, separator=a.separator)
            found = damage.damage(table)
            for kind, (count, first) in found['cells'].items():
                print('%-8s %6d   %s' % (kind, count, ', '.join('%s \u2192 %s' % (b, x) for _, _, b, x in first)))
            print('whole file: %s' % (', '.join(found['file']) or 'nothing'))
        else:
            note = json.loads(read(a.note)) if a.note else None
            answers = json.loads(read(a.answers)) if a.answers and a.answers != 'suggested' else a.answers
            result = core.Review(read(a.files[0]), read(a.files[1]), note, a.columns.split(',')).result(answers, a.order, a.rest)
            print('\n'.join(changes.words(result, a.files[1].replace('\\', '/').rsplit('/', 1)[-1])))
            if a.report:
                write(a.report, json.dumps(result.report(), ensure_ascii=False, indent=1).encode('utf-8'))
            if result.csv is not None:
                write(a.files[2], result.csv)
            if result.open:
                for q in result.questions():
                    for i in q['items'][:5]:
                        if i['answer'] is None:
                            print('?  %s, column %s, row %s: %r, in the file %r. Answers: %s' % (
                                q['kind'], q['column'], i['row'], i['now'], i['old'], ', '.join('%s=%r' % tuple(o) for o in i['options'])))
                print('Nothing was written.' if result.csv is None else 'Everything else was written.')
                return 4
    except core.Refused as e:
        print('refused (%s): %s' % (e.code, e), file=sys.stderr)
        return 2
    except Exception:
        traceback.print_exc()
        return 3
    return 0


if __name__ == '__main__':
    sys.exit(main())
