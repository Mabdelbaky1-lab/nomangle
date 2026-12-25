"""The first start, our command in the right-click menu, and the way out again.

    python tests/windows/first_start.py target/release/nomangle.exe --no-excel      a PC without a program for .xlsx, and without one for .csv
    python tests/windows/first_start.py target/release/nomangle.exe                 start, sample, entry, "remove"

The entry is not only looked up in the registry: Windows itself is asked what stands in the right-click menu of a CSV file, and which programs it
shows under "Open with". And a double click has to do the same as before: with a program for .csv files, as on a PC with Excel, and without one.
"""
import argparse
import contextlib
import json
import pathlib
import subprocess
import sys
import time

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import win                                                                          # noqa: E402
from like_excel import LATER, MENU_ENTRY, OPENED, SAMPLE, WHAT_CHANGES, WRITE, Editor, NoMangle, edit, register, terminal    # noqa: E402

KEYS = (r'Software\Classes\SystemFileAssociations\.csv\shell\NoMangle', r'Software\Classes\Applications\nomangle.exe')
COMMAND, REMOVE = 'Edit with NoMangle', 25
PRICE = 'E5'                                                                        # of one product in the sample
TOP = HERE.parents[1]
BEFORE = {'en': TOP / 'sample' / 'sample-products.csv', 'ar': TOP / 'sample' / 'sample-products-ar.csv'}
AFTER = {'en': TOP / 'compare' / 'with-nomangle.csv', 'ar': TOP / 'compare' / 'with-nomangle-ar.csv'}        # the README: "One price changed"
OUR_COMMAND = "import os, sys; os.startfile(sys.argv[2], 'NoMangle')"                 # one of the two clicks: "Edit with NoMangle"
OPEN_WITH = "import sys, time; sys.path.insert(0, sys.argv[1]); import win; win.open_with('NoMangle', sys.argv[2]); time.sleep(5)"         # the other one
MENU = """import json, pathlib, subprocess, sys
sys.path.insert(0, sys.argv[1])
import win
file, answer = pathlib.Path(sys.argv[2]), pathlib.Path(sys.argv[3])
ask = "(New-Object -ComObject Shell.Application).Namespace('%s').ParseName('%s').Verbs() | ForEach-Object { $_.Name }" % (file.parent, file.name)
told = subprocess.run(['powershell', '-NoProfile', '-NonInteractive', '-Command', ask], capture_output=True, creationflags=0x08000000).stdout
answer.write_text(json.dumps([win.handlers('.csv'), told.decode('ascii', 'replace').splitlines()]))"""


def entries():
    """our keys in the registry. The table "What it changes on your PC" of the README names the same"""
    import winreg
    found = []
    for key in KEYS:
        with contextlib.suppress(FileNotFoundError), winreg.OpenKey(winreg.HKEY_CURRENT_USER, key):
            found.append(key)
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


def like_the_explorer(script, *given, extra=None):
    """a few lines of Python with the rights of a normal person, in a new program: one that runs already may remember old answers of Windows"""
    return win.start([pathlib.Path(sys.executable).with_name('pythonw.exe'), '-c', script, *given], extra)


def double_click(file):
    """The program of this PC has to come. As soon as another one stands too near to it, Windows asks which one shall open the file"""
    before = set(OPENED.glob('*.txt'))
    like_the_explorer('import os, sys; os.startfile(sys.argv[1])', file)
    new = win.wait('a double click opens a CSV with the program of this PC', 20, lambda: set(OPENED.glob('*.txt')) - before)
    assert win.read(new.pop()).decode('utf-8') == str(file)


def started_by_a_double_click(file, ours):
    """-> what Windows starts when no program is set for .csv files: Notepad, its own question, or nothing. They are closed again"""
    def those():
        told = subprocess.run(['tasklist', '/fo', 'csv', '/nh'], capture_output=True).stdout.decode('ascii', 'replace')
        rows = [line.strip('"').lower().split('","') for line in told.splitlines()]
        return {row[1]: row[0] for row in rows if row[0] in ('notepad.exe', 'openwith.exe', ours)}

    before = those()
    like_the_explorer('import os, sys; os.startfile(sys.argv[1])', file)
    time.sleep(8)
    new = {pid: name for pid, name in those().items() if pid not in before}
    for pid in new:
        subprocess.run(['taskkill', '/f', '/pid', pid], capture_output=True)
    return sorted(new.values())


def is_shown(file, wanted):
    """Waits until Windows shows our command in the menu of this file and our program under "Open with", both by their exact names, or nothing of ours any
    more. wanted: the path of our program, or None"""
    answer, told = file.with_suffix('.json'), []

    def is_so():
        assert like_the_explorer(MENU, HERE, file, answer).end(60) == 0, 'Windows gives no list'
        told[:] = json.loads(answer.read_text())
        answer.unlink()
        apps, menu = told
        ours = [(name, path.lower()) for name, path in apps.items() if 'nomangle' in (name + path.rpartition('\\')[2]).lower()]
        commands = [name for name in menu if 'nomangle' in name.lower()]
        return (ours, commands) == (([('NoMangle', str(wanted).lower())], [COMMAND]) if wanted else ([], []))

    try:
        win.wait('Windows shows %s' % (wanted or 'nothing of ours'), 30, is_so, 1)
    except AssertionError as reason:
        raise AssertionError('%s. It shows: %s' % (reason, ascii(told))) from None     # ascii: also what nobody can see


def clean():
    """after a mistake in the middle: the next script must not find what this one has left behind, and no question of Windows above its windows"""
    for key in KEYS:
        subprocess.run(['reg', 'delete', 'HKCU\\' + key, '/f'], capture_output=True)
    subprocess.run(['taskkill', '/f', '/im', 'OpenWith.exe'], capture_output=True)


class StartedByWindows(NoMangle):
    """our program after a click in a menu of Windows"""

    def __init__(self, click, file, home):
        self.home, self.log, self.old_notes = home, home / 'log.txt', set(OPENED.glob('*.txt'))
        like_the_explorer(click, HERE, file, extra={'NOMANGLE_HOME': home})
        ours = win.wait('Windows starts our program', 20, lambda: next((w for w in win.windows() if win.kind(w) == 'NoMangle'), None))
        self.program = win.program_of(ours)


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


def no_program_for_csv(exe, folder, running):
    """Nothing is set for .csv files here, so Windows takes what it finds. That was never NoMangle, and with our entry it must not become NoMangle"""
    file, home = folder / 'my list.csv', folder / 'home'
    file.write_bytes(b'code,price\r\n0104,13.50\r\n')
    before = started_by_a_double_click(file, exe.name.lower())
    running.append(clean)
    nm = NoMangle(exe, None, home)
    running.append(nm.program.stop)
    win.press(nm.window(), WHAT_CHANGES)
    win.wait('what it changes on this PC', 20, lambda: nm.shows(REMOVE))
    assert not win.is_ticked(nm.window(), MENU_ENTRY)
    win.press(nm.window(), MENU_ENTRY)
    win.wait('the entry is made', 10, lambda: len(entries()) == len(KEYS))
    is_shown(file, exe)
    after = started_by_a_double_click(file, exe.name.lower())
    print('No program is set for .csv files. A double click starts %s, and with our entry %s' % (before or 'nothing', after or 'nothing'))
    assert after == before and exe.name.lower() not in after, 'a double click is not the same any more'
    win.press(nm.window(), LATER)
    win.wait('the first window again', 20, lambda: nm.shows(SAMPLE))
    win.close(nm.window())
    assert nm.program.end(20) == 0
    remove(exe, home, file)
    assert not home.exists(), 'nothing was opened, and yet something of ours is there'


def first_start(exe, home, csv, language, wants_entry, running):
    """Somebody starts the program for the first time and takes the sample. Without the entry he only looks at it, else he changes a price and writes
    it. -> the sample"""
    assert not entries(), 'not a clean PC: %s' % entries()
    is_shown(csv, None)
    running.append(clean)
    nm = NoMangle(exe, None, home, language)
    running.append(nm.program.stop)
    window = nm.window()
    assert win.is_ticked(window, MENU_ENTRY), 'the box for the right-click menu is missing, or it has no tick'
    if not wants_entry:
        win.press(window, MENU_ENTRY)
        win.wait('the tick is out', 10, lambda: not win.is_ticked(window, MENU_ENTRY))
    assert not entries(), 'something was written before the person has gone on'

    win.press(window, SAMPLE)
    excel = Editor(nm.workbook(), 'delete')
    excel.open()
    running.append(excel.let_go)
    assert len(entries()) == (len(KEYS) if wants_entry else 0), 'in the registry: %s' % entries()
    is_shown(csv, exe if wants_entry else None)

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


def remove(exe, home, csv):
    """-> what is left of ours afterwards"""
    code, told = terminal(exe, home, 'remove', '--lang', 'en')
    print(told)
    assert code == 0, '"remove" ended with %d' % code
    assert not entries(), 'still there after "remove": %s' % entries()
    is_shown(csv, None)
    return sorted(path.relative_to(home).as_posix() for path in home.rglob('*') if path.is_file())


def opened_by(click, csv, home, running):
    """Windows opens this file with our program. It has a space in its name. Nothing is changed, and the program ends by itself"""
    before, nm = csv.read_bytes(), StartedByWindows(click, csv, home)
    running.append(nm.program.stop)
    excel = Editor(nm.workbook(), 'delete')
    assert excel.path.name == csv.name + '.xlsx', 'our program has opened %s' % excel.path.name
    excel.open()
    running.append(excel.let_go)
    time.sleep(3)
    excel.close()
    code = nm.program.end(40)
    assert code == 0 and csv.read_bytes() == before, 'the program ended with %d' % code


def with_excel(exe, folder, running):
    csv = folder / 'my list.csv'
    csv.write_bytes(b'code,price\r\n0104,13.50\r\n')
    double_click(csv)

    first_start(exe, folder / 'without', csv, 'ar', False, running)
    left = remove(exe, folder / 'without', csv)
    assert not (folder / 'without').exists(), 'the sample was only looked at, and yet something is left: %s' % left

    sample = first_start(exe, folder / 'with', csv, 'en', True, running)
    print('In HKEY_CURRENT_USER, after a yes to the box:\n  ' + '\n  '.join(entries()))
    double_click(csv)
    for click in (OUR_COMMAND, OPEN_WITH):
        opened_by(click, csv, folder / 'with', running)
        double_click(csv)                                                           # Windows may remember what was used last

    left = remove(exe, folder / 'with', csv)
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
            no_program_for_csv(given.exe.resolve(), win.new_folder('nomangle no csv'), running)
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
