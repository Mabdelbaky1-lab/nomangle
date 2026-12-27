#!/usr/bin/env python3
"""Writes THIRD-PARTY.txt: who else wrote what is inside nomangle.exe, and under which licence, word for word.

    python3 -I tools/licences.py          after every change of Cargo.lock or of the version of Rust

The texts come from the folders of the crates, the notices of Rust's own library from the toolchain. When something comes in that nobody has
looked at yet, this program stops instead of guessing. tests/licences.py checks the result against cargo, without this program."""
import html
import json
import pathlib
import re
import subprocess
import sys
import textwrap

TOP = pathlib.Path(__file__).resolve().parent.parent
WINDOWS = 'x86_64-pc-windows-msvc'
WIDTH = 100
CHOICE = ('MIT', 'Apache-2.0', 'BSD-3-Clause', 'Zlib')               # when a crate leaves a choice: the first one of these
KNOWN_BY = {'MIT': 'Permission is hereby granted, free of charge', 'Apache-2.0': 'Apache License', 'BSD-3-Clause': 'Neither the name of',
            'Zlib': 'This software is provided'}
OWNER = re.compile(r'^\s*(copyright|\(c\)) .*\w', re.I | re.M)

RUST_TEXTS = {'Apache-2.0 OR MIT': 'MIT.txt', 'Unicode-3.0': 'Unicode-3.0.txt', 'Apache-2.0 WITH LLVM-exception AND (Apache-2.0 OR MIT)': 'LLVM-exception.txt'}
NOT_ON_WINDOWS = ('library/std/src/sys/sync/mutex/fuchsia.rs',)
# The crates inside Rust's library for Windows: their versions can be read in the .rlib files of the toolchain, below lib/rustlib/x86_64-pc-windows-msvc
IN_RUST = {'cfg-if-1.0.4': 'LICENSE-MIT', 'hashbrown-0.17.1': 'LICENSE-MIT', 'rustc-demangle-0.1.28': 'LICENSE-MIT', 'windows-link-0.2.1': 'license-mit',
           'libm-0.2.16': 'LICENSE.txt'}


def run(*words):
    return subprocess.run(words, cwd=TOP, check=True, stdout=subprocess.PIPE, encoding='utf-8').stdout


def tidy(text):
    return textwrap.dedent('\n'.join(line.rstrip() for line in text.splitlines())).strip('\n')


def crates_in_the_exe():
    """-> the crates as cargo describes them, of the .exe and of the library in the package for the Store, without our own and without what only runs while building"""
    tree = run('cargo', 'tree', '--locked', '--package', 'nomangle', '--package', 'nomangle-menu', '--target', WINDOWS, '--edges', 'normal,no-proc-macro', '--prefix', 'none', '--format', '{p}')
    names = {tuple(line.split()[:2]) for line in tree.splitlines()}
    packages = json.loads(run('cargo', 'metadata', '--locked', '--format-version', '1', '--filter-platform', WINDOWS))['packages']
    return sorted((p for p in packages if (p['name'], 'v' + p['version']) in names and p['source']), key=lambda p: p['name'])


def chosen(expression):
    """(Apache-2.0 OR MIT) AND BSD-3-Clause -> MIT, BSD-3-Clause"""
    licences = []
    for part in expression.split(' AND '):
        offered = [licence for licence in CHOICE if licence in re.findall(r'[\w.-]+', part)]
        if not offered:
            sys.exit('a licence that nobody has looked at yet: ' + expression)
        licences.append(offered[0])
    return licences


def text_of(crate, licence):
    folder = pathlib.Path(crate['manifest_path']).parent
    texts = [path.read_text('utf-8') for path in sorted(folder.iterdir()) if path.is_file() and re.match('licen[cs]e', path.name, re.I)]
    texts = [text for text in texts if KNOWN_BY[licence] in text]
    if len(texts) != 1:
        sys.exit('%s: %d files with the licence %s' % (crate['name'], len(texts), licence))
    return tidy(texts[0])


def of_the_crates(crates):
    """-> (title, text) for each licence of each crate"""
    for crate in crates:
        for licence in chosen(crate['license']):
            title, text = '%s %s' % (crate['name'], crate['version']), text_of(crate, licence)
            if not OWNER.search(text) and crate['authors']:          # some licences name nobody: then the authors, as Cargo.toml has them
                title += ' by ' + ' and '.join(re.sub(' <.*', '', author) for author in crate['authors'])
            yield title, text


def of_rust():
    """-> (title, text) for everything that Rust says about its own library"""
    version = run('rustc', '--version').split()[1]
    folder = pathlib.Path(run('rustc', '--print', 'sysroot').strip()) / 'share' / 'doc' / 'rust'
    page = html.unescape((folder / 'COPYRIGHT-library.html').read_text('utf-8'))
    own, foreign = page[page.index('<h2 id="in-tree-files">'):].split('<h2 id="out-of-tree-dependencies">')
    owners = {licence: {} for licence in RUST_TEXTS}                 # licence -> {owner: the first place that names him}
    for block in own.split('<b>File/Directory:</b>')[1:]:
        place = re.search(r'<code>(.*?)</code>', block.split('License:')[0])
        place, licence = place.group(1) if place else '.', re.search(r'License:</b> (.*?)</p>', block).group(1)
        if place in NOT_ON_WINDOWS:
            continue
        if licence not in RUST_TEXTS:
            sys.exit("a licence in Rust's library that nobody has looked at yet: %s, %s" % (place, licence))
        for owner in re.findall(r'Copyright:</b> (.*?)</p>', block):
            owners[licence].setdefault(owner, place)
    for licence, names in owners.items():
        text = tidy((folder / 'licenses' / RUST_TEXTS[licence]).read_text('utf-8'))
        if licence == 'Apache-2.0 OR MIT':                           # this text of Rust is a form to fill in, in very long lines
            text = '\n\n'.join(textwrap.fill(part, 78) for part in text.split('\n\n') if '<year>' not in part)
        lines = ['Copyright: ' + owner + ('' if place == '.' else ' (%s)' % place) for owner, place in names.items()]
        yield "Rust's standard library %s: %s" % (version, licence), '\n'.join(lines) + '\n\n' + text
    for crate, file in IN_RUST.items():
        found = re.search(r'<h3>\W*%s</h3>.*?<code>%s</code></summary>\s*<pre>(.*?)</pre>' % (re.escape(crate), re.escape(file)), foreign, re.S)
        if not found:
            sys.exit("%s is not in Rust's library any more. Look into the new one, and correct IN_RUST" % crate)
        yield "%s %s, inside Rust's library" % tuple(crate.rsplit('-', 1)), tidy(found.group(1))


def main():
    crates, titles = crates_in_the_exe(), {}
    for title, text in (*of_the_crates(crates), *of_rust()):
        titles.setdefault(text, []).append(title)                    # the same text for several crates stands here once
    rows = ['%-20s %-8s %-21s %s' % row for row in [('Library', 'Version', 'Licence', 'Address')]
            + [(crate['name'], crate['version'], ' AND '.join(chosen(crate['license'])), crate['repository']) for crate in crates]]
    words = textwrap.fill("Inside nomangle.exe there is also the work of other people: the %d libraries in this table, and a part of Rust's own library. "
                          'All of them allow it, and we thank everybody who wrote them. When a licence leaves a choice, the table names the one that we took. '
                          'The texts stand below, as their authors wrote them.' % len(crates), WIDTH)
    more = textwrap.fill('What only helps to build or to test NoMangle is not named here, because nothing of it is in the program. The linker of Visual Studio '
                         "adds Microsoft's C runtime, so that the program needs no other file on the PC. Copyright (c) Microsoft Corporation.", WIDTH)
    line = '=' * WIDTH
    parts = ['NoMangle', line, '', tidy((TOP / 'LICENSE').read_text('utf-8')), '', '', 'The work of others', line, '', words, '', *rows, '', more, '']
    for text, names in titles.items():
        parts += ['', line, textwrap.fill('; '.join(names), WIDTH, break_on_hyphens=False), line, '', text, '']
    (TOP / 'THIRD-PARTY.txt').write_bytes('\n'.join(parts).encode('utf-8'))
    print('%d crates, %d different texts' % (len(crates), len(titles)))


if __name__ == '__main__':
    main()
