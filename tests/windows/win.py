"""Small helpers for the tests on Windows: start the program as a normal user, find its windows, press a button, take a picture.

Standard library only. A test never types and never clicks: it sends the same message that a click sends.
"""
import contextlib
import ctypes
import os
import pathlib
import shutil
import struct
import subprocess
import sys
import tempfile
import time
import uuid
import zlib

WINDOWS = sys.platform == 'win32'
if WINDOWS:
    from ctypes import wintypes
    user, gdi, kernel, adv, dwm = (ctypes.WinDLL(n, use_last_error=True) for n in ('user32', 'gdi32', 'kernel32', 'advapi32', 'dwmapi'))
    H, D, W, B, P = wintypes.HANDLE, wintypes.DWORD, wintypes.LPCWSTR, wintypes.BOOL, ctypes.c_void_p
    EACH = ctypes.WINFUNCTYPE(B, H, wintypes.LPARAM)
    for library, name, result, given in (
            (user, 'EnumWindows', B, (EACH, wintypes.LPARAM)), (user, 'GetWindowThreadProcessId', D, (H, P)),
            (user, 'IsWindowVisible', B, (H,)), (user, 'GetClassNameW', ctypes.c_int, (H, wintypes.LPWSTR, ctypes.c_int)),
            (user, 'GetDlgItem', H, (H, ctypes.c_int)), (user, 'GetForegroundWindow', H, ()), (user, 'IsWindowEnabled', B, (H,)),
            (user, 'PostMessageW', B, (H, wintypes.UINT, wintypes.WPARAM, wintypes.LPARAM)), (user, 'GetWindowRect', B, (H, P)),
            (user, 'SendMessageTimeoutW', wintypes.LPARAM, (H, wintypes.UINT, wintypes.WPARAM, P, wintypes.UINT, wintypes.UINT, P)),
            (user, 'PrintWindow', B, (H, H, wintypes.UINT)), (user, 'GetDC', H, (H,)), (user, 'ReleaseDC', ctypes.c_int, (H, H)),
            (user, 'EnumDisplaySettingsW', B, (W, D, P)), (user, 'ChangeDisplaySettingsW', ctypes.c_long, (P, D)),
            (user, 'SetProcessDpiAwarenessContext', B, (H,)), (user, 'GetWindowLongW', ctypes.c_long, (H, ctypes.c_int)),
            (user, 'SetCursorPos', B, (ctypes.c_int, ctypes.c_int)), (gdi, 'CreateCompatibleDC', H, (H,)), (gdi, 'SelectObject', H, (H, H)),
            (user, 'SetWindowPos', B, (H, H) + (ctypes.c_int,) * 4 + (wintypes.UINT,)),
            (user, 'WindowFromPoint', H, (wintypes.POINT,)), (user, 'GetAncestor', H, (H, wintypes.UINT)),
            (user, 'CreateWindowExW', H, (D, W, W, D) + (ctypes.c_int,) * 4 + (H, H, H, P)), (user, 'UpdateWindow', B, (H,)), (user, 'DestroyWindow', B, (H,)),
            (gdi, 'CreateDIBSection', H, (H, P, wintypes.UINT, P, H, D)), (gdi, 'DeleteObject', B, (H,)), (gdi, 'DeleteDC', B, (H,)),
            (gdi, 'BitBlt', B, (H,) + (ctypes.c_int,) * 4 + (H, ctypes.c_int, ctypes.c_int, D)), (user, 'GetSystemMetrics', ctypes.c_int, (ctypes.c_int,)),
            (gdi, 'SetLayout', D, (H, D)), (user, 'GetSysColor', D, (ctypes.c_int,)),
            (dwm, 'DwmGetWindowAttribute', ctypes.c_long, (H, D, P, D)), (kernel, 'CloseHandle', B, (H,)),
            (user, 'DrawTextW', ctypes.c_int, (H, W, ctypes.c_int, P, wintypes.UINT)), (gdi, 'CreateFontW', H, (ctypes.c_int,) * 5 + (D,) * 8 + (W,)),
            (kernel, 'WaitForSingleObject', D, (H, D)), (kernel, 'GetExitCodeProcess', B, (H, P)), (kernel, 'TerminateProcess', B, (H, wintypes.UINT)),
            (kernel, 'OpenProcess', H, (D, B, D)), (kernel, 'CreateFileW', H, (W, D, D, P, D, D, H)), (kernel, 'DeleteFileW', B, (W,)),
            (kernel, 'MoveFileW', B, (W, W)), (kernel, 'ReplaceFileW', B, (W, W, W, D, P, P)), (user, 'IsIconic', B, (H,)),
            (kernel, 'LocalFree', H, (H,)), (adv, 'SaferCreateLevel', B, (D, D, D, P, P)), (adv, 'SaferCloseLevel', B, (H,)),
            (adv, 'SaferComputeTokenFromLevel', B, (H, H, P, D, P)), (adv, 'ConvertStringSidToSidW', B, (W, P)), (adv, 'GetLengthSid', D, (P,)),
            (adv, 'SetTokenInformation', B, (H, ctypes.c_int, P, D)),
            (adv, 'CreateProcessAsUserW', B, (H, W, wintypes.LPWSTR, P, P, B, D, P, W, P, P))):
        function = getattr(library, name)
        function.restype, function.argtypes = result, given
    user.SetProcessDpiAwarenessContext(H(-4))           # real pixels, also on a scaled screen


SCALES = 100, 125, 150, 175, 200, 225, 250, 300, 350, 400, 450, 500                 # percent, as in the settings of Windows


def need(good, what):
    if not good:
        raise OSError('%s failed, Windows error %d' % (what, ctypes.get_last_error()))
    return good


def wait(what, seconds, look, pause=0.1):
    """asks look() again and again until it answers with something"""
    end = time.monotonic() + seconds
    while True:
        answer = look()
        if answer:
            return answer
        if time.monotonic() > end:
            raise AssertionError('waited %g seconds in vain: %s' % (seconds, what))
        time.sleep(pause)


def read(file, seconds=10):
    """What stands in a file that another program is giving its name just now. For a moment after that the other one still holds it, and Windows says
    "Permission denied"; or the old file has gone already, and the new one has not come yet"""
    end = time.monotonic() + seconds
    while True:
        try:
            return file.read_bytes()
        except (FileNotFoundError, PermissionError):
            if time.monotonic() > end:
                raise
            time.sleep(0.02)


def new_folder(name):
    """For one test. Not with tempfile.mkdtemp: since Python 3.12.4 its folders are open only to their owner, and that is the group of
    administrators here. The program under test runs with the rights of a normal person and could not read them"""
    place = pathlib.Path(tempfile.gettempdir()) / ('%s %d %d' % (name, os.getpid(), time.time()))
    place.mkdir()
    return place


def keep(place):
    """copies the folder of a test, with the log of the program, to where the workflow collects it. Nobody looks into the long files"""
    def long_ones(folder, names):
        return [name for name in names if os.path.isfile(os.path.join(folder, name)) and os.path.getsize(os.path.join(folder, name)) > 500000]

    if os.environ.get('NM_KEEP'):
        shutil.copytree(str(place), os.path.join(os.environ['NM_KEEP'], place.name), ignore=long_ones, dirs_exist_ok=True)


# ---------------------------------------------------------------- start as a normal user

class Program:
    def __init__(self, handle, pid):
        self.handle, self.pid = handle, pid

    def running(self):
        return kernel.WaitForSingleObject(self.handle, 0) == 258

    def end(self, seconds):
        """waits for the end, gives the exit code"""
        wait('the program ends by itself', seconds, lambda: not self.running())
        code = wintypes.DWORD()
        need(kernel.GetExitCodeProcess(self.handle, ctypes.byref(code)), 'GetExitCodeProcess')
        return code.value

    def stop(self):
        if self.running():
            kernel.TerminateProcess(self.handle, 99)


@contextlib.contextmanager
def _normal_rights():
    """GitHub's machine works as an administrator without questions. This makes the rights of a normal user, as "runas /trustlevel" does."""
    level, token, sid = H(), H(), P()
    need(adv.SaferCreateLevel(2, 0x20000, 1, ctypes.byref(level), None), 'SaferCreateLevel')
    try:
        need(adv.SaferComputeTokenFromLevel(level, None, ctypes.byref(token), 0, None), 'SaferComputeTokenFromLevel')
        need(adv.ConvertStringSidToSidW('S-1-16-8192', ctypes.byref(sid)), 'ConvertStringSidToSidW')     # medium, as every normal program
        label = struct.pack('PI4x' if ctypes.sizeof(P) == 8 else 'PI', sid.value, 0x20)
        need(adv.SetTokenInformation(token, 25, label, len(label) + adv.GetLengthSid(sid)), 'SetTokenInformation')
        yield token
    finally:
        adv.SaferCloseLevel(level)
        if sid:
            kernel.LocalFree(sid)
        if token:
            kernel.CloseHandle(token)


def start(command, extra=None, folder=None):
    """command: a list, as for subprocess. extra: more environment variables. The program gets no black window of its own and not the one of the
    test either: that one belongs to an administrator, and a program with normal rights cannot start in it (error 0xC0000142)"""
    around = dict(os.environ, **{k: str(v) for k, v in (extra or {}).items()})
    block = ctypes.create_unicode_buffer('\0'.join('%s=%s' % pair for pair in sorted(around.items(), key=lambda p: p[0].upper())) + '\0')
    line = ctypes.create_unicode_buffer(subprocess.list2cmdline([str(c) for c in command]))
    size = 104 if ctypes.sizeof(P) == 8 else 68                                     # STARTUPINFOW, all zero but its size
    startup, made = ctypes.create_string_buffer(struct.pack('I', size), size), (ctypes.c_size_t * 4)()
    with _normal_rights() as token:
        need(adv.CreateProcessAsUserW(token, None, line, None, None, False, 0x408, block, str(folder) if folder else None, startup, made),
             'CreateProcessAsUserW')
    kernel.CloseHandle(H(made[1]))
    return Program(H(made[0]), made[2] & 0xFFFFFFFF)


def package_of(handle):
    """-> the full name of the package that a running program belongs to, or None. -1: the program that asks"""
    letters, name = D(300), ctypes.create_unicode_buffer(300)
    kernel.GetPackageFullName.argtypes, kernel.GetPackageFullName.restype = (H, P, wintypes.LPWSTR), ctypes.c_long
    answer = kernel.GetPackageFullName(H(handle) if isinstance(handle, int) else handle, ctypes.byref(letters), name)
    assert answer in (0, 15700), 'GetPackageFullName: %d' % answer                  # 15700: it belongs to none
    return name.value if answer == 0 else None


# ---------------------------------------------------------------- windows and buttons

def large_screen():
    """GitHub's machine starts with 1024 x 768 points, and Windows makes no window larger than its screen. The PC of a person is never changed"""
    mode = ctypes.create_string_buffer(220)                                         # DEVMODEW
    struct.pack_into('<H', mode, 68, 220)
    if os.environ.get('GITHUB_ACTIONS') and user.EnumDisplaySettingsW(None, 0xFFFFFFFF, mode) and struct.unpack_from('<II', mode, 172) < (1920, 1080):
        struct.pack_into('<I', mode, 72, 0x180000)                                  # change only width and height, until the next start of the PC
        struct.pack_into('<II', mode, 172, 1920, 1080)
        user.ChangeDisplaySettingsW(mode, 0)
    mouse_away()
    size = user.GetSystemMetrics(0), user.GetSystemMetrics(1)
    print('screen: %d x %d' % size)
    return size


def mouse_away():
    """in the middle of the screen it would light up a button. The mouse of a person is never moved"""
    if os.environ.get('GITHUB_ACTIONS'):
        user.SetCursorPos(0, 0)


def larger_letters(percent):
    """What somebody does in the settings of Windows for a screen with small letters, until the next start of the PC. The PC of a person is never
    changed. No page of Microsoft describes these two questions, so a Windows may refuse them. -> the percent that the screen has now"""
    paths, modes = wintypes.UINT(), wintypes.UINT()
    if not os.environ.get('GITHUB_ACTIONS') or user.GetDisplayConfigBufferSizes(2, ctypes.byref(paths), ctypes.byref(modes)):     # 2: those in use
        return 100
    path, mode = ctypes.create_string_buffer(72 * paths.value), ctypes.create_string_buffer(64 * modes.value)
    user.QueryDisplayConfig(2, ctypes.byref(paths), path, ctypes.byref(modes), mode, None)
    first = path.raw[:12]                                                           # the adapter and the number of the first screen
    asked = ctypes.create_string_buffer(struct.pack('<iI', -3, 32) + first, 32)
    if user.DisplayConfigGetDeviceInfo(asked):
        return 100
    least, _, most = struct.unpack_from('<3i', asked, 20)                           # steps, counted from what Windows recommends for this screen
    step = min(SCALES.index(percent) + least, most)
    user.DisplayConfigSetDeviceInfo(ctypes.create_string_buffer(struct.pack('<iI', -4, 24) + first + struct.pack('<i', step), 24))
    time.sleep(3)                                                                   # the desktop follows, and the mouse stands in its middle again
    mouse_away()
    print('letters on the screen: %d %%' % SCALES[step - least])
    return SCALES[step - least]


@contextlib.contextmanager
def wall(is_dark, window):
    """The whole screen white or black, right behind this window: nothing else shows through its edge"""
    kind = 0x80000000 | (4 if is_dark else 6)                                       # WS_POPUP, and SS_BLACKRECT or SS_WHITERECT
    size = user.GetSystemMetrics(0), user.GetSystemMetrics(1)
    made = need(user.CreateWindowExW(0x08000080, 'Static', None, kind, 0, 0, *size, None, None, None, None), 'CreateWindowExW')
    try:
        need(user.SetWindowPos(made, window, 0, 0, 0, 0, 0x53), 'SetWindowPos')     # only its place among the windows. It is shown, and not active
        user.UpdateWindow(made)
        time.sleep(0.5)
        yield
    finally:
        user.DestroyWindow(made)


def is_in_view(window):
    """whether a person sees it: no other window lies over its middle"""
    place = wintypes.RECT()
    user.GetWindowRect(window, ctypes.byref(place))
    found = user.WindowFromPoint(wintypes.POINT((place.left + place.right) // 2, (place.top + place.bottom) // 2))
    return user.GetAncestor(found, 2) == window                                     # GA_ROOT: the window to which a button belongs


def windows(pid=None):
    found = []

    def one(window, _):
        owner = wintypes.DWORD()
        user.GetWindowThreadProcessId(window, ctypes.byref(owner))
        if user.IsWindowVisible(window) and (pid is None or owner.value == pid):
            found.append(window)
        return True

    user.EnumWindows(EACH(one), 0)
    return found


def kind(window):
    name = ctypes.create_unicode_buffer(256)
    user.GetClassNameW(window, name, 256)
    return name.value


def text(window):
    """also the text of a control in another program, which GetWindowText does not give"""
    words, answer = ctypes.create_unicode_buffer(4096), ctypes.c_size_t()
    user.SendMessageTimeoutW(window, 0x000D, 4096, words, 2, 2000, ctypes.byref(answer))
    return words.value


def program_of(window):
    """-> the program that a window belongs to, when we have not started it ourselves"""
    pid = wintypes.DWORD()
    user.GetWindowThreadProcessId(window, ctypes.byref(pid))
    return Program(need(kernel.OpenProcess(0x101001, False, pid.value), 'OpenProcess'), pid.value)          # wait for its end, ask for its number, stop it


def control(window, number):
    return user.GetDlgItem(window, number) or None


def press(window, number):
    """the same message that a click sends. Works on windows of our own and on the task dialogs of Windows, so the program may use both"""
    button = control(window, number)
    if not button and kind(window) == '#32770':                                     # a task dialog keeps its buttons to itself
        need(user.PostMessageW(window, 0x0400 + 102, number, 0), 'PostMessageW')    # TDM_CLICK_BUTTON
        return
    assert button and user.IsWindowVisible(button) and user.IsWindowEnabled(button), 'no button %d to press' % number
    need(user.PostMessageW(window, 0x0111, number, button), 'PostMessageW')         # WM_COMMAND


def is_ticked(window, number):
    """whether the box with this number has a tick. Without such a box there is none"""
    box, answer = control(window, number), ctypes.c_size_t()
    told = box and user.SendMessageTimeoutW(box, 0x00F0, 0, None, 2, 2000, ctypes.byref(answer))                # BM_GETCHECK
    return bool(told and answer.value == 1)


def close(window):
    user.PostMessageW(window, 0x0010, 0, 0)


# ---------------------------------------------------------------- pictures

def png(path, width, height, colours, line, box=None):
    """colours: blue, green, red, nothing for every point, from the top line down. box: the part to keep"""
    left, top, right, bottom = box or (0, 0, width, height)
    raw = bytearray()
    for y in range(top, bottom):
        part = colours[y * line + 4 * left:y * line + 4 * right]
        points = bytearray(3 * (right - left))
        points[0::3], points[1::3], points[2::3] = part[2::4], part[1::4], part[0::4]
        raw += b'\0' + points

    def chunk(name, data):
        return struct.pack('>I', len(data)) + name + data + struct.pack('>I', zlib.crc32(name + data))

    with open(path, 'wb') as file:
        file.write(b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', struct.pack('>IIBBBBB', right - left, bottom - top, 8, 2, 0, 0, 0))
                   + chunk(b'IDAT', zlib.compress(bytes(raw), 9)) + chunk(b'IEND', b''))
    return len({bytes(colours[n:n + 3]) for n in range(0, len(colours) - 3, 4 * 97)})       # number of colours, 1 means an empty picture


def _colours(width, height, draw):
    """draw paints on a page in memory. -> its colours, from the top line down"""
    screen, bits = user.GetDC(None), P()
    page = gdi.CreateCompatibleDC(screen)
    head = struct.pack('<IiiHHIIiiII', 40, width, -height, 1, 32, 0, 0, 0, 0, 0, 0)
    image = need(gdi.CreateDIBSection(page, head, 0, ctypes.byref(bits), None, 0), 'CreateDIBSection')
    old = gdi.SelectObject(page, image)
    try:
        need(draw(screen, page), 'drawing the picture')
        gdi.GdiFlush()
        return ctypes.string_at(bits, width * height * 4)
    finally:
        gdi.SelectObject(page, old)
        gdi.DeleteObject(image)
        gdi.DeleteDC(page)
        user.ReleaseDC(None, screen)


def picture(window, path):
    """Asks the window itself to draw, so it may be covered or partly outside the screen. -> what the screen has to show there, for `as_on_the_screen`"""
    whole, seen = wintypes.RECT(), wintypes.RECT()
    need(user.GetWindowRect(window, ctypes.byref(whole)), 'GetWindowRect')
    if dwm.DwmGetWindowAttribute(window, 9, ctypes.byref(seen), 16):                # without the invisible border of 7 points
        seen = whole
    width, height = whole.right - whole.left, whole.bottom - whole.top
    colours = _colours(width, height, lambda _, page: user.PrintWindow(window, page, 2))            # 2: PW_RENDERFULLCONTENT
    if user.GetWindowLongW(window, -20) & 0x400000:                                 # WS_EX_LAYOUTRTL: this function gives such a window as in a mirror
        points = memoryview(colours).cast('I')
        colours = b''.join(points[y * width:(y + 1) * width][::-1].tobytes() for y in range(height))
    number = png(path, width, height, colours, width * 4,
                 (seen.left - whole.left, seen.top - whole.top, seen.right - whole.left, seen.bottom - whole.top))
    assert number > 3, 'the picture %s is empty' % path
    return colours, whole, seen


def as_on_the_screen(taken):
    """-> how much of a picture is the same as on the screen, from 0 to 1. The window must stand in front. Its corners and its shadow do not count"""
    colours, whole, seen = taken
    width, height = whole.right - whole.left, whole.bottom - whole.top
    there = _colours(width, height, lambda screen, page: gdi.BitBlt(page, 0, 0, width, height, screen, whole.left, whole.top, 0x40CC0020))
    edge, equal = 12, 0
    lines = range(seen.top - whole.top + edge, seen.bottom - whole.top - edge)
    first, last = (seen.left - whole.left + edge) * 4, (seen.right - whole.left - edge) * 4

    def line(points, y):
        """without every fourth byte: it says how much a point covers, and the screen has no such thing"""
        one = bytearray(points[y * width * 4 + first:y * width * 4 + last])
        one[3::4] = bytes(len(one) // 4)
        return one

    for y in lines:
        ours, seen_there = line(colours, y), line(there, y)
        equal += len(ours) if ours == seen_there else 4 * sum(ours[at:at + 4] == seen_there[at:at + 4] for at in range(0, len(ours), 4))
    return equal / (len(lines) * (last - first))


def from_the_screen(taken, path):
    """A window in front of a `wall`, as somebody sees it: with the thin line that Windows draws around it. taken: what `picture` has told of it"""
    _, _, seen = taken
    width, height = seen.right - seen.left, seen.bottom - seen.top
    png(path, width, height, _colours(width, height, lambda screen, page: gdi.BitBlt(page, 0, 0, width, height, screen, seen.left, seen.top, 0x40CC0020)),
        width * 4)


def plain(words, how=0, path=None, mirrored=False):
    """a line of text the way Windows draws it for a program that takes no special care, as colours. how: the flags of DrawText"""
    font, box = need(gdi.CreateFontW(-24, 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 0, 0, 'Segoe UI'), 'CreateFontW'), wintypes.RECT(0, 0, 400, 40)

    def draw(_, page):
        if mirrored:
            gdi.SetLayout(page, 1)                                                  # LAYOUT_RTL, as in an Arabic window
        old = gdi.SelectObject(page, font)
        done = user.DrawTextW(page, words, -1, ctypes.byref(box), how | 0x800)      # DT_NOPREFIX: & is a letter
        gdi.SelectObject(page, old)
        return done

    try:
        colours = _colours(400, 40, draw)
    finally:
        gdi.DeleteObject(font)
    if path:
        png(path, 400, 40, colours, 1600)
    return colours


def screen(path, with_the_taskbar=True):
    """The whole screen, for the case that something went wrong where nobody was looking"""
    seen = wintypes.RECT(0, 0, user.GetSystemMetrics(0), user.GetSystemMetrics(1))
    if not with_the_taskbar:
        need(user.SystemParametersInfoW(0x30, 0, ctypes.byref(seen), 0), 'SystemParametersInfoW')               # SPI_GETWORKAREA
    width, height = seen.right - seen.left, seen.bottom - seen.top
    png(path, width, height, _colours(width, height, lambda s, page: gdi.BitBlt(page, 0, 0, width, height, s, seen.left, seen.top, 0x40CC0020)), width * 4)


# ---------------------------------------------------------------- objects of Windows (COM)

def method(thing, place, *kinds):
    """one function of an object, by its place in the table of its functions"""
    table = ctypes.cast(ctypes.cast(thing, ctypes.POINTER(P))[0], ctypes.POINTER(P))
    call = ctypes.WINFUNCTYPE(ctypes.c_long, P, *kinds)(table[place])
    return lambda *given: call(thing, *given)


RELEASE = 2


def handlers(extension, then=lambda name, program: None):
    """-> {name: program}, the list that Windows shows under "Open with" for this extension. then: gets each name with the object that starts the program"""
    shell, ole, each, found = ctypes.WinDLL('shell32'), ctypes.WinDLL('ole32'), P(), {}
    ole.CoInitialize(None)
    ole.CoTaskMemFree.argtypes = (P,)
    shell.SHAssocEnumHandlers.argtypes = (W, ctypes.c_int, P)
    assert shell.SHAssocEnumHandlers(extension, 0, ctypes.byref(each)) == 0, 'SHAssocEnumHandlers'

    def word(thing, place):
        letters = P()
        method(thing, place, P)(ctypes.byref(letters))
        answer = ctypes.wstring_at(letters.value) if letters.value else ''
        ole.CoTaskMemFree(letters)
        return answer

    one, number, following = P(), D(), method(each, 3, D, P, P)                     # 3: Next
    while following(1, ctypes.byref(one), ctypes.byref(number)) == 0 and number.value:
        name = word(one, 4)                                                         # 4: GetUIName
        found[name] = word(one, 3)                                                  # 3: GetName
        then(name, one)
        method(one, RELEASE)()
    method(each, RELEASE)()
    return found


def open_with(name, file):
    """the click on this program in the list "Open with" of a file"""
    shell, item, data, file = ctypes.WinDLL('shell32'), P(), P(), pathlib.Path(file)
    an_item, as_data, a_data_object = (uuid.UUID(one).bytes_le for one in (
        '43826d1e-e718-42ee-bc55-a1e261c37bfe', 'b8c0bd9f-ed24-455c-83e6-d5390c4fe8c4', '0000010e-0000-0000-c000-000000000046'))
    shell.SHCreateItemFromParsingName.argtypes = (W, P, P, P)

    def click(shown, program):
        if shown == name:
            assert shell.SHCreateItemFromParsingName(str(file), None, an_item, ctypes.byref(item)) == 0, 'SHCreateItemFromParsingName'
            assert method(item, 3, P, P, P, P)(None, as_data, a_data_object, ctypes.byref(data)) == 0, 'BindToHandler'
            assert method(program, 8, P)(data) == 0, 'Invoke'

    assert name in handlers(file.suffix, click), '%s is not in the list' % name


# ---------------------------------------------------------------- what a screen reader sees

KINDS = {50000: 'Button', 50002: 'CheckBox', 50003: 'ComboBox', 50004: 'Edit', 50005: 'Hyperlink', 50006: 'Image', 50007: 'ListItem', 50008: 'List',
         50013: 'RadioButton', 50014: 'ScrollBar', 50020: 'Text', 50026: 'Group', 50027: 'Thumb', 50028: 'DataGrid', 50029: 'DataItem', 50030: 'Document',
         50032: 'Window', 50033: 'Pane', 50034: 'Header', 50035: 'HeaderItem', 50036: 'Table', 50037: 'TitleBar'}


def reader(pid):
    """The windows of a program as text, the way Narrator gets them: UI Automation. Not through PowerShell: its older way knows no buttons and no lists"""
    ole, forget = ctypes.WinDLL('ole32'), ctypes.WinDLL('oleaut32').SysFreeString
    forget.argtypes = (P,)
    ole.CoInitialize(None)
    name, kind = (uuid.UUID(one).bytes_le for one in ('ff48dba4-60ef-4201-aa87-54103eef594e', '30cbe57d-d9d0-452a-ab13-7ac5ac4825ee'))
    automation, walker, lines = P(), P(), []
    assert ole.CoCreateInstance(name, None, 1, kind, ctypes.byref(automation)) == 0, 'CUIAutomation'
    method(automation, 14, P)(ctypes.byref(walker))                                 # ControlViewWalker

    def word(element, place):
        letters = P()
        method(element, place, P)(ctypes.byref(letters))
        answer = ctypes.wstring_at(letters.value) if letters.value else ''
        forget(letters)
        return answer

    def number(element, place):
        answer = ctypes.c_int()
        method(element, place, P)(ctypes.byref(answer))
        return answer.value

    def show(element, depth):                                                       # 21: ControlType, 23: Name, 27: IsKeyboardFocusable, 29: AutomationId, 31: HelpText
        more = word(element, 31)
        lines.append('%s%s "%s" id=%s%s%s' % ('  ' * depth, KINDS.get(number(element, 21), number(element, 21)), word(element, 23), word(element, 29),
                                              ' key' if number(element, 27) else '', ' help="%s"' % more if more else ''))
        child, following = P(), P()
        method(walker, 4, P, P)(element, ctypes.byref(child))                       # GetFirstChildElement
        while child.value:
            show(child, depth + 1)
            method(walker, 6, P, P)(child, ctypes.byref(following))                 # GetNextSiblingElement
            method(child, RELEASE)()
            child, following = following, P()

    for window in windows(pid):
        element = P()
        if method(automation, 6, H, P)(window, ctypes.byref(element)) == 0:         # ElementFromHandle
            show(element, 0)
            method(element, RELEASE)()
    method(walker, RELEASE)()
    method(automation, RELEASE)()
    assert lines, 'no answer from UI Automation'
    return '\n'.join(lines) + '\n'
