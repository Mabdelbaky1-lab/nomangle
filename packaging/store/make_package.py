"""Makes the package for the Microsoft Store out of the finished program. Needs Windows with its SDK, which GitHub's machines have.

    python packaging/store/make_package.py target/release target/store/NoMangle.msix
    python packaging/store/make_package.py target/release target/store/NoMangle.msix --identity packaging/store/identity.json

Without --identity it is a package only for tests. The Store takes a package only with the names that it has given to its owner itself. They are no
secret, because they stand in every package. Nobody has to sign it: Microsoft does that after its check.
"""
import argparse
import hashlib
import json
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile
from xml.sax.saxutils import escape

HERE = pathlib.Path(__file__).resolve().parent
TOP = HERE.parents[1]
FROM_THE_BUILD = 'nomangle.exe', 'nomangle_menu.dll'
FROM_THE_PROJECT = 'LICENSE', 'THIRD-PARTY.txt'


def tool(name):
    """the newest one of the SDKs on this PC"""
    found = pathlib.Path(r'C:\Program Files (x86)\Windows Kits\10\bin').glob('10.*/x64/%s.exe' % name)
    newest = sorted(found, key=lambda path: [int(n) for n in path.parts[-3].split('.')])
    assert newest, '%s.exe is missing: the Windows SDK is not installed' % name
    return newest[-1]


def run(name, *words):
    done = subprocess.run([str(tool(name)), *map(str, words)], capture_output=True, text=True, errors='replace')
    if done.returncode:
        raise SystemExit('%s ended with %d\n%s%s' % (name, done.returncode, done.stdout, done.stderr))
    return done.stdout


def version():
    return re.search(r'^version = "(\d+\.\d+\.\d+)"$', (TOP / 'Cargo.toml').read_text('utf-8'), re.M)[1]


def manifest(identity):
    text = (HERE / 'AppxManifest.xml').read_text('utf-8')
    for word, value in (('NAME', identity['name']), ('PUBLISHER', identity['publisher']), ('PUBLISHER_NAME', identity['publisher_name']), ('VERSION', version())):
        assert '@%s@' % word in text, word
        text = text.replace('@%s@' % word, escape(value, {'"': '&quot;'}))
    return text


def make(built, package, identity):
    with tempfile.TemporaryDirectory() as place:
        inside, plan = pathlib.Path(place) / 'inside', pathlib.Path(place) / 'plan.xml'
        inside.mkdir()
        for file in [built / name for name in FROM_THE_BUILD] + [TOP / name for name in FROM_THE_PROJECT]:
            shutil.copy2(file, inside)
        (inside / 'AppxManifest.xml').write_text(manifest(identity), 'utf-8')
        shutil.copytree(HERE / 'Assets', inside / 'Assets')
        words = pathlib.Path(place) / 'words'                                       # the sentences go into resources.pri, and the files need not be there
        shutil.copytree(inside, words)
        shutil.copytree(HERE / 'Strings', words / 'Strings')
        run('makepri', 'createconfig', '/cf', plan, '/dq', 'en-us', '/pv', '10.0.0', '/o')
        text = plan.read_text('utf-8')                                              # everything in one file: the Store knows only one package
        plan.write_text(re.sub(r'<packaging>.*?</packaging>', '', text, flags=re.S), 'utf-8')
        run('makepri', 'new', '/pr', words, '/cf', plan, '/mn', words / 'AppxManifest.xml', '/of', inside / 'resources.pri', '/o')
        package.parent.mkdir(parents=True, exist_ok=True)
        run('makeappx', 'pack', '/d', inside, '/p', package, '/o')                  # it also checks the manifest
        return sorted(path.relative_to(inside).as_posix() for path in inside.rglob('*') if path.is_file())


def main():
    words = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    words.add_argument('built', type=pathlib.Path, help='the folder with ' + ' and '.join(FROM_THE_BUILD))
    words.add_argument('package', type=pathlib.Path)
    words.add_argument('--identity', type=pathlib.Path, default=HERE / 'identity.test.json')
    given = words.parse_args()
    files = make(given.built.resolve(), given.package.resolve(), json.loads(given.identity.read_text('utf-8')))
    data = given.package.read_bytes()
    print('%s: version %s.0, %.1f MB, SHA-256 %s' % (given.package, version(), len(data) / 1e6, hashlib.sha256(data).hexdigest()))
    print('\n'.join('  ' + name for name in files))
    return 0


if __name__ == '__main__':
    sys.exit(main())
