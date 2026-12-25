"""Takes a picture of every window of NoMangle, in English and Arabic, light, dark and in high contrast, at 100, 125, 150 and 200 percent.

    python tests/windows/pictures.py target/release/nomangle-pictures.exe pictures [NAME,NAME]

With names only these windows: quicker while one of them is being made. Without names all of them, as before a release.

nomangle-pictures.exe is made only for this (feature "pictures"): the same windows from the same code, filled with invented data.
It is not in the download. It knows:  --list (names of the windows)   --check (does every text fit, in both languages, at every size?)
and NAME --lang en --theme light --scale 100 (shows one window until it is closed).
The page index.html shows all pictures side by side, so that one look is enough.

Then a trap for Arabic PCs: there Windows may draw the digits 123 of a text as Arabic digits. In a list that promises to show what
stands in the file, that would be wrong. So the windows are drawn once more on a PC that is set like this, and nothing may be different.
"""
import contextlib
import ctypes
import html
import itertools
import os
import pathlib
import struct
import subprocess
import sys
import time
import uuid

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import win                                                                          # noqa: E402

LOOKS = [('light', 100), ('dark', 100), ('light', 125), ('light', 150), ('light', 200)]
CONTRAST = [('contrast', 100)]                                                      # needs a Windows that is set like this, so they come last
BOTH = ('en', 'ar')


def file_of(name, language, theme, scale):
    return '%s-%s-%s-%d' % (name, language, theme, scale)


def one(exe, folder, name, language, theme, scale, read=False):
    """read: also write down what a screen reader gets, and see whether the picture shows what stands on the screen"""
    file = file_of(name, language, theme, scale)
    shown = win.start([exe, name, '--lang', language, '--theme', theme, '--scale', scale])

    def look():
        assert shown.running(), '%s ended without a window' % file
        return next(iter(win.windows(shown.pid)), None)

    try:
        window = win.wait('the window %s' % file, 20, look)
        time.sleep(0.4)                                                             # task dialogs fade in
        taken = win.picture(window, str(folder / (file + '.png')))
        if read:
            same = win.as_on_the_screen(taken)
            if same < 0.99:
                print('%s: only %.1f %% of the picture is the same as on the screen' % (file, 100 * same))
                win.screen(str(folder / ('screen-%s.png' % file)))
            (folder / (file + '.txt')).write_text(win.reader(shown.pid), 'utf-8')
        win.close(window)
        assert shown.end(10) == 0, '%s did not close with the cross' % file
    finally:
        shown.stop()


def why(exe, name, language, theme, scale):
    """the same window once more, and this time somebody listens to what the program says, and to what Windows says about its end"""
    command = [str(exe), name, '--lang', language, '--theme', theme, '--scale', str(scale)]
    try:
        told = subprocess.run(command, capture_output=True, timeout=5)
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


def take_theme(file):
    """What a click on a theme in the settings of Windows does. Starting the file would do it too, but open the settings"""
    ole, words, manager = ctypes.WinDLL('ole32'), ctypes.WinDLL('oleaut32'), win.P()
    words.SysAllocString.restype, words.SysAllocString.argtypes = win.P, (win.W,)
    ole.CoInitialize(None)
    name, kind = (uuid.UUID(one).bytes_le for one in ('c04b329e-5823-4415-9c93-ba44688947b0', '0646ebbe-c1b7-4045-8fd0-ffd65d3fc792'))
    answer = ole.CoCreateInstance(name, None, 1, kind, ctypes.byref(manager))
    assert answer == 0, 'the object for themes: %#x' % (answer & 0xFFFFFFFF)
    answer = win.method(manager, 4, win.P)(words.SysAllocString(str(file)))         # 4: ApplyTheme
    assert answer == 0, 'the theme %s: %#x' % (file, answer & 0xFFFFFFFF)


@contextlib.contextmanager
def high_contrast(take_theme=take_theme):
    """This Windows draws every button, every box and the edge of every window in high contrast, until the end of the block"""
    import winreg
    themes = pathlib.Path(os.environ['SystemRoot']) / 'Resources'
    old = themes / 'Themes' / 'aero.theme'
    with contextlib.suppress(OSError), winreg.OpenKey(winreg.HKEY_CURRENT_USER, r'Software\Microsoft\Windows\CurrentVersion\Themes') as key:
        known = pathlib.Path(winreg.QueryValueEx(key, 'CurrentTheme')[0])
        old = known if known.exists() else old
    take_theme(themes / 'Ease of Access Themes' / 'hcblack.theme')
    try:
        win.wait('the black ground of high contrast', 30, lambda: win.user.GetSysColor(5) == 0)
        time.sleep(3)                                                               # the parts of the theme follow one after the other
        yield
    finally:
        take_theme(old)


def careless():
    """123, drawn by a new program that knows nothing of this trap"""
    code = 'import sys; sys.path.insert(0, %r); import win; sys.stdout.buffer.write(win.plain("123"))' % str(pathlib.Path(__file__).resolve().parent)
    return subprocess.run([sys.executable, '-c', code], capture_output=True, timeout=60, check=True).stdout


def digits(exe, folder, names):
    """-> the windows that look different on a PC with Arabic digits. None: this machine cannot say it"""
    usual, again, different = careless(), folder / 'arabic-digits', []
    again.mkdir(exist_ok=True)
    with arabic_digits():
        if careless() == usual:
            return None
        for name in names:
            for language in BOTH:
                file = file_of(name, language, 'light', 100) + '.png'
                for _ in range(3):                                                  # the title bar may once be active and once not
                    one(exe, again, name, language, 'light', 100)
                    if (again / file).read_bytes() == (folder / file).read_bytes():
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
                one(exe, folder, name, language, theme, scale, read=(theme, scale) == ('light', 100))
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
