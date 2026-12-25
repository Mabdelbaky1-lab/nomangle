#!/usr/bin/env python3
"""texts.csv + texts-to-add.csv + ... -> one table. A key that exists gets the new text, a new key stands behind the last one of its group.
    python3 -I merge_texts.py OUT.csv texts.csv more.csv [more.csv]"""
import csv, sys


def rows(name):
    with open(name, encoding='utf-8-sig', newline='') as f:
        return list(csv.reader(f))


def main(out, first, *more):
    table, new, changed = rows(first), 0, 0
    for name in more:
        for row in rows(name)[1:]:
            at = next((i for i, old in enumerate(table) if old[0] == row[0]), None)
            if at is not None:
                changed += table[at] != row
                table[at] = row
                continue
            parts = row[0].split('.')
            for n in range(len(parts) - 1, 0, -1):
                group = [i for i, old in enumerate(table) if old[0].split('.')[:n] == parts[:n]]
                if group:
                    break
            table.insert(group[-1] + 1 if group else len(table), row)
            new += 1
    with open(out, 'w', encoding='utf-8-sig', newline='') as f:
        csv.writer(f, lineterminator='\r\n').writerows(table)
    print('%d texts, %d of them new, %d changed' % (len(table) - 1, new, changed))


if __name__ == '__main__':
    main(*sys.argv[1:])
