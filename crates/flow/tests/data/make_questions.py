#!/usr/bin/env python3
"""Takes one question of every shape out of the test files of the engine and writes them into questions.json, for tests/asking.rs.

    python3 -I crates/flow/tests/data/make_questions.py           write it
    python3 -I crates/flow/tests/data/make_questions.py --check   only say whether it is up to date

The shape is the kind, the answers in their order, the suggested one, and what is not there: the old row, the old text, the new one.
Rows and columns count from 1, as in the test files. A column below 0 is a new one, at this place of the sheet.
"""
import gzip
import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
VECTORS = HERE.parents[3] / 'vectors'
FILES = ('8-attacks', '16-books', '18-two-doubts')


def questions():
    for name in FILES:
        with gzip.open(VECTORS / (name + '.jsonl.gz'), 'rt', encoding='utf-8') as lines:
            next(lines)                                             # what the file proves
            for line in lines:
                report = json.loads(line).get('report') or {}
                yield from report.get('questions') or []


def shape(question, item):
    column = question['column']
    return (question['kind'], [choice for choice, _ in item['options']], item['suggested'], item['old row'] is None,
            item['old'] is None, item['now'] == '', item.get('count', 1) > 1, column is not None and column < 0)


def one_of_each():
    seen, found = [], []
    for question in questions():
        for item in question['items']:
            if shape(question, item) not in seen:
                seen.append(shape(question, item))
                found.append({'kind': question['kind'], 'column': question['column'], 'row': item['row'], 'old row': item['old row'],
                              'count': item.get('count', 1), 'old': item['old'], 'now': item['now'], 'options': item['options'],
                              'suggested': item['suggested']})
    return found


if __name__ == '__main__':
    lines = [json.dumps(question, ensure_ascii=False) for question in one_of_each()]
    text = '[\n' + ',\n'.join(lines) + '\n]\n'
    file = HERE / 'questions.json'
    if '--check' not in sys.argv:
        file.write_text(text, encoding='utf-8')
    elif not file.exists() or file.read_text(encoding='utf-8') != text:
        sys.exit('questions.json is not up to date')
    print('%d questions' % len(lines))
