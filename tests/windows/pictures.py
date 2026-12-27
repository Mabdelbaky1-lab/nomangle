"""Takes a picture of every window of NoMangle, in English and Arabic, light, dark and in high contrast, at 100, 125, 150 and 200 percent.
And of every page in the plain window: the box of Windows that is there for the day on which our own window cannot be made. On a usual day nobody sees it,
so nobody would tell us that something is missing there. That is why its words are compared with the words of our own window.

    python tests/windows/pictures.py target/release/nomangle-pictures.exe pictures [NAME,NAME]

With names only these windows: quicker while one of them is being made. Without names all of them, as before a release.

nomangle-pictures.exe is made only for this (feature "pictures"): the same windows from the same code, filled with invented data.
It is not in the download. It knows:  --list (names of the windows)   --check (does every text fit, in both languages, at every size?)
and NAME --lang en --theme light --scale 100 (shows one window until it is closed) or NAME --lang en --plain.
The page index.html shows all pictures side by side, so that one look is enough. In the folder "scaled" lie the same windows from a screen that is really
set to a larger scale. Three of them stand on the front pages.

Then a trap for Arabic PCs: there Windows may draw the digits 123 of a text as Arabic digits. In a list that promises to show what
stands in the file, that would be wrong. So the windows are drawn once more on a PC that is set like this, and nothing may be different.
"""
import contextlib
import ctypes
import html
import itertools
import os
import pathlib
import re
import struct
import subprocess
import sys
import time
import zlib

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import win                                                                          # noqa: E402

LOOKS = [('light', 100), ('dark', 100), ('light', 125), ('light', 150), ('light', 200), ('plain', 100)]
CONTRAST = [('contrast', 100)]                                                      # needs a Windows that is set like this, so they come last
BOTH = ('en', 'ar')
FRONT_PAGE = 'changed-300', 'ask', 'damage'                                         # both README files show them, light and dark
# what Windows itself adds to a choice and to a long list, by the names that a screen reader gets
OF_WINDOWS = 'DropDown', 'NonClientVerticalScrollBar', 'UpButton', 'UpPageButton', 'ScrollbarThumb', 'DownPageButton', 'DownButton'


def file_of(name, language, theme, scale):
    return '%s-%s-%s-%d' % (name, language, theme, scale)


def command(exe, name, language, theme, scale):
    how = ['--plain'] if theme == 'plain' else ['--theme', theme, '--scale', str(scale)]
    return [str(exe), name, '--lang', language] + how


@contextlib.contextmanager
def opened(exe, name, language, theme, scale):
    """-> the program and its window. At the end of the block the cross must end it"""
    file = file_of(name, language, theme, scale)
    shown = win.start(command(exe, name, language, theme, scale))

    def look():
        assert shown.running(), '%s ended without a window' % file
        return next(iter(win.windows(shown.pid)), None)

    try:
        window = win.wait('the window %s' % file, 20, look)
        time.sleep(0.4)                                                             # task dialogs fade in
        yield shown, window
        win.close(window)
        assert shown.end(10) == 0, '%s did not close with the cross' % file
    finally:
        shown.stop()


def one(exe, folder, name, language, theme, scale, read=False):
    """read: also write down what a screen reader gets, and see whether the picture shows what stands on the screen"""
    file = file_of(name, language, theme, scale)
    with opened(exe, name, language, theme, scale) as (shown, window):
        taken = win.picture(window, str(folder / (file + '.png')))
        if read:
            same = win.as_on_the_screen(taken)
            if same < 0.99:
                print('%s: only %.1f %% of the picture is the same as on the screen' % (file, 100 * same))
                win.screen(str(folder / ('screen-%s.png' % file)))
            (folder / (file + '.txt')).write_text(win.reader(shown.pid), 'utf-8')


def seen(exe, folder, name, language, theme, scale):
    """As somebody sees it whose screen really has this scale: Windows has made the title bar and the boxes larger too"""
    file = str(folder / (file_of(name, language, theme, scale) + '.png'))
    with opened(exe, name, language, theme, scale) as (_, window), win.wall(theme == 'dark', window):
        for again in (True, True, True, False):
            taken = win.picture(window, file)
            same = win.as_on_the_screen(taken)
            if same > 0.99:
                break
            print('%s: %.1f %% of it is the same as on the screen%s' % (file_of(name, language, theme, scale), 100 * same, ', once more' if again else ''))
            win.screen(str(folder / ('screen-%s.png' % file_of(name, language, theme, scale))))
            time.sleep(0.5)                                                         # on an older Windows a box can still be fading in
        assert same > 0.99, 'only %.1f %% of it is the same as on the screen' % (100 * same)
        win.from_the_screen(taken, file)


def why(exe, name, language, theme, scale):
    """the same window once more, and this time somebody listens to what the program says, and to what Windows says about its end"""
    try:
        told = subprocess.run(command(exe, name, language, theme, scale), capture_output=True, timeout=5)
    except subprocess.TimeoutExpired:
        return 'it runs and says nothing'
    time.sleep(2)                                                                   # Windows writes its report after the end
    ask = "(Get-WinEvent -MaxEvents 1 -FilterHashtable @{LogName='Application'; ProviderName='Application Error'}).Message"
    report = subprocess.run(['powershell', '-NoProfile', '-Command', ask], capture_output=True, timeout=60)
    return 'it ends with %#x and says: %s\nThe last report of Windows: %s' % (
        told.returncode & 0xFFFFFFFF, (told.stdout + told.stderr).decode('utf-8', 'replace').strip(), report.stdout.decode('utf-8', 'replace').strip())


@contextlib.contextmanager
def arabic_digits():
    """This PC draws the digits of every new program as Arabic digits, until the end of the block"""
    import winreg
    new, old = {'NumShape': '2', 'sNativeDigits': '٠١٢٣٤٥٦٧٨٩'}, {}
    with winreg.OpenKey(winreg.HKEY_CURRENT_USER, r'Control Panel\International', 0, winreg.KEY_READ | winreg.KEY_WRITE) as key:
        try:
            for name, value in new.items():
                with contextlib.suppress(FileNotFoundError):
                    old[name] = winreg.QueryValueEx(key, name)[0]
                winreg.SetValueEx(key, name, 0, winreg.REG_SZ, value)
            yield
        finally:
            for name in new:
                winreg.SetValueEx(key, name, 0, winreg.REG_SZ, old[name]) if name in old else winreg.DeleteValue(key, name)


class HighContrast(ctypes.Structure):
    _fields_ = [('size', win.D), ('flags', win.D), ('name', win.W)]


def is_high_contrast():
    now = HighContrast(ctypes.sizeof(HighContrast))
    win.user.SystemParametersInfoW(0x42, now.size, ctypes.byref(now), 0)            # SPI_GETHIGHCONTRAST
    return bool(now.flags & 1)


@contextlib.contextmanager
def high_contrast():
    """This Windows draws every button, every box and the edge of every window in high contrast, until the end of the block.
    A theme is started like a document. The other ways change the colours and not the buttons, or work in one version of Windows only"""
    import winreg
    themes, before = pathlib.Path(os.environ['SystemRoot']) / 'Resources', set(win.windows())
    old = themes / 'Themes' / 'aero.theme'
    with contextlib.suppress(OSError), winreg.OpenKey(winreg.HKEY_CURRENT_USER, r'Software\Microsoft\Windows\CurrentVersion\Themes') as key:
        known = pathlib.Path(winreg.QueryValueEx(key, 'CurrentTheme')[0])
        old = known if known.exists() else old
    try:
        os.startfile(themes / 'Ease of Access Themes' / 'hcblack.theme')
        win.wait('high contrast', 60, is_high_contrast)
        time.sleep(3)                                                               # the parts of the theme follow one after the other
        yield
    finally:
        os.startfile(old)
        win.wait('the end of high contrast', 60, lambda: not is_high_contrast())
        time.sleep(3)                                                               # Windows shows its settings too, and they would lie over the next test
        for window in set(win.windows()) - before:
            if win.kind(window) == 'ApplicationFrameWindow':
                win.close(window)


def careless():
    """123, drawn by a new program that knows nothing of this trap"""
    code = 'import sys; sys.path.insert(0, %r); import win; sys.stdout.buffer.write(win.plain("123"))' % str(pathlib.Path(__file__).resolve().parent)
    return subprocess.run([sys.executable, '-c', code], capture_output=True, timeout=60, check=True).stdout


def dots(file):
    """a picture of `win.png`, line by line"""
    data = file.read_bytes()
    begin, wide = data.index(b'IDAT') + 4, 1 + 3 * struct.unpack('>I', data[16:20])[0]
    raw = zlib.decompress(data[begin:])
    return [raw[at + 1:at + wide] for at in range(0, len(raw), wide)]


def is_the_same(one, other, look):
    """Beside a round choice Windows leaves half of the width of its own digit 0. So on a PC with other digits these words may stand one dot aside, as they are"""
    if look != 'plain' or one.read_bytes() == other.read_bytes():
        return one.read_bytes() == other.read_bytes()
    one, other = dots(one), dots(other)
    if [len(line) for line in one] != [len(line) for line in other]:
        return False
    for a, b in zip(one, other):
        if a != b:
            places = [at for at in range(0, len(a), 3) if a[at:at + 3] != b[at:at + 3]]
            first, last = places[0], places[-1]
            if a[first:last] != b[first + 3:last + 3] and b[first:last] != a[first + 3:last + 3]:
                return False
    return True


def digits(exe, folder, names):
    """-> the windows that look different on a PC with Arabic digits. None: this machine cannot say it"""
    usual, again, different = careless(), folder / 'arabic-digits', []
    again.mkdir(exist_ok=True)
    with arabic_digits():
        if careless() == usual:
            return None
        for name, language, look in itertools.product(names, BOTH, ('light', 'plain')):
            file = file_of(name, language, look, 100) + '.png'
            for _ in range(3):                                                      # the title bar may once be active and once not
                one(exe, again, name, language, look, 100)
                if is_the_same(folder / file, again / file, look):
                    break
            else:
                different.append(file)
    return different


def too_small(folder, names):
    """-> the pictures that did not grow with the scale: Windows has cut the window down to the size of the screen"""
    def size(name, language, scale):
        with open(folder / (file_of(name, language, 'light', scale) + '.png'), 'rb') as file:
            return struct.unpack('>II', file.read(24)[16:])

    found = []
    for name in names:
        for language in BOTH:
            with contextlib.suppress(FileNotFoundError):                            # that window is a mistake of its own already
                usual = size(name, language, 100)
                for scale in (125, 150, 200):
                    wide, high = size(name, language, scale)
                    if wide < usual[0] * scale / 100 - 8 or high < usual[1] * scale / 100 * 0.85:       # one line less is all right
                        found.append(file_of(name, language, 'light', scale))
    return found


SIGNS = dict.fromkeys(map(ord, '\u200e\u200f\u202a\u202b\u202c\u206f'))           # nobody sees them: they only say in which direction a text runs


def told(file):
    """everything that a screen reader finds in a window above its title bar: kind, words, number and note"""
    text = re.sub('&+', '&', file.read_text('utf-8').translate(SIGNS))              # for "&&" on a button of Windows a reader gets both, "&" and "&&"
    return re.findall(r'^ *(\w+) "(.*?)" id=(.*?)(?: key)?(?: help="(.*?)")?$', text.split('  TitleBar "')[0], re.M | re.S)


def first_page(ours, plain):
    """The plain window shows a long list page by page, and a button there says for example "13–24 / 302". -> our own window without the lines
    that stand on its other pages"""
    turns = [re.findall(r'\d+', words) for _, words, _, _ in plain if re.match(r'\d+–\d+ / \d+$', words)]
    if not turns:
        return ours
    lines = [at for at, (kind, *_) in enumerate(ours) if kind == 'ListItem']
    first, _, count = map(int, turns[0])
    assert count == len(lines), 'our list has %d lines, and the plain one says %d' % (len(lines), count)
    behind = next(at for at, (_, _, number, _) in enumerate(ours) if at > lines[-1] and number)
    return ours[:lines[first - 1]] + ours[behind:]


def lost(folder, name, language):
    """-> the words of our own window that the plain one does not show"""
    ours, plain = (told(folder / (file_of(name, language, look, 100) + '.txt')) for look in ('light', 'plain'))
    there = '\n'.join('%s\n%s' % (words, note) for _, words, _, note in plain)

    def is_there(line):
        return line.strip() in there or '\u26a0 ' + line.split(' ')[-1] in there    # "not clear 12" is a sign there, and 12

    only_for_a_reader = {words for kind, words, _, _ in ours if kind in ('List', 'Header', 'ComboBox', 'Edit')}
    lines = []
    for _, words, number, note in first_page(ours, plain):
        if words not in only_for_a_reader and number not in OF_WINDOWS:
            words = words[:len(words) - len(note)].rstrip('. ') if note else words
            lines += words.split('\n') + [note]
    return [line for line in lines if not is_there(line)]


def page(folder, names):
    """one row for each window: English and Arabic, all looks"""
    rows = []
    for name in names:
        rows.append('<h2>%s</h2><div>' % html.escape(name))
        for theme, scale in LOOKS + CONTRAST:
            for language in BOTH:
                file = file_of(name, language, theme, scale) + '.png'
                if (folder / file).exists():
                    rows.append('<figure><img src="%s" loading="lazy" style="zoom:%.3f" alt=""><figcaption>%s, %s, %d %%</figcaption></figure>' % (
                        file, 100 / scale, language, theme, scale))
        rows.append('</div>')
    (folder / 'index.html').write_text(
        '<!doctype html><meta charset="utf-8"><title>NoMangle, all windows</title><style>body{font:14px "Segoe UI",sans-serif;margin:24px;background:#dfe5ec}'
        'div{display:flex;flex-wrap:wrap;gap:16px;align-items:flex-start}figure{margin:0}figcaption{color:#444;padding:4px 0}</style>\n' + '\n'.join(rows), 'utf-8')


def take(exe, folder, names, looks):
    """-> how many pictures are missing because their window could not be shown"""
    bad = in_a_row = 0
    for name in names:
        wrong = 0
        for (theme, scale), language in itertools.product(looks, BOTH):
            try:
                one(exe, folder, name, language, theme, scale, read=(theme, scale) in (('light', 100), ('plain', 100)))
            except (AssertionError, OSError) as reason:
                wrong += 1
                file = file_of(name, language, theme, scale)
                print('WRONG: %s: %s' % (file, reason))
                win.screen(str(folder / ('wrong-%s.png' % file)))
                print(why(exe, name, language, theme, scale))
                if wrong == 2:
                    print('The other pictures of this window are not worth the time')
                    break
        bad, in_a_row = bad + wrong, in_a_row + 1 if wrong else 0
        if in_a_row == 3:
            print('Three windows in a row: the others are not worth the time')
            break
    return bad


def on_a_scaled_screen(exe, folder, names):
    """The other pictures play their scale on a screen with 100 %. Here the screen itself has one, as large as it allows. The front pages show such
    pictures. -> how many went wrong"""
    scale, bad = win.larger_letters(200), 0
    if scale == 100:
        print('::warning::NOT TESTED: this Windows does not let us make its letters larger')
    folder.mkdir(exist_ok=True)
    looks = [(name, language, 'light') for name in names for language in BOTH]
    looks += [(name, language, 'dark') for name in FRONT_PAGE if name in names for language in BOTH]
    for name, language, theme in looks:
        try:
            seen(exe, folder, name, language, theme, scale)
        except (AssertionError, OSError) as reason:
            bad += 1
            print('WRONG: on a screen with %d %%: %s, %s, %s: %s' % (scale, name, language, theme, reason))
            win.screen(str(folder / ('wrong-%s-%s-%s.png' % (name, language, theme))))
    win.larger_letters(100)
    return bad


def main():
    exe, folder = pathlib.Path(sys.argv[1]).resolve(), pathlib.Path(sys.argv[2])
    folder.mkdir(parents=True, exist_ok=True)
    win.large_screen()
    told = subprocess.run([str(exe), '--check'], capture_output=True, timeout=120)
    print(told.stdout.decode('utf-8', 'replace'))
    bad = 0 if told.returncode == 0 else 1                                          # a text is cut off somewhere
    names = subprocess.run([str(exe), '--list'], capture_output=True, timeout=60, check=True).stdout.decode('utf-8').split()
    wanted = [name for name in ','.join(sys.argv[3:]).split(',') if name]
    assert set(wanted) <= set(names), 'no such window: %s' % ', '.join(set(wanted) - set(names))
    names = wanted or names
    bad += take(exe, folder, names, LOOKS)
    for file in too_small(folder, names):
        bad += 1
        print('WRONG: %s is smaller than it must be. A window larger than the screen has to say so in WM_GETMINMAXINFO' % file)
    for name, language in itertools.product(names, BOTH):
        try:
            gone = lost(folder, name, language)
        except FileNotFoundError:                                                   # a missing window is a mistake of its own already
            continue
        except AssertionError as reason:
            gone = [str(reason)]
        if gone:
            bad += 1
            print('WRONG: the plain window of %s, %s, does not show: %s' % (name, language, ' | '.join(gone)))
    bad += on_a_scaled_screen(exe, folder / 'scaled', names)
    if not bad:
        wrong = digits(exe, folder, names)
        if wrong is None:
            print('::warning::NOT TESTED: this Windows draws no Arabic digits, so nobody knows whether our windows would keep 123')
        else:
            print('With Arabic digits switched on in Windows: ' + ('nothing changes' if not wrong else 'WRONG, other digits in ' + ', '.join(wrong)))
            bad = len(wrong)
    try:
        with high_contrast():
            bad += take(exe, folder, names, CONTRAST)
    except (AssertionError, OSError) as reason:
        bad += 1
        print('WRONG: high contrast: %s' % reason)
    page(folder, names)
    made = [file_of(name, language, *look) for name in names for look in LOOKS + CONTRAST for language in BOTH]
    print('%d of %d pictures of %d windows' % (sum((folder / (file + '.png')).exists() for file in made), len(made), len(names)))
    return 1 if bad else 0


if __name__ == '__main__':
    sys.exit(main())
