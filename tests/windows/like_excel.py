"""Excel is not on GitHub's machines. This plays its part: it opens the workbook, locks it and saves it the way Excel does.

    python tests/windows/like_excel.py target/release/nomangle.exe

The program under test does not know that. Windows is told that .xlsx files belong to this script, so NoMangle starts it like Excel.
What Excel does is written in Microsoft's own article for Excel 2010 (whole workbook into a new file with a random name in the same
folder, delete the old one, rename the new one). Other people saw another order, so all three orders are played:

    delete    new file, delete the old one, give its name to the new one        (Microsoft's article)
    rename    new file, rename the old one to .tmp, name the new one, delete    (seen in 2019)
    replace   new file, ReplaceFile                                            (what Windows recommends)

The one thing that must never happen: Excel gets an error because we were reading, or asking Windows who has the workbook. "disturbed"
counts exactly that.

The last round has its CSV in a network folder of this machine, with the right that offices usually give there: "Change". It allows to
write files, but not to change who may read them, and a program that swaps files must cope with that.

After these ten calm days come the bad moments: see bad_moments.py.
"""
import argparse
import concurrent.futures
import contextlib
import functools
import io
import os
import pathlib
import random
import re
import shutil
import subprocess
import sys
import tempfile
import time
import traceback
import zipfile
from xml.sax.saxutils import escape

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import win                                                                          # noqa: E402

OPENED = pathlib.Path(tempfile.gettempdir()) / 'nomangle-test-opened'                 # one note for each workbook that Windows was asked to open
WRITE, LATER, OPEN, SAMPLE, MENU_ENTRY, WHAT_CHANGES, DECIDE = 1, 2, 20, 21, 22, 24, 40  # the numbers of the buttons, see `id` in crates/flow/src/page.rs
SHOWS = {'changes': 11, 'written': 15, 'nothing': 17}                               # state in the log -> what the window has then: the list, "Undo", "Minimise"


# ---------------------------------------------------------------- the workbook

def edit(workbook, cells):
    """-> the same .xlsx with other values in some cells. cells: {'G2': 14, 'C3': 'text'}. Without cells: saved without a change. The bytes
    are never the same as before, because the time of saving stands in them, as with Excel"""
    source, out = zipfile.ZipFile(io.BytesIO(workbook)), io.BytesIO()
    with zipfile.ZipFile(out, 'w', zipfile.ZIP_DEFLATED) as target:
        for name in source.namelist():
            data = source.read(name)
            if name == 'xl/worksheets/sheet1.xml':
                sheet = data.decode('utf-8')
                for place, value in cells.items():
                    found = re.search(r'<c r="%s"([^>]*?)(/>|>.*?</c>)' % place, sheet, re.S)
                    assert found, 'no cell %s in the workbook' % place
                    look = ''.join(re.findall(r' s="[0-9]+"', found.group(1)))
                    new = '<c r="%s"%s><v>%s</v></c>' % (place, look, value) if not isinstance(value, str) else \
                        '<c r="%s"%s t="inlineStr"><is><t xml:space="preserve">%s</t></is></c>' % (place, look, escape(value))
                    sheet = sheet[:found.start()] + new + sheet[found.end():]
                data = sheet.encode('utf-8')
            target.writestr(name, data)
    return out.getvalue()


# ---------------------------------------------------------------- the editor

class Editor:
    """Holds the workbook as Excel does: read and write for itself, only reading for others"""

    def __init__(self, path, order):
        self.path, self.order, self.handle, self.disturbed = pathlib.Path(path), order, None, []
        self.owner = self.path.with_name('~$' + self.path.name)

    def open(self, slow=0.0):
        self.handle = self._lock()
        time.sleep(slow)
        self.owner.write_bytes(b'\x04test' + b' ' * 160)                            # 165 bytes, as Excel's owner file

    def _lock(self):
        for _ in range(100):
            handle = win.kernel.CreateFileW(str(self.path), 0xC0000000, 1, None, 3, 0x80, None)      # GENERIC_READ|WRITE, FILE_SHARE_READ
            if handle not in (None, 2 ** 64 - 1, 2 ** 32 - 1):
                return handle
            self._error('open')
            time.sleep(0.02)
        raise AssertionError('the workbook cannot be opened again after saving')

    def _error(self, step):
        self.disturbed.append((step, win.ctypes.get_last_error()))

    def _do(self, step, function, *given):
        for _ in range(100):
            if function(*given):
                return
            self._error(step)
            time.sleep(0.02)
        raise AssertionError('Excel could not save: ' + step)

    def save(self, data, slow=0.0):
        k, new, old = win.kernel, self.path.with_name('%08X' % random.getrandbits(32)), self.path.with_suffix('.tmp')
        with open(new, 'xb') as file:
            for start in range(0, len(data), 65536):
                file.write(data[start:start + 65536])
                file.flush()
                time.sleep(slow)
        self.let_go()
        time.sleep(slow)
        if self.order == 'delete':
            self._do('delete', k.DeleteFileW, str(self.path))
            time.sleep(slow)
            self._do('name', k.MoveFileW, str(new), str(self.path))
        elif self.order == 'rename':
            self._do('put aside', k.MoveFileW, str(self.path), str(old))
            time.sleep(slow)
            self._do('name', k.MoveFileW, str(new), str(self.path))
            self._do('delete', k.DeleteFileW, str(old))
        else:
            self._do('replace', k.ReplaceFileW, str(self.path), str(new), None, 0, None, None)
        self.handle = self._lock()

    def let_go(self):
        if self.handle:
            win.kernel.CloseHandle(self.handle)
        self.handle = None

    def close(self, crash=False):
        self.let_go()
        if not crash:                                                               # after a crash the owner file stays behind
            self.owner.unlink()


# ---------------------------------------------------------------- the program under test

class NoMangle:
    def __init__(self, exe, csv, home, language='en', *more):
        """csv: None for a start without a file. more: files that are dropped on the program together with it"""
        self.home, self.log, self.old_notes = home, home / 'log.txt', set(OPENED.glob('*.txt'))
        self.program = win.start([exe] + ([csv] if csv else []) + list(more) + ['--lang', language], {'NOMANGLE_HOME': home})

    def states(self, state=None):
        """The log of the program: time, state, numbers. No names and no contents stand in it"""
        lines = self.log.read_text('utf-8').splitlines() if self.log.exists() else []
        found = [dict([('state', w[1])] + [p.split('=', 1) for p in w[2:]]) for w in (line.split() for line in lines) if len(w) > 1]
        return [f for f in found if state in (None, f['state'])]

    def next(self, state, before, seconds=30):
        """waits until the log has one more line with this state than before, and until the window takes a click: its new page may come later than
        the line, and is deaf for half a second, so that nobody answers or writes what he has not seen"""
        found = win.wait('"%s" in the log, there is %s' % (state, [s['state'] for s in self.states()]), seconds,
                         lambda: len(self.states(state)) > before and self.states(state)[-1])
        if state in SHOWS:                                                          # when more has happened since then, it shows that
            win.wait('the page for "%s"' % state, 20, lambda: self.states()[-1]['state'] != state or self.shows(SHOWS[state]))
        time.sleep(1)
        return found

    def opened(self):
        """the workbooks in the home of this program that Windows was asked to open since it started"""
        paths = [pathlib.Path(win.read(note).decode('utf-8')) for note in sorted(set(OPENED.glob('*.txt')) - self.old_notes)]
        return [path for path in paths if self.home.exists() and os.path.samefile(str(path.parent), str(self.home))]

    def workbook(self):
        return win.wait('the workbook opens', 30, self.opened)[0]

    def front(self):
        """the window that waits for an answer: ours, or a task dialog of Windows. EnumWindows begins with the one in front"""
        return next((w for w in win.windows(self.program.pid) if win.kind(w) in ('NoMangle', '#32770') and win.user.IsWindowEnabled(w)), None)

    def window(self):
        return win.wait('the window of NoMangle', 20, self.front)

    def shows(self, number):
        """whether the window has this control now"""
        window = self.front()
        control = window and win.control(window, number)
        return bool(control and win.user.IsWindowVisible(control))

    def refuse(self):
        """says "not now" until the program ends. It may ask once more, because Excel is closed and something is not written"""
        for _ in range(3):
            window = win.wait('the end, or one more question', 20, lambda: not self.program.running() or self.front())
            if window is True:
                return
            win.press(window, LATER)
            time.sleep(1)


def terminal(exe, home, *words):
    """for the commands that write into the terminal. -> exit code and text"""
    done = subprocess.run([str(exe)] + [str(w) for w in words], env=dict(os.environ, NOMANGLE_HOME=str(home)), capture_output=True, timeout=60)
    return done.returncode, done.stdout.decode('utf-8')


def rights(file, *more):
    """who may do what, without the note (I) that says whether a right comes from the folder: ReplaceFile may write that anew"""
    told = subprocess.run(['icacls', file.name] + list(more), cwd=str(file.parent), capture_output=True).stdout.decode('ascii', 'replace')
    return {line.replace(file.name, '').replace('(I)', '').strip() for line in told.splitlines() if ':(' in line}


def born(file):
    told = os.stat(str(file))
    return getattr(told, 'st_birthtime_ns', told.st_ctime_ns)                       # the second one until Python 3.11


@contextlib.contextmanager
def network(folder):
    """-> the same folder, seen through the network"""
    def shell(line):
        return subprocess.run(['powershell', '-NoProfile', '-NonInteractive', '-Command', "$ErrorActionPreference = 'Stop'; " + line], capture_output=True)

    name = 'nomangle-test-%d' % os.getpid()
    made = shell("$all = (New-Object Security.Principal.SecurityIdentifier 'S-1-1-0').Translate([Security.Principal.NTAccount]).Value; "
                 "New-SmbShare -Name '%s' -Path '%s' -ChangeAccess $all -Temporary" % (name, str(folder).replace("'", "''")))
    if made.returncode:
        raise AssertionError('no network folder (this needs an administrator): ' + made.stderr.decode('utf-8', 'replace').strip()[:300])
    try:
        yield pathlib.Path('//localhost/' + name)
    finally:
        shell("Remove-SmbShare -Name '%s' -Force" % name)


def play(exe, csv, folder, order, ending, real, running, seen=None):
    """running: a list for everything that must be stopped when something goes wrong. seen: the folder as the program gets it, if not folder"""
    file, before = folder / csv.name, csv.read_bytes()
    file.write_bytes(before)
    with open(str(file) + ':Zone.Identifier', 'w') as mark:
        mark.write('[ZoneTransfer]\r\nZoneId=3\r\n')
    if not seen:
        rights(file, '/grant', '*S-1-5-32-545:(RX)')                                # one right of its own, which must survive
    birthday, allowed = born(file), rights(file)
    assert allowed, 'icacls said nothing'
    nm = NoMangle(exe, (seen or folder) / file.name, folder / 'home')
    running.append(nm.program.stop)
    path = nm.workbook()
    assert path.read_bytes()[:2] == b'PK' and 'ZoneId=3' in open(str(path) + ':Zone.Identifier').read(), 'the download mark is lost'
    editor, first = Editor(path, order), path.read_bytes()
    editor.open()
    running.append(editor.let_go)

    editor.save(real or edit(first, {}))                                            # saved without a change, by the real Excel if we have it
    nm.next('nothing', 0)
    assert file.read_bytes() == before, 'the CSV changed without a change'

    one, two = edit(first, {'G2': 14}), edit(first, {'G2': 14, 'C3': 'Example Shop LLC'})
    editor.save(one, slow=0.3)                                                      # a slow disk: nobody may read half a file
    assert nm.next('changes', 0)['changed'] == '1'
    win.press(nm.window(), LATER)
    editor.save(two)
    assert nm.next('changes', 1)['changed'] == '2'
    assert file.read_bytes() == before, 'the CSV changed before the person said yes'
    win.press(nm.window(), WRITE)
    nm.next('written', 0)
    wanted = before.replace(b',13.50,910', b',14.00,910').replace(b',Example Shop Ltd,', b',Example Shop LLC,')
    assert wanted != before and file.read_bytes() == wanted, 'the CSV is not what it must be'
    copies = sorted((folder / 'home').glob('files/*/backup-*.csv'))
    assert copies and all('ZoneId=3' in open(str(copy) + ':Zone.Identifier').read() for copy in copies), 'an earlier version has lost the download mark'

    editor.save(edit(first, {}))                                                    # the person takes both changes back, after they were written
    assert nm.next('changes', 2)['changed'] == '2', 'the list must compare with the CSV that stands there now'
    win.press(nm.window(), WRITE)
    nm.next('written', 1)
    assert file.read_bytes() == before, 'what the person took back is still in the CSV'

    for number in range(100):                                                       # many quick saves: no error in Excel, the last one counts
        editor.save(edit(first, {'G2': 14, 'C3': 'Example Shop %d' % number}))
    time.sleep(3)
    win.wait('the program is quiet after 100 saves', 60, lambda: time.time() - nm.log.stat().st_mtime > 2)
    win.press(nm.window(), WRITE)
    nm.next('written', 2)
    assert file.read_bytes() == wanted.replace(b'Example Shop LLC', b'Example Shop 99'), 'the last save was not written'

    if ending == 'a question is open':
        count = len(nm.states('changes'))
        editor.save(edit(first, {'G2': 15, 'C3': 'Example Shop 99'}))
        nm.next('changes', count)
    editor.close(crash=ending == 'Excel crashes')
    if ending == 'a question is open':
        time.sleep(5)
        assert nm.program.running(), 'the program ended although a change is not written'
        nm.refuse()
    if ending == 'Excel crashes':                                                   # its owner file is still there, so it may only be slow
        time.sleep(20)
        assert nm.program.running(), 'the program ended before it could know that Excel is gone'
    code, wish = nm.program.end(30), 4 if ending == 'a question is open' else 0
    assert code == wish, 'the program ended with %d, not with %d' % (code, wish)
    assert born(file) == birthday, 'the date of birth of the CSV is lost'
    assert rights(file) == allowed, 'the rights of the CSV are lost'
    assert 'ZoneId=3' in open(str(file) + ':Zone.Identifier').read(), 'the download mark of the CSV is lost'
    left = [p.name for p in folder.iterdir() if p.name not in (file.name, 'home')]
    assert not left, 'files stay behind next to the CSV: %s' % left
    assert not editor.disturbed, 'Excel was disturbed while saving: %s' % editor.disturbed[:5]
    return 'ok, 104 saves or more, Excel was never disturbed'


def side_by_side(rounds, top, at_once, only):
    """rounds: {name: function(folder, running)}. Each one has a program, a home and an Excel of its own, and most of its time is waiting. So several of
    them run at the same time, as on the PC of a person with several files. only: words in the names of the chosen ones. -> how many went wrong"""
    def one(name):
        folder, running = top / re.sub('[^ a-z0-9]', '', name.lower()), []
        folder.mkdir(parents=True)
        try:
            print('%-60s %s\n' % (name, rounds[name](folder, running)), end='', flush=True)
            return 0
        except Exception as reason:                                                 # whatever it is, the other rounds still count
            print('%-60s WRONG: %s\n%s' % (name, reason, ''.join(traceback.format_tb(reason.__traceback__))), end='', flush=True)
            win.screen(folder / 'screen.png')
            return 1
        finally:
            for stop in reversed(running):
                stop()

    sys.setswitchinterval(0.0005)                                                   # a round that waits for a short moment must not wait for the others
    with concurrent.futures.ThreadPoolExecutor(at_once) as pool:
        return sum(pool.map(one, [name for name in rounds if only in name]))


def register(on):
    import winreg
    keys = [r'Software\Classes\.xlsx', r'Software\Classes\NoMangleTest.xlsx\shell\open\command', r'Software\Classes\NoMangleTest.xlsx\shell\open',
            r'Software\Classes\NoMangleTest.xlsx\shell', r'Software\Classes\NoMangleTest.xlsx']
    shutil.rmtree(OPENED, ignore_errors=True)
    if on:
        OPENED.mkdir()
        with contextlib.suppress(FileNotFoundError):
            owner = winreg.QueryValue(winreg.HKEY_CURRENT_USER, keys[0])
            assert not owner, 'the .xlsx files of this PC already belong to ' + owner
        python = pathlib.Path(sys.executable).with_name('pythonw.exe')
        winreg.SetValue(winreg.HKEY_CURRENT_USER, keys[0], winreg.REG_SZ, 'NoMangleTest.xlsx')
        winreg.SetValue(winreg.HKEY_CURRENT_USER, keys[1], winreg.REG_SZ, '"%s" "%s" --opened "%%1"' % (python, os.path.abspath(__file__)))
    else:
        for key in keys:
            winreg.DeleteKey(winreg.HKEY_CURRENT_USER, key)
    win.ctypes.WinDLL('shell32').SHChangeNotify(0x08000000, 0, None, None)


def main():
    if sys.argv[1:2] == ['--opened']:                                               # Windows starts this instead of Excel
        part = OPENED / ('%d %d.part' % (time.time_ns(), os.getpid()))
        part.with_suffix('.package').write_text(win.package_of(-1) or '', 'utf-8')     # store.py asks for it
        part.write_text(sys.argv[2], 'utf-8')
        part.rename(part.with_suffix('.txt'))
        return 0
    words = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    words.add_argument('exe', type=pathlib.Path)
    words.add_argument('--csv', type=pathlib.Path, default=pathlib.Path('vectors/real-excel/1-utf8-bom-comma-crlf.csv'))
    words.add_argument('--real', type=pathlib.Path, default=pathlib.Path('vectors/real-excel/1-same.xlsx'), help='saved by the real Excel')
    words.add_argument('--only', default='', help='only the rounds with these words in their names')
    words.add_argument('--yes-change-this-pc', action='store_true', help='.xlsx files belong to this script while it runs')
    given = words.parse_args()
    if not (os.environ.get('GITHUB_ACTIONS') or given.yes_change_this_pc):
        sys.exit('This test takes the .xlsx files of this PC for a few minutes. Start it with --yes-change-this-pc if that is all right.')
    import bad_moments                                                              # not above: it takes its Excel from here
    exe, top = given.exe.resolve(), win.new_folder('nomangle like excel')
    real = given.real.read_bytes() if given.real.exists() else None
    place = top / 'قائمة الأسعار'                                                     # a space and Arabic letters in the path

    def day(order, ending, where, folder, running):
        with contextlib.nullcontext() if where == 'on this PC' else network(top) as share:
            return play(exe, given.csv.resolve(), folder, order, ending, real, running, share and share / folder.relative_to(top))

    days = [(order, ending, 'on this PC') for order in ('delete', 'rename', 'replace') for ending in ('Excel is closed', 'Excel crashes', 'a question is open')]
    days.append(('rename', 'Excel is closed', 'in a network folder'))
    register(True)
    try:
        bad = side_by_side({', '.join(one): functools.partial(day, *one) for one in days}, place, 4, given.only)
        bad += side_by_side(bad_moments.rounds(exe), place, bad_moments.AT_ONCE, given.only)
    finally:
        register(False)
        win.keep(top)
    return 1 if bad else 0


if __name__ == '__main__':
    sys.exit(main())
