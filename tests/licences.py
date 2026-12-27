"""THIRD-PARTY.txt names every crate that ends in nomangle.exe, and holds its licence word for word. Cargo and the folders of the crates say
what is right, not the program that writes the file.

    python3 tests/licences.py
"""
import json
import pathlib
import re
import subprocess
import sys

TOP = pathlib.Path(__file__).resolve().parent.parent
WINDOWS = 'x86_64-pc-windows-msvc'
ROW = re.compile(r'^(\S+) +(\d\S*) +(\S+(?: AND \S+)?) +(https://\S+)$', re.M)
SENTENCES = {
    'MIT': 'Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files',
    'Apache-2.0': 'Apache License Version 2.0, January 2004',
    'BSD-3-Clause': 'Redistribution and use in source and binary forms, with or without modification, are permitted',
    'Zlib': "This software is provided 'as-is', without any express or implied warranty",
}


def cargo(*words):
    return subprocess.run(['cargo', *words, '--locked'], cwd=TOP, check=True, stdout=subprocess.PIPE, encoding='utf-8').stdout


def in_the_exe():
    """-> {(name, version)}, of the .exe and of the library in the package for the Store, without our own crates and without what only runs while building"""
    lines = cargo('tree', '--package', 'nomangle', '--package', 'nomangle-menu', '--target', WINDOWS, '--edges', 'normal,no-proc-macro', '--prefix', 'none', '--format', '{p}')
    found = {tuple(re.match(r'(\S+) v(\S+)', line).groups()) for line in lines.splitlines() if line}
    return {crate for crate in found if not crate[0].startswith('nomangle')}


def plain(text):
    """Line ends, indents and widths may differ, words may not"""
    return ' '.join(text.split())


def its_licence(crate, licence):
    """-> the text of this licence in the folder of the crate"""
    folder = pathlib.Path(crate['manifest_path']).parent
    files = (plain(path.read_text('utf-8')) for path in sorted(folder.iterdir()) if path.is_file() and re.match(r'licen[cs]e|copying', path.name, re.I))
    return next((text for text in files if licence in SENTENCES and SENTENCES[licence] in text), None)


def main():
    text = (TOP / 'THIRD-PARTY.txt').read_text('utf-8')
    rows, words = ROW.findall(text), plain(text)
    named, wanted = {(name, version): licence for name, version, licence, _ in rows}, in_the_exe()
    crates = {(p['name'], p['version']): p for p in json.loads(cargo('metadata', '--format-version', '1', '--filter-platform', WINDOWS))['packages']}
    wrong = ['not in the file: %s %s' % crate for crate in sorted(wanted - set(named))]
    wrong += ['in the file, but not in the program: %s %s' % crate for crate in sorted(set(named) - wanted)]
    for crate in sorted(wanted & set(named)):
        licences, offered = named[crate].split(' AND '), crates[crate]['license']
        if not all(set(licences) & set(re.findall(r'[\w.-]+', part)) for part in offered.split(' AND ')):
            wrong.append('%s %s comes under %s, the file says %s' % (*crate, offered, named[crate]))
        for licence in licences:
            own = its_licence(crates[crate], licence)
            if own is None or own not in words:
                wrong.append('the text of %s for %s %s is not the one from its folder' % (licence, *crate))
    if plain((TOP / 'LICENSE').read_text('utf-8')) not in words:
        wrong.append('our own licence is not in the file')
    rust = re.search(r'^channel = "(.+)"$', (TOP / 'rust-toolchain.toml').read_text('utf-8'), re.M).group(1)
    if "Rust's standard library %s" % rust not in words:
        wrong.append("Rust's standard library %s is not in the file" % rust)
    print('\n'.join(wrong) or 'all %d crates of the program, each with its licence' % len(wanted))
    return 1 if wrong else 0


if __name__ == '__main__':
    sys.exit(main())
