"""Does NoMangle still answer when nobody has touched the file for half an hour?

    python tests/windows/long_wait.py target/release/nomangle.exe

Three files at the same time, each with a program and a home of its own. A script plays Excel, see like_excel.py:

    the file      is open and nobody saves. Only after half an hour comes the first change
    the list      of changes stands there all that time, and only then somebody presses "Write"
    the question  about a date stands there all that time, and only then somebody answers it

Meanwhile the program must not grow. Before that the same three take only a few seconds, so that a mistake in here shows at once.
"""
import argparse
import ctypes
import functools
import os
import pathlib
import struct
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import win                                                                          # noqa: E402
from bad_moments import ANSWER                                                      # noqa: E402
from like_excel import DECIDE, WRITE, Editor, NoMangle, edit, register, side_by_side     # noqa: E402


def used(program):
    """-> handles, objects on the screen, megabytes of memory, seconds of the processor"""
    handles, times = ctypes.c_ulong(), [ctypes.c_ulonglong() for _ in range(4)]
    memory = ctypes.create_string_buffer(struct.pack('I76x', 80), 80)                # PROCESS_MEMORY_COUNTERS_EX
    win.need(win.kernel.GetProcessHandleCount(program.handle, ctypes.byref(handles)), 'GetProcessHandleCount')
    win.need(win.kernel.K32GetProcessMemoryInfo(program.handle, memory, 80), 'K32GetProcessMemoryInfo')
    win.need(win.kernel.GetProcessTimes(program.handle, *[ctypes.byref(one) for one in times]), 'GetProcessTimes')
    seen = sum(win.user.GetGuiResources(program.handle, kind) for kind in (0, 1))
    return handles.value, seen, struct.unpack_from('Q', memory, 72)[0] / 2 ** 20, (times[2].value + times[3].value) / 1e7


def nothing_happens(program, minutes):
    """-> what the program needed in this time"""
    time.sleep(min(60, minutes * 30))                                               # right after a click it may still be busy
    before, end = used(program), time.monotonic() + minutes * 60
    while time.monotonic() < end:
        assert program.running(), 'the program ended while it had to wait'
        time.sleep(1)
    after = used(program)
    told = 'handles %d to %d, objects on the screen %d to %d, memory %.1f to %.1f MB, %.1f s of the processor' % (
        before[0], after[0], before[1], after[1], before[2], after[2], after[3] - before[3])
    assert after[0] < before[0] + 20 and after[1] < before[1] + 20 and after[2] < before[2] + 10, 'the program grows: ' + told
    return told


def day(exe, csv, minutes, what, folder, running):
    file, before = folder / csv.name, csv.read_bytes()
    file.write_bytes(before)
    nm = NoMangle(exe, file, folder / 'home')
    running.append(nm.program.stop)
    path = nm.workbook()
    editor, first = Editor(path, 'rename'), path.read_bytes()
    editor.open()
    running.append(editor.let_go)
    change = edit(first, {'G2': 14, 'G3': 46380} if what == 'the question' else {'G2': 14})             # 46380 is a day in December 2026

    if what != 'the file':
        editor.save(change)
        assert nm.next('changes', 0)['unclear'] == ('1' if what == 'the question' else '0')
    if what == 'the question':
        win.press(nm.window(), DECIDE)                                              # "Answer 1 question"
        win.wait('the question comes', 10, lambda: nm.shows(ANSWER))
    told = nothing_happens(nm.program, minutes)

    if what == 'the file':
        editor.save(change)
        nm.next('changes', 0, 15)
    if what == 'the question':
        win.press(nm.window(), ANSWER)                                              # "Keep 0.99"
        win.wait('the list is back', 10, lambda: nm.shows(WRITE) and not nm.shows(DECIDE))
        time.sleep(1)
    assert file.read_bytes() == before, 'the CSV changed before the person said yes'
    win.press(nm.window(), WRITE)
    nm.next('written', 0)
    wanted = before.replace(b',13.50,910', b',14.00,910')
    assert wanted != before and file.read_bytes() == wanted, 'the CSV is not what it must be'
    editor.close()
    code = nm.program.end(30)
    assert code == 0, 'the program ended with %d' % code
    assert not editor.disturbed, 'Excel was disturbed while saving: %s' % editor.disturbed[:5]
    return 'ok, ' + told


def main():
    words = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    words.add_argument('exe', type=pathlib.Path)
    words.add_argument('--csv', type=pathlib.Path, default=pathlib.Path('vectors/real-excel/1-utf8-bom-comma-crlf.csv'))
    words.add_argument('--minutes', type=float, default=30)
    words.add_argument('--yes-change-this-pc', action='store_true', help='.xlsx files belong to like_excel.py while it runs')
    given = words.parse_args()
    if not (os.environ.get('GITHUB_ACTIONS') or given.yes_change_this_pc):
        sys.exit('This test takes the .xlsx files of this PC for half an hour. Start it with --yes-change-this-pc if that is all right.')
    exe, csv, top = given.exe.resolve(), given.csv.resolve(), win.new_folder('nomangle long wait')
    register(True)
    try:
        for minutes in (0.05, given.minutes):
            if side_by_side({'%s waits for %g minutes' % (what, minutes): functools.partial(day, exe, csv, minutes, what)
                             for what in ('the file', 'the list', 'the question')}, top, 3, ''):
                return 1
        return 0
    finally:
        register(False)
        win.keep(top)


if __name__ == '__main__':
    sys.exit(main())
