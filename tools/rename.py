#!/usr/bin/env python3
"""Gives the project another name, in all three spellings, before the first release:  python3 -I tools/rename.py NoMangle SameCSV [FOLDER]
Texts, file names and folder names. In the test files only what the program itself writes: its messages and the names of its files beside
the CSV. Shows what it did. Afterwards python3 -B -I reference/make_vectors.py makes the other test files again with the new name."""
import pathlib, subprocess, sys

LEAVE = {'.git', 'target', '__pycache__'}
IN_VECTORS = {'README.md', '0-messages.json', '13-commit.json'}


def main(old, new, folder='.'):
    root, changed, moved = pathlib.Path(folder), 0, 0
    pairs = [(old, new), (old.lower(), new.lower()), (old.upper(), new.upper())]
    paths = [p for p in sorted(root.rglob('*'), reverse=True) if not LEAVE & set(p.relative_to(root).parts)
             and ('vectors' not in p.relative_to(root).parts or p.name in IN_VECTORS)]
    for path in paths:
        if path.is_file():
            data = text = path.read_bytes()
            if b'\0' not in data[:4000]:
                for a, b in pairs:
                    text = text.replace(a.encode(), b.encode())
                if text != data:
                    path.write_bytes(text)
                    changed += 1
        name = path.name
        for a, b in pairs:
            name = name.replace(a, b)
        if name != path.name:
            path.rename(path.with_name(name))
            moved += 1
    print('%d files changed, %d renamed. Pictures with the name in them must be made again.' % (changed, moved))


if __name__ == '__main__':
    if len(sys.argv) not in (3, 4):
        sys.exit(__doc__)
    main(*sys.argv[1:])
