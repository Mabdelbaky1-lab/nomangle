"""Asks Windows what no page answers. Start it on the first day, before there is a program: it needs only Python.

    python tests/windows/probe.py

Every line is a question from the design and what this Windows really did. The first ones ask whether the helpers of the tests (win.py) work
here at all. Nothing in this file is a test that can fail. The answers decide details: how the CSV is swapped on a stick or in a network
folder, how long the workbook may be held open for reading, and which signs keep "14-5" from turning into "5-14" in an Arabic window.
Needs an administrator, as GitHub's machines are, for the network folder and the stick.
"""
import contextlib
import ctypes
import os
import pathlib
import stat
import subprocess
import sys
import tempfile

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import win                                                                          # noqa: E402
from like_excel import born, network, rights                                        # noqa: E402

MARK = '[ZoneTransfer]\r\nZoneId=3\r\n'
FLAGS = {0: 'without flags', 4: 'with IGNORE_ACL_ERRORS', 2: 'with IGNORE_MERGE_ERRORS', 6: 'with both IGNORE flags'}
rows = []


def say(question, answer):
    rows.append((question, str(answer)))
    print('%-70s %s' % (question, answer))


def windows_functions():
    k, t = win.kernel, win.wintypes
    for name, result, given in (('ReplaceFileW', t.BOOL, (t.LPCWSTR, t.LPCWSTR, t.LPCWSTR, t.DWORD, win.P, win.P)), ('DeleteFileW', t.BOOL, (t.LPCWSTR,)),
                                ('MoveFileW', t.BOOL, (t.LPCWSTR, t.LPCWSTR)), ('SetFileAttributesW', t.BOOL, (t.LPCWSTR, t.DWORD)),
                                ('CreateFileW', t.HANDLE, (t.LPCWSTR, t.DWORD, t.DWORD, win.P, t.DWORD, t.DWORD, t.HANDLE))):
        getattr(k, name).restype, getattr(k, name).argtypes = result, given
    return k


def result(good):
    return 'done' if good else 'error %d' % ctypes.get_last_error()


# ---------------------------------------------------------------- the tools of the tests

def tools(top):
    """Do the helpers in win.py work here? There is no program yet, so a small message of Windows plays it"""
    page, pictures = top / 'normal.txt', top / 'text'
    pictures.mkdir(exist_ok=True)
    say('Screen', '%d x %d' % win.large_screen())
    code = ('import ctypes, sys; open(sys.argv[1], "w").write(str(ctypes.windll.shell32.IsUserAnAdmin())); '
            'ctypes.windll.user32.MessageBoxW(None, sys.argv[2], "probe", 0)')
    box = win.start([sys.executable, '-c', code, page, 'النطاق 14-5 الآن'])
    try:
        window = win.wait('a window of the program', 20, lambda: next(iter(win.windows(box.pid)), None))
        say('A program with the rights of a normal person starts', 'yes' if page.read_text() == '0' else 'NO, it is still an administrator')
        win.picture(window, str(pictures / 'window.png'))
        say('... its window is found, and a picture of it is taken', 'yes, kind ' + win.kind(window))
        say('... a screen reader finds the text in it', 'yes' if '14-5' in win.reader(box.pid) else 'NO')
        win.close(window)
        say('... it closes with the cross and ends with', box.end(10))
    finally:
        box.stop()


# ---------------------------------------------------------------- swapping the CSV

def three(folder):
    """an old CSV, the new one and the name for the old one, as the program has them"""
    folder.mkdir(parents=True, exist_ok=True)
    csv, new, old = folder / 'list.csv', folder / 'list.csv.nomangle.tmp', folder / 'list.csv.nomangle-old.tmp'
    for file in (csv, new, old):
        with contextlib.suppress(FileNotFoundError):
            os.chmod(str(file), stat.S_IWRITE)
            file.unlink()
    csv.write_bytes(b'old')
    new.write_bytes(b'new')
    return csv, new, old


def content(file):
    try:
        return file.read_bytes().decode()
    except FileNotFoundError:
        return 'nothing'
    except OSError:
        return 'locked'


def swap(files, how=0):
    csv, new, old = files
    answer = result(win.kernel.ReplaceFileW(str(csv), str(new), str(old), how, None, None))
    now = {'csv': content(csv), 'new': content(new), 'old': content(old)}
    wanted = {'csv': 'new', 'new': 'nothing', 'old': 'old'}
    return answer if answer == 'done' and now == wanted else '%s, afterwards %s' % (answer, now)


def facts(file):
    told = os.stat(str(file))
    found = {'date of birth': born(file), 'date of the last change': told.st_mtime_ns, 'hidden or not': told.st_file_attributes & 2,
             'rights': rights(file), 'number of names (hard links)': told.st_nlink, 'number of the file (file ID)': told.st_ino}
    for stream in ('Zone.Identifier', 'other'):
        try:
            with open('%s:%s' % (file, stream)) as opened:
                found['stream ' + stream] = opened.read()
        except OSError:
            found['stream ' + stream] = None
    return found


def mark(csv):
    """what a new file does not have by itself"""
    for stream, words in (('Zone.Identifier', MARK), ('other', 'x')):
        with open('%s:%s' % (csv, stream), 'w') as opened:
            opened.write(words)


def swapping(top):
    csv, new, old = files = three(top / 'swap')
    mark(csv)
    rights(csv, '/grant', '*S-1-5-32-545:(RX)')
    os.link(str(csv), str(csv.with_name('second name.csv')))
    os.utime(str(csv), (1600000000, 1600000000))
    win.kernel.SetFileAttributesW(str(csv), 2)
    before = facts(csv)
    say('ReplaceFile on NTFS', swap(files))
    after = facts(csv)
    for name in before:
        say('... keeps the ' + name, 'yes' if before[name] == after[name] else 'NO')
    say('... the second name of the file shows', (top / 'swap' / 'second name.csv').read_text())

    files = three(top / 'swap')
    os.chmod(str(files[0]), stat.S_IREAD)
    say('ReplaceFile, the CSV is read-only', swap(files))
    say('ReplaceFile, an old backup name exists already', (three(top / 'swap')[2].write_bytes(b'older'), swap((csv, new, old)))[1])

    for share, words in ((7, 'reading, writing, deleting'), (3, 'reading, writing'), (1, 'reading'), (0, 'nothing')):
        files = three(top / 'swap')
        handle = win.kernel.CreateFileW(str(files[0]), 0x80000000, share, None, 3, 0x80, None)
        try:
            say('ReplaceFile while another program reads the CSV and allows ' + words, swap(files))
        finally:
            win.kernel.CloseHandle(win.H(handle))

    deep = pathlib.Path('\\\\?\\' + str(top)) / ('long ' * 20).strip() / ('path ' * 20).strip() / ('name ' * 20).strip()
    say('ReplaceFile with \\\\?\\ and %d characters' % len(str(deep)), swap(three(deep)))


def in_the_network(top):
    (top / 'share').mkdir()
    here = top / 'share' / 'list.csv'                                               # the same file, not seen through the network
    with network(top / 'share') as share:
        for how, words in FLAGS.items():
            files = three(share)
            mark(here)
            rights(here, '/grant', '*S-1-5-32-545:(RX)')
            before = facts(here)
            say('ReplaceFile in a network folder with the right "Change", ' + words, swap(files, how))
            after = facts(here)
            say('... what is lost', ', '.join(name for name in before if before[name] != after[name]) or 'nothing')
        say('Restart Manager, a file in a network folder', holders(files[0]))
        in_the_way(share, 'in a network folder')


def diskpart(*lines):
    page = pathlib.Path(tempfile.gettempdir()) / 'nomangle-diskpart.txt'
    page.write_text('\n'.join(lines) + '\n', 'ascii')
    done = subprocess.run(['diskpart', '/s', str(page)], capture_output=True, timeout=180)
    told = done.stdout.decode('ascii', 'replace').strip()
    if done.returncode and 'already detached' not in told:                          # then there is nothing left to take away
        raise OSError('diskpart: ' + told[-200:])


@contextlib.contextmanager
def stick(system):
    """-> a drive with the file system of USB sticks. It lives in a file and goes away afterwards"""
    disk = pathlib.Path(tempfile.gettempdir()) / ('nomangle-%s.vhdx' % system)
    letter = next(one for one in 'RSTUVWXYZ' if not os.path.exists(one + ':\\'))
    diskpart('create vdisk file="%s" maximum=300 type=expandable' % disk, 'select vdisk file="%s"' % disk, 'attach vdisk',
             'create partition primary', 'format fs=%s quick' % system, 'assign letter=%s' % letter)
    try:
        yield pathlib.Path(letter + ':\\')
    finally:
        diskpart('select vdisk file="%s"' % disk, 'detach vdisk')
        disk.unlink()


def on_a_stick(_):
    for system in ('fat32', 'exfat'):
        with stick(system) as drive:
            files = three(drive / 'lists')
            birthday = born(files[0])
            say('ReplaceFile on ' + system, swap(files))
            say('... keeps the date of birth', 'yes' if born(files[0]) == birthday else 'NO')
            in_the_way(drive / 'lists', 'on ' + system)


# ---------------------------------------------------------------- reading the workbook while Excel saves

def in_the_way(folder, where):
    """We read the workbook slowly, and Excel wants to delete it and to give its name to the new one"""
    k = win.kernel
    for share, words in ((7, 'reading, writing, deleting'), (3, 'reading, writing')):
        csv, new, old = three(folder)
        ours = k.CreateFileW(str(csv), 0x80000000, share, None, 3, 0x08000000, None)
        try:
            deleted = result(k.DeleteFileW(str(csv)))
            named = result(k.MoveFileW(str(new), str(csv)))
        finally:
            k.CloseHandle(win.H(ours))
        say('Excel saves %s while we read and allow %s' % (where, words), 'delete: %s, new name: %s' % (deleted, named))


def holders(file):
    """the programs that have the file open, as the Restart Manager tells them"""
    manager, session, key = ctypes.WinDLL('rstrtmgr'), win.D(), ctypes.create_unicode_buffer(33)
    error = manager.RmStartSession(ctypes.byref(session), 0, key)
    if error:
        return 'RmStartSession: error %d' % error
    try:
        with open(str(file), 'rb'):
            manager.RmRegisterResources(session, 1, (win.W * 1)(str(file)), 0, None, 0, None)
            needed, have, reasons, room = win.D(), win.D(8), win.D(), ctypes.create_string_buffer(668 * 8)      # 668: RM_PROCESS_INFO
            error = manager.RmGetList(session, ctypes.byref(needed), ctypes.byref(have), room, ctypes.byref(reasons))
        return [ctypes.wstring_at(ctypes.addressof(room) + 668 * n + 12) for n in range(have.value)] if not error else 'RmGetList: error %d' % error
    finally:
        manager.RmEndSession(session)


def reading(top):
    in_the_way(top / 'read', 'on this PC')
    file = three(top / 'read')[0]
    say('Restart Manager, a file on this PC', holders(file))
    say('... with \\\\?\\ in front of its name', holders('\\\\?\\%s' % file))
    deep = pathlib.Path('\\\\?\\' + str(top)) / ('long ' * 20).strip() / ('path ' * 20).strip() / ('name ' * 20).strip()
    say('... with %d characters' % len(str(deep)), holders(three(deep)[0]))


# ---------------------------------------------------------------- text in two directions

VALUES = ('14-5', '+5%', '-5%', '5%', '-0.50', '+1.5', '14.', '.5', '5-', '$5.00', '(12)', '1,234.50', '2026-12-24', '12:30', '1/2', '+966 11 000 0000',
          '#VALUE!', 'a-b', 'R&D <a>x</a>', 'list (2).csv')
MORE_SIGNS = {'U+202A U+200E U+202C': '\u202a\u200e%s\u202c', 'U+202A U+200E U+200E U+202C': '\u202a\u200e%s\u200e\u202c',
              'U+200E U+202A U+202C U+200E': '\u200e\u202a%s\u202c\u200e'}


def text(top):
    right, pictures = 0x20000, top / 'text'                                         # DT_RTLREADING
    pictures.mkdir(exist_ok=True)
    line = 'النطاق %s الآن'
    signs = {'nothing': '%s', 'U+2068 U+2069': '\u2068%s\u2069', 'U+202A U+202C': '\u202a%s\u202c', 'U+200E twice': '\u200e%s\u200e'}
    drawn = {name: win.plain(line % (sign % '14-5'), right, str(pictures / ('14-5 with %s.png' % name))) for name, sign in signs.items()}
    good = win.plain(line % '\u202d14-5\u202c', right, str(pictures / '14-5 as it must be.png'))       # LRO: every sign from left to right, always
    for name in drawn:
        say('"14-5" in an Arabic line, with ' + name, 'right' if drawn[name] == good else 'other picture than it must be')
    for name in list(signs)[1:]:
        say('... %s can be seen as a box or a gap' % name, 'no' if win.plain('abc') == win.plain(signs[name] % 'abc') else 'YES')
    say('In the English line "Price 14-5 now" the signs change', ', '.join(
        n for n in list(signs)[1:] if win.plain('Price %s now' % (signs[n] % '14-5')) != win.plain('Price 14-5 now')) or 'nothing')

    for place, words, how, mirrored in (('in an Arabic line', line, right, False), ('in a line of an Arabic window', line, 0, True),
                                        ('alone in a cell of an Arabic window', '%s', 0, True)):
        must = {value: win.plain(words % ('\u202d%s\u202c' % value), how, mirrored=mirrored) for value in VALUES}
        for name, sign in dict(signs, **MORE_SIGNS).items():
            wrong = [value for value in VALUES if win.plain(words % (sign % value), how, mirrored=mirrored) != must[value]]
            say('%s: with %s these are wrong' % (place, name), '  '.join(wrong) or 'none')
    for number, value in enumerate(VALUES):
        for name, sign in dict(signs, **MORE_SIGNS, must='\u202d%s\u202c').items():
            win.plain(line % (sign % value), 0, str(pictures / ('value %02d %s.png' % (number, name))), mirrored=True)

    from pictures import arabic_digits
    code = 'import sys; sys.path.insert(0, %r); import win; sys.stdout.buffer.write(win.plain(sys.argv[1]))' % str(pathlib.Path(__file__).resolve().parent)

    def new_program(words):
        return subprocess.run([sys.executable, '-c', code, words], capture_output=True, timeout=60, check=True).stdout

    usual = new_program('123')
    with arabic_digits():
        say('A PC set to Arabic digits draws 123', 'as 123' if new_program('123') == usual else 'with other digits')
        say('... with U+206F in front', 'as 123' if new_program('\u206f123') == usual else 'other picture than 123')


# ---------------------------------------------------------------- high contrast

def contrast(_):
    """It is a theme of Windows. Can a script switch it on, and off again?"""
    import pictures

    def colours():
        return ' '.join('%06x' % win.user.GetSysColor(number) for number in (5, 8, 13, 14, 15, 18, 26))

    say('The colours of windows, texts, marked lines, buttons and links', colours())
    for way in (pictures.take_theme, os.startfile):
        try:
            with pictures.high_contrast(way):
                say('... in high contrast, switched on with ' + way.__name__, colours())
            say('... afterwards', colours())
        except (AssertionError, OSError) as reason:
            say('... switched on with ' + way.__name__, 'NO: %s, %s' % (reason, colours()))


def main():
    windows_functions()
    top = win.new_folder('nomangle probe')
    version = sys.getwindowsversion()
    say('Windows', '%d.%d.%d, Python %s' % (version.major, version.minor, version.build, sys.version.split()[0]))
    for part in (tools, swapping, reading, in_the_network, on_a_stick, text, contrast):
        try:
            part(top)
        except Exception as reason:                                                 # one question without an answer does not stop the others
            say(part.__name__, 'NO ANSWER: %s: %s' % (type(reason).__name__, reason))
    if (top / 'text').exists():
        win.keep(top / 'text')
    if os.environ.get('GITHUB_STEP_SUMMARY'):
        with open(os.environ['GITHUB_STEP_SUMMARY'], 'a', encoding='utf-8') as page:
            page.write('| Question | Answer |\n|---|---|\n' + ''.join('| %s | %s |\n' % tuple(w.replace('|', '\\|') for w in row) for row in rows))
    return 0


if __name__ == '__main__':
    sys.exit(main())
