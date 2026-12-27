"""The package for the Microsoft Store, installed on a real Windows: the program in a terminal and in its window, "Edit with NoMangle" in the right-click
menu, a CSV in every kind of folder, a newer version in the middle of the work, and what is left when Windows has taken it away again.

    python tests/windows/store.py target/store/NoMangle.msix --built target/release

Only for a machine of its own. Windows installs only packages with a signature, so this script makes one with a name for tests and tells Windows to
trust it. For that it needs the rights of an administrator. And a program that Windows starts works in the folder of the person: there must be none yet.
At the end everything is taken away again.
"""
import argparse
import contextlib
import json
import os
import pathlib
import re
import shutil
import subprocess
import sys
import time
import uuid
from xml.etree import ElementTree

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import win                                                                          # noqa: E402
from bad_moments import ANSWER                                                      # noqa: E402
from first_start import AFTER, BEFORE, PRICE, csv_belongs_to_excel, double_click, entries, like_the_explorer    # noqa: E402
from like_excel import MENU_ENTRY, OPENED, SAMPLE, WHAT_CHANGES, WRITE, Editor, NoMangle, edit, register    # noqa: E402
from whole_way import said                                                          # noqa: E402

sys.path.insert(0, str(HERE.parents[1] / 'packaging' / 'store'))
import make_package                                                                 # noqa: E402

NAME, PUBLISHER = 'NoMangle.Test', 'CN=NoMangle Test'                                # as in packaging/store/identity.test.json
HOME = pathlib.Path.home() / 'NoMangle'
ALIAS = pathlib.Path(os.environ.get('LOCALAPPDATA', '.')) / 'Microsoft' / 'WindowsApps' / 'nomangle.exe'
ENTRY, EXPLORER_COMMAND = '66d4063f-ce25-4011-ac7d-605310161310', 'a08ce4d0-fa25-44ab-b57c-c7b1c323e0b9'
COMMAND = {'en': 'Edit with NoMangle', 'ar': 'تعديل باستخدام NoMangle'}
# As a click with the right mouse button: a new program each time, because one that runs already may remember old answers of Windows
MENU = """import json, pathlib, subprocess, sys
file, answer, click = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2]), sys.argv[3]
ask = "[Console]::OutputEncoding = [Text.Encoding]::UTF8; $all = (New-Object -ComObject Shell.Application).Namespace('%s').ParseName('%s').Verbs(); " % (file.parent, file.name)
ask += "$all | ForEach-Object { $_.Name }"
if click:
    ask += "; $all | Where-Object { $_.Name -eq '%s' } | ForEach-Object { $_.DoIt() }; Start-Sleep 8" % click
told = subprocess.run(['powershell', '-NoProfile', '-NonInteractive', '-Command', ask], capture_output=True, creationflags=0x08000000).stdout
answer.write_text(json.dumps(told.decode('utf-8', 'replace').splitlines()))"""


def say(step):
    print('--- ' + step, flush=True)


def powershell(script):
    script = "$ErrorActionPreference = 'Stop'; $ProgressPreference = 'SilentlyContinue'; " + script
    done = subprocess.run(['powershell', '-NoProfile', '-NonInteractive', '-ExecutionPolicy', 'Bypass', '-Command', script], capture_output=True, timeout=240)
    told = (done.stdout + done.stderr).decode('utf-8', 'replace').strip()
    assert done.returncode == 0, 'PowerShell: ' + told
    return told


@contextlib.contextmanager
def trusted(package, folder):
    """-> the package with a signature that this Windows trusts, as long as the test needs it"""
    signed, name = folder / 'signed.msix', folder / 'name.cer'
    shutil.copy2(package, signed)
    mark = powershell(
        "$c = New-SelfSignedCertificate -Type Custom -Subject '%s' -KeyUsage DigitalSignature -CertStoreLocation 'Cert:\\CurrentUser\\My' "
        "-TextExtension @('2.5.29.37={text}1.3.6.1.5.5.7.3.3', '2.5.29.19={text}'); Export-Certificate -Cert $c -FilePath '%s' | Out-Null; "
        "Import-Certificate -FilePath '%s' -CertStoreLocation 'Cert:\\LocalMachine\\TrustedPeople' | Out-Null; $c.Thumbprint" % (PUBLISHER, name, name)).split()[-1]
    try:
        make_package.run('signtool', 'sign', '/fd', 'SHA256', '/sha1', mark, '/s', 'My', signed)
        yield signed
    finally:
        powershell("Remove-Item 'Cert:\\CurrentUser\\My\\%s', 'Cert:\\LocalMachine\\TrustedPeople\\%s'" % (mark, mark))


@contextlib.contextmanager
def installed(signed):
    """-> the full name of the package, as long as it is installed"""
    try:
        powershell("Add-AppxPackage -Path '%s'" % signed)
        yield powershell("(Get-AppxPackage -Name %s).PackageFullName" % NAME)
    finally:
        powershell("Get-AppxPackage -Name %s | Remove-AppxPackage" % NAME)


def microsofts_check(signed, report):
    """The Windows App Certification Kit: most of what the Store looks at later. -> what it does not like"""
    kit = pathlib.Path(r'C:\Program Files (x86)\Windows Kits\10\App Certification Kit\appcert.exe')
    if not kit.exists():
        return ['appcert.exe is not on this PC']
    subprocess.run([str(kit), 'reset'], capture_output=True, timeout=120)
    done = subprocess.run([str(kit), 'test', '-appxpackagepath', str(signed), '-reportoutputpath', str(report)], capture_output=True, timeout=1500)
    if not report.exists():
        return ['no report: ' + (done.stdout + done.stderr).decode('utf-8', 'replace')[-600:]]
    found = []
    for test in ElementTree.parse(str(report)).getroot().iter('TEST'):
        result = (test.findtext('RESULT') or '').strip()
        words = ' / '.join(' '.join((message.get('TEXT') or '').split()) for message in test.iter('MESSAGE'))
        print('  %-8s %s%s' % (result, test.get('NAME'), ', optional' if test.get('OPTIONAL') == 'TRUE' else ''))
        if result != 'PASS':
            found.append('%s: %s %s' % (result, test.get('NAME'), words[:900]))
    return found


# ---------------------------------------------------------------- the entry in the menu

def menu(file, click=''):
    """-> every command that Windows shows for this file. click: the one that is then clicked"""
    answer = file.with_suffix('.json')
    assert like_the_explorer(MENU, file, answer, click).end(90) == 0, 'Windows gives no list'
    told = json.loads(answer.read_text())
    answer.unlink()
    return told


def is_shown(file, wanted):
    """Waits until exactly this one of ours stands in the menu, or nothing"""
    told = []

    def is_so():
        told[:] = menu(file)
        return [name for name in told if 'nomangle' in name.lower()] == ([wanted] if wanted else [])
    try:
        win.wait('the menu shows %s' % ascii(wanted), 40, is_so, 1)
    except AssertionError as reason:
        raise AssertionError('%s. It shows: %s' % (reason, ascii(told))) from None


@contextlib.contextmanager
def entry():
    """the object behind the entry, as the Explorer gets it: from a small program of Windows, never from a library in the Explorer itself"""
    ole, thing = win.ctypes.WinDLL('ole32'), win.P()
    ole.CoInitialize(None)
    ole.CoCreateInstance.argtypes = (win.P, win.P, win.D, win.P, win.P)
    answer = ole.CoCreateInstance(uuid.UUID(ENTRY).bytes_le, None, 4, uuid.UUID(EXPLORER_COMMAND).bytes_le, win.ctypes.byref(thing))       # 4: in a program of its own
    assert answer == 0, 'Windows does not find the entry: %08X' % (answer & 0xFFFFFFFF)
    try:
        yield thing
    finally:
        win.method(thing, win.RELEASE)()


def told_by(thing, place):
    letters = win.P()
    assert win.method(thing, place, win.P, win.P)(None, win.ctypes.byref(letters)) == 0
    return win.ctypes.wstring_at(letters.value)


def opens_both(files):
    """a click with two files marked"""
    shell, items, group = win.ctypes.WinDLL('shell32'), (win.P * 2)(), win.P()
    shell.SHParseDisplayName.argtypes = (win.W, win.P, win.P, win.D, win.P)
    shell.SHCreateShellItemArrayFromIDLists.argtypes = (win.D, win.P, win.P)
    for n, file in enumerate(files):
        assert shell.SHParseDisplayName(str(file), None, win.ctypes.byref(items, n * win.ctypes.sizeof(win.P)), 0, None) == 0
    assert shell.SHCreateShellItemArrayFromIDLists(2, items, win.ctypes.byref(group)) == 0
    with entry() as thing:
        answer = win.method(thing, 8, win.P, win.P)(group, None)                    # 8: Invoke
        assert answer == 0, 'Invoke: %08X' % (answer & 0xFFFFFFFF)


# ---------------------------------------------------------------- the program

def our_windows():
    return [w for w in win.windows() if win.kind(w) == 'NoMangle']


class Packaged(NoMangle):
    """the program from the package, however it was started"""

    def __init__(self, begin):
        before = our_windows()
        self.home, self.log, self.old_notes = HOME, HOME / 'log.txt', set(OPENED.glob('*.txt'))
        begin()
        ours = win.wait('the program from the package starts', 60, lambda: next((w for w in our_windows() if w not in before), None))
        self.program = win.program_of(ours)


def by_its_name(*words):
    """as somebody does who types "nomangle" in a terminal"""
    return lambda: subprocess.Popen([str(ALIAS), *map(str, words)])


def terminal(*words):
    done = subprocess.run([str(ALIAS), *map(str, words)], capture_output=True, timeout=60)
    return done.returncode, done.stdout.decode('utf-8')


def looked_at_and_left(nm):
    """Excel opens the file, nothing is changed, and the program ends by itself"""
    excel = Editor(nm.workbook(), 'delete')
    excel.open()
    time.sleep(3)
    excel.close()
    assert nm.program.end(40) == 0
    return excel.path


def the_window(pictures, csv, full_name, running):
    nm = Packaged(by_its_name('--lang', 'en'))
    running.append(nm.program.stop)
    assert win.package_of(nm.program.handle) == full_name, 'the program does not know that it is a package'
    window = nm.window()
    time.sleep(1)
    win.picture(window, str(pictures / 'store-first.png'))
    assert win.is_ticked(window, MENU_ENTRY), 'the entry is there from the start, so the box must be ticked'
    win.press(window, WHAT_CHANGES)
    time.sleep(2)
    window = nm.window()
    win.picture(window, str(pictures / 'store-changes.png'))
    for wish, shown in ((False, None), (True, COMMAND['en'])):
        win.press(window, MENU_ENTRY)
        win.wait('the box says it', 10, lambda: win.is_ticked(window, MENU_ENTRY) == wish)
        is_shown(csv, shown)
    win.close(window)
    time.sleep(2)
    if nm.program.running():                                                        # that was the page above the first window
        win.close(nm.window())
    assert nm.program.end(20) == 0


def the_sample(running):
    """a price is changed and written. -> the sample"""
    nm = Packaged(by_its_name('--lang', 'en'))
    running.append(nm.program.stop)
    win.press(nm.window(), SAMPLE)
    excel = Editor(nm.workbook(), 'delete')
    excel.open()
    running.append(excel.let_go)
    sample, = HOME.glob('*.csv')
    excel.save(edit(excel.path.read_bytes(), {PRICE: 14}))
    nm.next('changes', 0)
    win.press(nm.window(), WRITE)
    nm.next('written', 0)
    time.sleep(3)
    excel.close()
    assert nm.program.end(40) == 0
    assert sample.read_bytes() == AFTER['en'].read_bytes(), 'the sample is not what it must be'
    return sample


def every_folder(running):
    """A CSV below AppData: Windows keeps a new file there where only the package sees it. Either the CSV holds the new price for everybody, and this script is
    no part of the package, or the program says that it has written nothing, and the second file stands where everybody finds it"""
    before, after = BEFORE['en'].read_bytes(), AFTER['en'].read_bytes()
    places = {'Local': os.environ['LOCALAPPDATA'], 'Roaming': os.environ['APPDATA'], 'Temp': os.environ['TEMP'], 'Documents': pathlib.Path.home() / 'Documents'}
    for name, place in places.items():
        folder = pathlib.Path(place) / 'NoMangle test'
        folder.mkdir(parents=True)
        try:
            csv = folder / ('list %s.csv' % name)
            csv.write_bytes(before)
            nm = Packaged(by_its_name(csv, '--lang', 'en'))
            running.append(nm.program.stop)
            count = {state: len(nm.states(state)) for state in ('changes', 'written', 'stopped')}
            excel = Editor(nm.workbook(), 'delete')
            excel.open()
            running.append(excel.let_go)
            excel.save(edit(excel.path.read_bytes(), {PRICE: 14}))
            nm.next('changes', count['changes'])
            win.press(nm.window(), WRITE)
            win.wait('it is written, or refused', 30, lambda: any(len(nm.states(state)) > count[state] for state in ('written', 'stopped')))
            time.sleep(1)
            beside = sorted(path.name for path in folder.iterdir() if path != csv)
            if len(nm.states('written')) > count['written']:
                print('  %-9s written' % name)
                assert csv.read_bytes() == after, '%s: the program says "written", and everybody else sees the old file' % csv
            else:
                print('  %-9s refused: %s' % (name, nm.states('stopped')[-1]))
                assert name != 'Documents', 'Documents are for everybody'
                assert csv.read_bytes() == before, '%s: refused, and changed all the same' % csv
                seen = win.reader(nm.program.pid)
                assert said('no.private', 'en').split('{')[0].strip() in seen, 'the window does not say why: %s' % seen
                win.press(nm.window(), ANSWER)                                      # "Save my version as a second file"
                nm.next('written', count['written'])
                second = HOME / ('list %s (my changes).csv' % name)
                assert second.read_bytes() == after, 'the second file is not what it must be'
                second.unlink()
            assert not beside, 'files stay behind next to the CSV: %s' % beside
            excel.close()
            assert nm.program.end(40) == 0
        finally:
            shutil.rmtree(folder, ignore_errors=True)
    hidden = [str(path) for path in (ALIAS.parents[2] / 'Packages').glob(NAME + '_*/LocalCache/**/list *.csv')]
    assert not hidden, 'only the package sees these: %s' % hidden


def beside_the_exe(running):
    """Somebody had the .exe from GitHub before. Its entry is still there, and the first window says how to take it away"""
    import winreg
    keys = [r'Software\Classes\SystemFileAssociations' + end for end in (r'\.csv\shell\NoMangle\command', r'\.csv\shell\NoMangle', r'\.csv\shell', r'\.csv', '')]
    line = said('home.twice', 'en').split('}')[1].split('.')[0]                     # what stands behind the name
    for is_there in (True, False):
        if is_there:
            winreg.SetValue(winreg.HKEY_CURRENT_USER, keys[0], winreg.REG_SZ, r'"C:\Tools\nomangle.exe" "%1"')
        else:
            for key in keys:
                with contextlib.suppress(OSError):                                  # what somebody else has put there keeps its key
                    winreg.DeleteKey(winreg.HKEY_CURRENT_USER, key)
        nm = Packaged(by_its_name('--lang', 'en'))
        running.append(nm.program.stop)
        nm.window()
        time.sleep(1)
        seen = win.reader(nm.program.pid)
        assert (line in seen) == is_there, 'the entry of the .exe is %s, and the window says: %s' % ('there' if is_there else 'gone', seen)
        win.close(nm.window())
        assert nm.program.end(20) == 0


def an_update(newer, csv, running):
    """A newer version comes while a CSV is open, and Windows is told to ask nobody. The program waits for the person, or Windows ends it and starts it again.
    Or it ends it, and that is all: then nobody looks when she saves in Excel, but the list must come as soon as she opens the CSV with the program again"""
    nm = Packaged(by_its_name(csv, '--lang', 'en'))
    running.append(nm.program.stop)
    excel = Editor(nm.workbook(), 'delete')
    excel.open()
    running.append(excel.let_go)
    time.sleep(65)                                                                  # Windows starts only a program again that has run for a minute
    before, count = nm.program.pid, len(nm.states('changes'))
    told = subprocess.run(['powershell', '-NoProfile', '-NonInteractive', '-Command', "Add-AppxPackage -Path '%s' -ForceApplicationShutdown" % newer],
                          capture_output=True, timeout=240)
    print('  Add-AppxPackage: %d %s' % (told.returncode, told.stderr.decode('utf-8', 'replace').strip()[:300]))
    ours, end = None, time.monotonic() + 45
    while not ours and time.monotonic() < end:
        time.sleep(0.5)
        ours = next((w for w in our_windows() if csv.name in win.text(w)), None)
    if ours:
        nm.program = win.program_of(ours)
        print('  %s' % ('it has waited' if nm.program.pid == before else 'Windows has started it again'))
        time.sleep(3)
    else:
        print('  Windows has ended it and has not started it again')
    excel.save(edit(excel.path.read_bytes(), {'B2': 14}))
    if not ours:
        time.sleep(3)
        assert csv.read_bytes() == b'code,price\r\n0104,13.50\r\n', 'nobody was there, and the CSV is another one: %s' % csv.read_bytes()
        nm = Packaged(by_its_name(csv, '--lang', 'en'))
    running.append(nm.program.stop)
    nm.next('changes', count, 60)
    count = len(nm.states('written'))
    win.press(nm.window(), WRITE)
    nm.next('written', count)
    assert csv.read_bytes() == b'code,price\r\n0104,14.00\r\n', csv.read_bytes()
    excel.close()
    assert nm.program.end(40) == 0


def the_menu(csv, folder, full_name, running):
    double_click(csv)                                                               # still the program of this PC
    nm = Packaged(lambda: menu(csv, COMMAND['en']))
    running.append(nm.program.stop)
    assert win.package_of(nm.program.handle) == full_name
    assert looked_at_and_left(nm).name == csv.name + '.xlsx'
    double_click(csv)

    both = [folder / 'one.csv', folder / 'zwei ü.csv']
    for file in both:
        shutil.copy2(csv, file)
    notes = set(OPENED.glob('*.txt'))
    opens_both(both)
    new = win.wait('both files open', 40, lambda: (lambda now: len(now) == 2 and now)(set(OPENED.glob('*.txt')) - notes))
    paths = sorted(pathlib.Path(win.read(note).decode('utf-8')) for note in new)
    assert sorted(path.name for path in paths) == sorted(file.name + '.xlsx' for file in both), paths
    programs = [win.program_of(w) for w in our_windows()]
    assert len(programs) == 2 and all(win.package_of(one.handle) == full_name for one in programs), 'the second window does not belong to the package'
    editors = [Editor(path, 'delete') for path in paths]
    for excel in editors:
        excel.open()
    time.sleep(3)
    for excel in editors:
        excel.close()
    for one in programs:
        assert one.end(60) == 0


def the_language(csv):
    """what the person has chosen, not what Windows speaks"""
    settings = HOME / 'settings.json'
    kept = settings.read_text('utf-8') if settings.exists() else '{}'
    for language in ('ar', 'en'):
        settings.write_text(json.dumps(dict(json.loads(kept), language=language)), 'utf-8')
        assert terminal('--version')[0] == 0
        nm = Packaged(by_its_name())
        win.close(nm.window())
        assert nm.program.end(20) == 0
        is_shown(csv, COMMAND[language])


def explorer_shows(csv, picture):
    """a picture of the real menu, for a person to look at. No machine can say whether it is beautiful, so nothing here can fail"""
    with contextlib.suppress(Exception):
        subprocess.run(['taskkill', '/f', '/im', 'explorer.exe'], capture_output=True)
        time.sleep(3)
        if not win.user.FindWindowW('Shell_TrayWnd', None):
            subprocess.Popen(['explorer.exe'])
            time.sleep(8)
        subprocess.Popen(['explorer.exe', str(csv.parent)])
        window = win.wait('the folder opens', 30, lambda: next((w for w in win.windows() if win.kind(w) == 'CabinetWClass'), None))
        time.sleep(6)
        place = win.wintypes.RECT()
        win.user.GetWindowRect(window, win.ctypes.byref(place))
        win.user.SetCursorPos(place.left + 220, place.top + 179)                    # on the name of the first file
        for button in (0x8, 0x10):                                                  # the right one, down and up
            win.user.mouse_event(button, 0, 0, 0, 0)
        time.sleep(4)
        win.mouse_away()
        time.sleep(1)
        win.screen(str(picture))
        for up in (0, 2):
            win.user.keybd_event(0x1B, 0, up, 0)                                    # Esc
        time.sleep(1)
    # A folder that stays open keeps the keyboard, and the windows of the next tests would lie behind it
    for window in win.windows():
        if win.kind(window) == 'CabinetWClass':
            win.close(window)
    win.wait('the folder closes', 20, lambda: not any(win.kind(w) == 'CabinetWClass' for w in win.windows()))


def outside():
    """what other programs see of ours in the registry: nothing, or it would stay there for ever"""
    import winreg
    found = entries()
    with contextlib.suppress(FileNotFoundError), winreg.OpenKey(winreg.HKEY_CURRENT_USER, r'Software\NoMangle'):
        found.append(r'Software\NoMangle')
    return found


def test(signed, newer, folder, pictures, running):
    csv = folder / 'my list.csv'
    csv.write_bytes(b'code,price\r\n0104,13.50\r\n')
    is_shown(csv, None)
    with installed(signed) as full_name:
        say('installed: ' + full_name)
        version = re.search(r'\d+\.\d+\.\d+', full_name)[0]
        code, told = terminal('--version')
        assert code == 0 and version in told, (code, told)
        code, told = terminal('check', csv, '--lang', 'en')
        print(told)
        assert '0104' in told, 'the answer of "check" says nothing about 0104'
        say('the entry, asked directly')
        with entry() as thing:
            title, sign = told_by(thing, 3), told_by(thing, 4)
            print(title, '|', sign)
            assert title == COMMAND['en'] and pathlib.Path(sign.rpartition(',')[0]).name == 'nomangle.exe', (title, sign)
        say('the entry in the menu of Windows')
        is_shown(csv, COMMAND['en'])
        explorer_shows(csv, pictures / 'store-menu.png')
        say('the window, and the box that takes the entry away')
        the_window(pictures, csv, full_name, running)
        say('a price of the sample is changed')
        sample = the_sample(running)
        say('files opened with the entry')
        the_menu(csv, folder, full_name, running)
        # Inside of our package Excel would keep its settings where only we can see them, and lose them together with us
        packages = {win.read(note).decode('utf-8') for note in OPENED.glob('*.package')}
        assert packages == {''}, 'Excel does not start as it always does, but as a part of %s' % packages
        say('the entry speaks the language of the person')
        the_language(csv)
        assert not outside(), 'other programs see %s' % outside()

        say('"Remove" in the program')
        nm = Packaged(by_its_name('--lang', 'en'))
        running.append(nm.program.stop)
        win.close(nm.window())
        assert nm.program.end(20) == 0
        code, told = terminal('remove', '--lang', 'en')
        print(told)
        assert code == 0
        is_shown(csv, None)
        assert sample.read_bytes() == AFTER['en'].read_bytes(), '"remove" has touched a CSV'
        code, told = terminal('undo', sample, '--lang', 'en')
        assert code == 0 and sample.read_bytes() == BEFORE['en'].read_bytes(), 'the earlier version cannot be brought back: ' + told
        double_click(csv)

        say('a CSV in every folder')
        every_folder(running)
        say('the .exe from GitHub was there before')
        beside_the_exe(running)
        if newer:
            say('a newer version comes while a CSV is open')
            an_update(newer, csv, running)
    say('Windows has taken it away')
    assert not ALIAS.exists() and not outside()
    is_shown(csv, None)
    left = [str(path) for path in (ALIAS.parents[2] / 'Packages').glob(NAME + '_*')]
    assert not left, 'still there: %s' % left


def newer_one(built, folder):
    """built: the folder with the program. -> the same package with a higher number, signed too. Without `built` there is none"""
    if not built:
        return contextlib.nullcontext()
    package = folder / 'newer.msix'
    usual = make_package.version
    make_package.version = lambda: re.sub(r'\d+$', lambda last: str(int(last[0]) + 1), usual())
    try:
        make_package.make(built.resolve(), package, json.loads((HERE.parents[1] / 'packaging' / 'store' / 'identity.test.json').read_text('utf-8')))
    finally:
        make_package.version = usual
    return trusted(package, folder)


def main():
    words = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    words.add_argument('package', type=pathlib.Path)
    words.add_argument('--pictures', type=pathlib.Path, default=pathlib.Path('pictures'))
    words.add_argument('--built', type=pathlib.Path, help='the folder with the program: then a newer version is made of it, and installed while a CSV is open')
    words.add_argument('--microsoft', action='store_true', help='let the Windows App Certification Kit look at the package too, 10 minutes more')
    given, running = words.parse_args(), []
    assert not HOME.exists(), 'there is a folder %s already: this test is only for a machine of its own' % HOME
    given.pictures.mkdir(parents=True, exist_ok=True)
    folder = win.new_folder('nomangle store')
    register(True)
    try:
        with csv_belongs_to_excel():
            later = folder / 'later'
            later.mkdir()
            with trusted(given.package.resolve(), folder) as signed, newer_one(given.built, later) as newer:
                test(signed, newer, folder, given.pictures.resolve(), running)
                if given.microsoft:
                    say("Microsoft's own check")
                    print('\n'.join(microsofts_check(signed, folder / 'microsoft.xml')) or '  nothing to complain about')
    except (AssertionError, OSError, subprocess.TimeoutExpired) as reason:
        print('WRONG: %s' % reason)
        win.screen(str(given.pictures / 'store-wrong.png'))
        return 1
    finally:
        for stop in reversed(running):
            stop()
        register(False)
        win.keep(folder)
        if HOME.exists():
            win.keep(HOME)
            shutil.rmtree(HOME, ignore_errors=True)
    print('ok')
    return 0


if __name__ == '__main__':
    sys.exit(main())
