"""The first start, the entry under "Open with", and the way out again.

    python tests/windows/first_start.py target/release/nomangle.exe --no-excel      a PC without a program for .xlsx
    python tests/windows/first_start.py target/release/nomangle.exe                 start, sample, entry, "remove"

The entry is not only looked up in the registry. Windows itself is asked which programs it shows under "Open with" for a .csv file.
"""
import argparse
import contextlib
import pathlib
import subprocess
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import win                                                                          # noqa: E402
from like_excel import OPEN_WITH, SAMPLE, Editor, NoMangle, edit, register          # noqa: E402

KEYS = (r'Software\Classes\NoMangle.csv', r'Software\Classes\Applications\nomangle.exe', r'Software\NoMangle')
VALUES = ((r'Software\Classes\.csv\OpenWithProgids', 'NoMangle.csv'), (r'Software\RegisteredApplications', 'NoMangle'))


def entries():
    """everything of ours in the registry. The table "What it changes on your PC" of the README names the same"""
    import winreg
    found = []
    for key in KEYS:
        with contextlib.suppress(FileNotFoundError), winreg.OpenKey(winreg.HKEY_CURRENT_USER, key):
            found.append(key)
    for key, value in VALUES:
        with contextlib.suppress(FileNotFoundError), winreg.OpenKey(winreg.HKEY_CURRENT_USER, key) as opened:
            winreg.QueryValueEx(opened, value)
            found.append(key + ' : ' + value)
    return found


def standard():
    """the program for a double click on a .csv file: we never change it"""
    import winreg
    with contextlib.suppress(FileNotFoundError):
        return winreg.QueryValue(winreg.HKEY_CLASSES_ROOT, '.csv')
    return None


def no_excel(exe, csv, folder):
    file, before = folder / csv.name, csv.read_bytes()
    file.write_bytes(before)
    program = win.start([exe, file, '--lang', 'en'], {'NOMANGLE_HOME': folder / 'home'})
    try:
        window = win.wait('a window that explains it', 20, lambda: next(iter(win.windows(program.pid)), None))
        told = win.reader(program.pid)
        assert '.xlsx' in told, 'the window does not say what is missing: ' + told
        win.close(window)
        code = program.end(20)
        assert code == 2, 'the program ended with %d, not with 2' % code
    finally:
        program.stop()
    assert file.read_bytes() == before


def first_start(exe, folder):
    before, old = standard(), entries()
    assert not old and 'NoMangle' not in win.handlers('.csv'), 'not a clean PC: %s' % old
    nm = NoMangle(exe, None, folder / 'home')
    try:
        window = nm.window()
        assert win.control(window, OPEN_WITH), 'the box for "Open with" is missing'
        assert not entries(), 'something was written before the person said yes'
        win.press(window, SAMPLE)                                                   # the box is ticked, and the person goes on
        path = nm.workbook()
        editor = Editor(path, 'delete')
        editor.open()
        shown = win.handlers('.csv')
        assert shown.get('NoMangle', '').lower() == str(exe).lower(), '"Open with" does not show NoMangle: %s' % shown
        assert standard() == before, 'the standard program for .csv was changed'
        editor.save(edit(path.read_bytes(), {}))
        nm.next('nothing', 0)
        editor.close()
        assert nm.program.end(30) == 0
    finally:
        nm.program.stop()

    print('In HKEY_CURRENT_USER, after a yes to "Open with":\n  ' + '\n  '.join(entries()))
    import winreg
    command = winreg.QueryValue(winreg.HKEY_CURRENT_USER, KEYS[0] + r'\shell\open\command')
    assert command == '"%s" "%%1"' % exe, 'the command has to stand in quotation marks: ' + command

    done = subprocess.run([str(exe), 'remove', '--lang', 'en'], env=dict(win.os.environ, NOMANGLE_HOME=str(folder / 'home')), capture_output=True, timeout=60)
    assert done.returncode == 0, done.stdout
    assert not entries(), 'still there after "remove": %s' % entries()
    assert 'NoMangle' not in win.handlers('.csv') and standard() == before
    print(done.stdout.decode('utf-8'))


def main():
    words = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    words.add_argument('exe', type=pathlib.Path)
    words.add_argument('--csv', type=pathlib.Path, default=pathlib.Path('tests/data/real-excel/1-utf8-bom-comma-crlf.csv'))
    words.add_argument('--no-excel', action='store_true')
    given = words.parse_args()
    folder = win.new_folder('nomangle first')
    try:
        if given.no_excel:
            no_excel(given.exe.resolve(), given.csv.resolve(), folder)
        else:
            register(True)
            try:
                first_start(given.exe.resolve(), folder)
            finally:
                register(False)
    except (AssertionError, OSError) as reason:
        print('WRONG: %s' % reason)
        win.screen(str(folder / 'screen.png'))
        return 1
    finally:
        win.keep(folder)
    print('ok')
    return 0


if __name__ == '__main__':
    sys.exit(main())
