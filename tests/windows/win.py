"""Small helpers for the tests on Windows: start the program as a normal user, find its windows, press a button, take a picture.

Standard library only. A test never types and never moves the mouse: it sends the same message that a click sends.
"""
import base64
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
            (user, 'SetProcessDpiAwarenessContext', B, (H,)), (gdi, 'CreateCompatibleDC', H, (H,)), (gdi, 'SelectObject', H, (H, H)),
            (gdi, 'CreateDIBSection', H, (H, P, wintypes.UINT, P, H, D)), (gdi, 'DeleteObject', B, (H,)), (gdi, 'DeleteDC', B, (H,)),
            (gdi, 'BitBlt', B, (H,) + (ctypes.c_int,) * 4 + (H, ctypes.c_int, ctypes.c_int, D)), (user, 'GetSystemMetrics', ctypes.c_int, (ctypes.c_int,)),
            (dwm, 'DwmGetWindowAttribute', ctypes.c_long, (H, D, P, D)), (kernel, 'CloseHandle', B, (H,)),
            (user, 'DrawTextW', ctypes.c_int, (H, W, ctypes.c_int, P, wintypes.UINT)), (gdi, 'CreateFontW', H, (ctypes.c_int,) * 5 + (D,) * 8 + (W,)),
            (kernel, 'WaitForSingleObject', D, (H, D)), (kernel, 'GetExitCodeProcess', B, (H, P)), (kernel, 'TerminateProcess', B, (H, wintypes.UINT)),
            (kernel, 'LocalFree', H, (H,)), (adv, 'SaferCreateLevel', B, (D, D, D, P, P)), (adv, 'SaferCloseLevel', B, (H,)),
            (adv, 'SaferComputeTokenFromLevel', B, (H, H, P, D, P)), (adv, 'ConvertStringSidToSidW', B, (W, P)), (adv, 'GetLengthSid', D, (P,)),
            (adv, 'SetTokenInformation', B, (H, ctypes.c_int, P, D)),
            (adv, 'CreateProcessAsUserW', B, (H, W, wintypes.LPWSTR, P, P, B, D, P, W, P, P))):
        function = getattr(library, name)
        function.restype, function.argtypes = result, given
    user.SetProcessDpiAwarenessContext(H(-4))           # real pixels, also on a scaled screen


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


def new_folder(name):
    """For one test. Not with tempfile.mkdtemp: since Python 3.12.4 its folders are open only to their owner, and that is the group of
    administrators here. The program under test runs with the rights of a normal person and could not read them"""
    place = pathlib.Path(tempfile.gettempdir()) / ('%s %d %d' % (name, os.getpid(), time.time()))
    place.mkdir()
    return place


def keep(place):
    """copies the folder of a test, with the log of the program, to where the workflow collects it"""
    if os.environ.get('NM_KEEP'):
        shutil.copytree(str(place), os.path.join(os.environ['NM_KEEP'], place.name), dirs_exist_ok=True)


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


# ---------------------------------------------------------------- windows and buttons

def large_screen():
    """GitHub's machine starts with 1024 x 768 points, and Windows makes no window larger than its screen. The PC of a person is never changed"""
    mode = ctypes.create_string_buffer(220)                                         # DEVMODEW
    struct.pack_into('<H', mode, 68, 220)
    if os.environ.get('GITHUB_ACTIONS') and user.EnumDisplaySettingsW(None, 0xFFFFFFFF, mode) and struct.unpack_from('<II', mode, 172) < (1920, 1080):
        struct.pack_into('<I', mode, 72, 0x180000)                                  # change only width and height, until the next start of the PC
        struct.pack_into('<II', mode, 172, 1920, 1080)
        user.ChangeDisplaySettingsW(mode, 0)
    size = user.GetSystemMetrics(0), user.GetSystemMetrics(1)
    print('screen: %d x %d' % size)
    return size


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
    """Asks the window itself to draw, so it may be covered or partly outside the screen"""
    whole, seen = wintypes.RECT(), wintypes.RECT()
    need(user.GetWindowRect(window, ctypes.byref(whole)), 'GetWindowRect')
    if dwm.DwmGetWindowAttribute(window, 9, ctypes.byref(seen), 16):                # without the invisible border of 7 points
        seen = whole
    width, height = whole.right - whole.left, whole.bottom - whole.top
    colours = _colours(width, height, lambda _, page: user.PrintWindow(window, page, 2))            # 2: PW_RENDERFULLCONTENT
    number = png(path, width, height, colours, width * 4,
                 (seen.left - whole.left, seen.top - whole.top, seen.right - whole.left, seen.bottom - whole.top))
    assert number > 3, 'the picture %s is empty' % path


def plain(words, how=0, path=None):
    """a line of text the way Windows draws it for a program that takes no special care, as colours. how: the flags of DrawText"""
    font, box = need(gdi.CreateFontW(-24, 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 0, 0, 'Segoe UI'), 'CreateFontW'), wintypes.RECT(0, 0, 400, 40)

    def draw(_, page):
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


def screen(path):
    """The whole screen, for the case that something went wrong where nobody was looking"""
    width, height = user.GetSystemMetrics(0), user.GetSystemMetrics(1)
    png(path, width, height, _colours(width, height, lambda s, page: gdi.BitBlt(page, 0, 0, width, height, s, 0, 0, 0x40CC0020)), width * 4)


# ---------------------------------------------------------------- "Open with"

def handlers(extension):
    """-> {name: program}, the list that Windows shows under "Open with" for this extension"""
    shell, ole, each, found = ctypes.WinDLL('shell32'), ctypes.WinDLL('ole32'), P(), {}
    ole.CoInitialize(None)
    ole.CoTaskMemFree.argtypes = (P,)
    shell.SHAssocEnumHandlers.argtypes = (W, ctypes.c_int, P)
    assert shell.SHAssocEnumHandlers(extension, 0, ctypes.byref(each)) == 0, 'SHAssocEnumHandlers'

    def method(thing, place, *kinds):                                               # one function of a COM object, by its place in the table
        table = ctypes.cast(ctypes.cast(thing, ctypes.POINTER(P))[0], ctypes.POINTER(P))
        call = ctypes.WINFUNCTYPE(ctypes.c_long, P, *kinds)(table[place])
        return lambda *given: call(thing, *given)

    def word(thing, place):
        letters = P()
        method(thing, place, P)(ctypes.byref(letters))
        answer = ctypes.wstring_at(letters.value) if letters.value else ''
        ole.CoTaskMemFree(letters)
        return answer

    one, number, following = P(), D(), method(each, 3, D, P, P)                     # 3: Next
    while following(1, ctypes.byref(one), ctypes.byref(number)) == 0 and number.value:
        found[word(one, 4)] = word(one, 3)                                          # 4: GetUIName, 3: GetName
        method(one, 2)()                                                            # 2: Release
    method(each, 2)()
    return found


# ---------------------------------------------------------------- what a screen reader sees

READER = r'''
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$walker = [System.Windows.Automation.TreeWalker]::ControlViewWalker
function Show($element, $depth) {
  $now = $element.Current
  ('  ' * $depth) + $now.ControlType.ProgrammaticName.Replace('ControlType.', '') + ' "' + $now.Name + '" id=' + $now.AutomationId + $(if ($now.IsKeyboardFocusable) { ' key' } else { '' })
  $child = $walker.GetFirstChild($element)
  while ($child) { Show $child ($depth + 1); $child = $walker.GetNextSibling($child) }
}
$mine = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ProcessIdProperty, [int]$env:NM_PID)
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
[System.Windows.Automation.AutomationElement]::RootElement.FindAll([System.Windows.Automation.TreeScope]::Children, $mine) | ForEach-Object { Show $_ 0 }
'''


def reader(pid):
    """The windows of a program as text, the way Narrator gets them (UI Automation, a part of Windows PowerShell 5.1)"""
    script = base64.b64encode(READER.encode('utf-16-le')).decode()
    done = subprocess.run(['powershell', '-NoProfile', '-NonInteractive', '-EncodedCommand', script],
                          env=dict(os.environ, NM_PID=str(pid)), capture_output=True, timeout=120)
    told = done.stdout.decode('utf-8', 'replace')
    assert done.returncode == 0 and told.strip(), 'no answer from UI Automation: ' + done.stderr.decode('utf-8', 'replace')[:500]
    return told
