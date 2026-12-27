"""Do the Python programs in reference/ still make exactly the files in vectors/? Rust and JavaScript are held to these files. Without this look the Python
programs could drift away from them, and the next time that somebody makes the files anew, a mistake would become the truth.

    python3 tests/vectors.py            takes about a minute

Packed files are compared unpacked: another zlib packs the same bytes in another way.
"""
import gzip
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile

TOP = pathlib.Path(__file__).resolve().parent.parent


def contents(folder):
    """-> {name: bytes}"""
    files = [path for path in sorted(folder.rglob('*')) if path.is_file()]
    return {path.relative_to(folder).as_posix(): gzip.decompress(path.read_bytes()) if path.suffix == '.gz' else path.read_bytes() for path in files}


def main():
    with tempfile.TemporaryDirectory() as place:
        copy = pathlib.Path(place) / 'vectors'
        shutil.copytree(TOP / 'vectors', copy)                      # some of them are only read: what the real Excel saved
        program = [sys.executable, '-I', '-B', str(TOP / 'reference' / 'make_vectors.py')]
        subprocess.run(program, check=True, stdout=subprocess.DEVNULL, env=dict(os.environ, VECTORS=str(copy)))
        kept, made = contents(TOP / 'vectors'), contents(copy)
    other = sorted(name for name in kept.keys() | made.keys() if kept.get(name) != made.get(name))
    print('\n'.join('another file comes out: ' + name for name in other) or 'the same %d files come out' % len(kept))
    return 1 if other else 0


if __name__ == '__main__':
    sys.exit(main())
