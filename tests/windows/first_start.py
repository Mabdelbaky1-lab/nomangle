"""The first start, the entry under "Open with", and the way out again.

    python tests/windows/first_start.py target/release/nomangle.exe --no-excel      a PC without a program for .xlsx
    python tests/windows/first_start.py target/release/nomangle.exe                 start, sample, entry, "remove"

The entry is not only looked up in the registry: Windows itself is asked which programs it shows under "Open with" for a .csv file. And the .csv
files belong to another program here, as on a PC with Excel, so a real double click can show that they still do.
"""
import argparse
import contextlib
import json
import pathlib
import subprocess
import sys
import time

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import win                                                                          # noqa: E402
from like_excel import OPENED, OPEN_WITH, SAMPLE, WRITE, Editor, NoMangle, edit, register, terminal                 # noqa: E402

KEYS = (r'Software\Classes\NoMangle.csv', r'Software\Classes\Applications\nomangle.exe', r'Software\NoMangle')
VALUES = ((r'Software\Classes\.csv\OpenWithProgids', 'NoMangle.csv'), (r'Software\RegisteredApplications', 'NoMangle'))
PRICE = 'E5'                                                                        # of one product in the sample
TOP = pathlib.Path(__file__).resolve().parents[2]
BEFORE = {'en': TOP / 'sample' / 'sample-products.csv', 'ar': TOP / 'sample' / 'sample-products-ar.csv'}
AFTER = {'en': TOP / 'compare' / 'with-nomangle.csv', 'ar': TOP / 'compare' / 'with-nomangle-ar.csv'}        # the README: "One price changed"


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


@contextlib.contextmanager
def csv_belongs_to_excel():
    """to the one that like_excel.py plays. It writes down what Windows gives it to open"""
    import winreg
    with winreg.CreateKey(winreg.HKEY_CURRENT_USER, r'Software\Classes\.csv') as key:
        winreg.SetValueEx(key, None, 0, winreg.REG_SZ, 'NoMangleTest.xlsx')
        win.ctypes.WinDLL('shell32').SHChangeNotify(0x08000000, 0, None, None)
        try:
            yield
        finally:
            winreg.DeleteValue(key, None)


def double_click(file):
    """asks Windows for the same as a double click, with the rights of a normal person"""
    before, python = set(OPENED.glob('*.txt')), pathlib.Path(sys.executable).with_name('pythonw.exe')
    win.start([python, '-c', 'import os, sys; os.startfile(sys.argv[1])', file])
    new = win.wait('a double click opens a CSV with the program of this PC', 20, lambda: set(OPENED.glob('*.txt')) - before)
    assert new.pop().read_text('utf-8') == str(file)


def is_shown(folder, wanted):
    """Waits until Windows shows our program under "Open with" for a .csv file, by its exact name, or no program of ours any more. wanted: its path,
    or None. A new program with normal rights asks each time, as the Explorer is one"""
    ask = 'import json, pathlib, sys; sys.path.insert(0, sys.argv[1]); import win; pathlib.Path(sys.argv[2]).write_text(json.dumps(win.handlers(".csv")))'
    answer, python, told = folder / 'open with.json', pathlib.Path(sys.executable).with_name('pythonw.exe'), {}

    def is_so():
        told.clear()
        assert win.start([python, '-c', ask, pathlib.Path(__file__).resolve().parent, answer]).end(30) == 0, 'Windows gives no list'
        told.update(json.loads(answer.read_text()))
        answer.unlink()
        ours = [(name, path.lower()) for name, path in told.items() if 'nomangle' in (name + path.rpartition('\\')[2]).lower()]
        return ours == ([('NoMangle', str(wanted).lower())] if wanted else [])

    try:
        win.wait('"Open with" shows %s' % (wanted or 'nothing of ours'), 20, is_so, 1)
    except AssertionError as reason:
        raise AssertionError('%s. It shows: %s' % (reason, ascii(told))) from None     # ascii: also what nobody can see


def clean():
    """after a mistake in the middle: the next script must not find what this one has left behind"""
    for words in [[key] for key in KEYS] + [[key, '/v', value] for key, value in VALUES]:
        subprocess.run(['reg', 'delete', 'HKCU\\' + words[0], *words[1:], '/f'], capture_output=True)


def no_excel(exe, csv, folder, running):
    file, before = folder / csv.name, csv.read_bytes()
    file.write_bytes(before)
    program = win.start([exe, file, '--lang', 'en'], {'NOMANGLE_HOME': folder / 'home'})
    running.append(program.stop)
    window = win.wait('a window that explains it', 20, lambda: next(iter(win.windows(program.pid)), None))
    told = win.reader(program.pid)
    assert '.xlsx' in told, 'the window does not say what is missing: ' + told
    win.close(window)
    code = program.end(20)
    assert code == 2, 'the program ended with %d, not with 2' % code
    assert file.read_bytes() == before
    assert [path.name for path in folder.iterdir()] == [file.name], 'nothing was opened, and yet something of ours is there'


def first_start(exe, home, language, wants_entry, running):
    """Somebody starts the program for the first time and takes the sample. Without the entry he only looks at it, else he changes a price and writes
    it. -> the sample"""
    assert not entries(), 'not a clean PC: %s' % entries()
    is_shown(home.parent, None)
    running.append(clean)
    nm = NoMangle(exe, None, home, language)
    running.append(nm.program.stop)
    window = nm.window()
    assert win.is_ticked(window, OPEN_WITH), 'the box for "Open with" is missing, or it has no tick'
    if not wants_entry:
        win.press(window, OPEN_WITH)
        win.wait('the tick is out', 10, lambda: not win.is_ticked(window, OPEN_WITH))
    assert not entries(), 'something was written before the person has gone on'

    win.press(window, SAMPLE)
    excel = Editor(nm.workbook(), 'delete')
    excel.open()
    running.append(excel.let_go)
    assert len(entries()) == (len(KEYS + VALUES) if wants_entry else 0), 'in the registry: %s' % entries()
    is_shown(home.parent, exe if wants_entry else None)

    sample, = home.glob('*.csv')
    assert sample.read_bytes() == BEFORE[language].read_bytes(), 'this is another sample'
    if wants_entry:
        excel.save(edit(excel.path.read_bytes(), {PRICE: 14}))
        nm.next('changes', 0)
        win.press(nm.window(), WRITE)
        nm.next('written', 0)
    time.sleep(3)
    excel.close()
    code = nm.program.end(40)
    assert code == 0, 'the program ended with %d' % code
    assert sample.read_bytes() == (AFTER if wants_entry else BEFORE)[language].read_bytes(), 'the sample is not what it must be'
    return sample


def remove(exe, home):
    """-> what is left of ours afterwards"""
    code, told = terminal(exe, home, 'remove', '--lang', 'en')
    print(told)
    assert code == 0, '"remove" ended with %d' % code
    assert not entries(), 'still there after "remove": %s' % entries()
    is_shown(home.parent, None)
    return sorted(path.relative_to(home).as_posix() for path in home.rglob('*') if path.is_file())


def with_excel(exe, folder, running):
    csv = folder / 'my list.csv'
    csv.write_bytes(b'code,price\r\n0104,13.50\r\n')
    double_click(csv)

    first_start(exe, folder / 'without', 'ar', False, running)
    left = remove(exe, folder / 'without')
    assert not (folder / 'without').exists(), 'the sample was only looked at, and yet something is left: %s' % left

    sample = first_start(exe, folder / 'with', 'en', True, running)
    print('In HKEY_CURRENT_USER, after a yes to "Open with":\n  ' + '\n  '.join(entries()))
    import winreg
    command = winreg.QueryValue(winreg.HKEY_CURRENT_USER, KEYS[0] + r'\shell\open\command')
    assert command == '"%s" "%%1"' % exe, 'the command has to stand in quotation marks: ' + command
    double_click(csv)

    left = remove(exe, folder / 'with')
    print('Left after "remove":\n  ' + '\n  '.join(left))
    assert sample.read_bytes() == AFTER['en'].read_bytes(), '"remove" has touched a CSV'
    ours = [name for name in left if name != sample.name]
    assert ours and all(name.startswith('files/') for name in ours), 'only the earlier versions and the saved Excel file may stay'
    double_click(csv)
    code, told = terminal(exe, folder / 'with', 'undo', sample, '--lang', 'en')
    assert code == 0 and sample.read_bytes() == BEFORE['en'].read_bytes(), 'the earlier version cannot be brought back: ' + told


def main():
    words = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    words.add_argument('exe', type=pathlib.Path)
    words.add_argument('--csv', type=pathlib.Path, default=pathlib.Path('vectors/real-excel/1-utf8-bom-comma-crlf.csv'))
    words.add_argument('--no-excel', action='store_true')
    given, running = words.parse_args(), []
    folder = win.new_folder('nomangle first')
    try:
        if given.no_excel:
            no_excel(given.exe.resolve(), given.csv.resolve(), folder, running)
        else:
            register(True)
            try:
                with csv_belongs_to_excel():
                    with_excel(given.exe.resolve(), folder, running)
            finally:
                register(False)
    except (AssertionError, OSError, subprocess.TimeoutExpired) as reason:
        print('WRONG: %s' % reason)
        win.screen(str(folder / 'screen.png'))
        return 1
    finally:
        for stop in reversed(running):
            stop()
        win.keep(folder)
    print('ok')
    return 0


if __name__ == '__main__':
    sys.exit(main())
