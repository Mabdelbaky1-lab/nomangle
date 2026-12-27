"""The moments in which a program loses something: two saves at once, a save during the writing, two programs on one CSV, the PC goes off.

    python tests/windows/bad_moments.py target/release/nomangle.exe

Excel is played by like_excel.py, which runs these rounds too, after its calm days. What must stand in the CSV afterwards is made here, byte for
byte, without the program under test. A PC that goes off is played by ending the program in the middle of a step, as hard as Windows can.
"""
import argparse
import collections
import contextlib
import copy
import ctypes
import functools
import gzip
import os
import pathlib
import re
import subprocess
import sys
import threading
import time
import zipfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import win                                                                          # noqa: E402
from like_excel import SHOWS, WRITE, Editor, NoMangle, edit, register, side_by_side, terminal                   # noqa: E402

TICK, ANSWER = 14, 30                                                               # the numbers of the buttons, see `id` in crates/flow/src/page.rs
AT_ONCE = 6                                                                         # so many rounds run side by side
SAVED = pathlib.Path(__file__).resolve().parents[2] / 'vectors' / 'real-excel'
SHORT, LONG = SAVED / '1-utf8-bom-comma-crlf.csv', SAVED / '5-utf8-20000-rows.csv.gz'
FIELD = re.compile(rb'"(?:[^"]|"")*"|[^,\r\n]*')
NAME = 'Example Shop LLC'


# ---------------------------------------------------------------- what must stand in the CSV

def with_these(csv, cells):
    """-> the CSV with other values in some fields, and every other byte as it was. cells: {'G2': 14, 'C3': 'text'}, as for `edit`"""
    for place, value in cells.items():
        start, end = field(csv, int(place[1:]), 'ABCDEFGHIJKL'.index(place[0]))
        csv = csv[:start] + (value.encode('utf-8') if isinstance(value, str) else b'%.2f' % value) + csv[end:]
    return csv


def field(csv, row, column):
    """-> where it begins and where it ends. row: as Excel counts"""
    at, here = 0, [1, 0]
    while True:
        start, end = FIELD.match(csv, at).span()
        if here == [row, column]:
            return start, end
        is_last = csv[end:end + 1] != b','
        here, at = ([here[0] + 1, 0], end + 2) if is_last else ([here[0], here[1] + 1], end + 1)


# ---------------------------------------------------------------- one person, one CSV

class Day:
    """A CSV in a folder of its own, the program, and Excel"""

    def __init__(self, exe, csv, folder, running, home=None, name='products.csv', order='rename'):
        folder.mkdir(parents=True, exist_ok=True)
        self.exe, self.before, self.running, self.order = exe, csv, running, order
        self.file, self.home, self.excel, self.nm = folder / name, home or folder / 'home', None, None
        self.file.write_bytes(csv)

    def start(self):
        before = self.nm.states() if self.nm else []                                # the log goes on where the last start has ended
        self.seen = collections.Counter(line['state'] for line in before)
        self.nm = NoMangle(self.exe, self.file, self.home)
        self.running.append(self.nm.program.stop)

    def open(self, path=None, slow=0.0):
        """Windows was asked for the workbook, and Excel has it"""
        self.excel = Editor(path or self.nm.workbook(), self.order)
        self.first = self.excel.path.read_bytes()
        self.excel.open(slow)
        self.running.append(self.excel.let_go)

    def save(self, **cells):
        """the workbook as Excel has opened it, with these values"""
        self.excel.save(edit(self.first, cells))

    def sees(self, state):
        """-> the next line of this kind in the log of the program, as soon as its window takes a click"""
        line = self.nm.next(state, self.seen[state])
        self.seen[state] = len(self.nm.states(state))
        return line

    def new(self, state):
        """-> the lines of this kind that nobody has looked at"""
        return self.nm.states(state)[self.seen[state]:]

    def sees_both(self):
        """the list of what stood in the workbook before, and of the second change. The one of the first change alone may come before it"""
        def is_there():
            return self.new('changes') and self.new('changes')[-1]['changed'] == ('2' if self.file.read_bytes() == self.before else '1')

        win.wait('the list of both changes, or of the one that is not written yet', 30, is_there)
        self.sees('changes')

    def press(self, number):
        win.press(self.nm.window(), number)

    def must_hold(self, **cells):
        assert self.file.read_bytes() == with_these(self.before, cells), 'the CSV is not what it must be: %s' % cells

    def beside(self):
        """what lies there besides the CSV"""
        return sorted(path.name for path in self.file.parent.iterdir() if path not in (self.file, self.home))

    def ends(self):
        """the program does it by itself, soon after Excel is closed"""
        code = self.nm.program.end(40)
        assert code == 0, 'the program ended with %d' % code
        assert not self.beside(), 'files stay behind next to the CSV: %s' % self.beside()
        assert not self.excel.disturbed, 'Excel was disturbed while saving: %s' % self.excel.disturbed[:5]

    def close(self):
        self.excel.close()
        self.ends()


# ---------------------------------------------------------------- saves that come too early

def may_go_off(window):
    """Windows asks every window before the PC goes off, and shows the names of those that do not answer. -> how long this one took"""
    began, answer = time.monotonic(), ctypes.c_size_t()
    there = win.user.SendMessageTimeoutW(window, 0x0011, 0, None, 2, 5000, ctypes.byref(answer))                # WM_QUERYENDSESSION
    assert there and answer.value == 1, 'the window keeps the PC from going off'
    return time.monotonic() - began


def while_it_reads(day):
    """Saves come in pairs, and the second one while the program reads or compares the first. The last one counts, and Excel gets no error"""
    day.start()
    day.open()
    one, slowest, lists = edit(day.first, {'G2': 14}), 0, []
    seconds = [edit(day.first, {'G2': price, 'C3': NAME}) for price in (15, 16)]    # taking turns: a workbook that is the same as before is no news
    for number, pause in enumerate([0, 3] + [number / 20 for number in range(7, 31)]):                 # it looks 0.4 s after the last news of a save
        day.excel.save(one)
        time.sleep(pause)
        slowest = max(slowest, may_go_off(day.nm.window()))
        day.excel.save(seconds[number % 2])
        win.wait('the second save is in the list', 30, lambda: day.new('changes') and day.new('changes')[-1]['changed'] == '2')
        lists.append(len(day.new('changes')))
        day.seen['changes'] += lists[-1]
    assert set(lists) == {1, 2}, 'the pauses were too short or too long to show anything: %s' % lists
    day.save(G2=17, C3='Example Shop 2')
    day.sees('changes')
    day.press(WRITE)
    day.sees('written')
    day.must_hold(G2=17, C3='Example Shop 2')
    day.close()
    return 'ok, %d pairs, the first save was compared in %d of them. "May the PC go off?" was answered after %.3f s or less' % (
        len(lists), lists.count(2), slowest)


def while_it_waits(day):
    """Another program has the CSV for a moment, so the writing has to wait, and the person saves meanwhile. What stood in the list is written"""
    day.start()
    day.open()
    day.save(G2=14)
    day.sees('changes')
    with in_use(day.file):
        day.press(WRITE)
        time.sleep(0.5)
        day.save(G2=14, C3=NAME)
        time.sleep(1)
        assert not day.nm.states('written'), 'written, although another program has the CSV'
        day.must_hold()
    day.sees('written')
    day.must_hold(G2=14)
    assert day.sees('changes')['changed'] == '1', 'the next list must compare with the CSV that stands there now'
    with in_use(day.file):                                                          # and now for too long
        day.press(WRITE)
        assert day.sees('stopped')['why'] == 'csv-in-use'
        day.must_hold(G2=14)
        assert not day.beside(), 'files stay behind next to the CSV: %s' % day.beside()
    day.press(WRITE)                                                                # "Try again"
    day.sees('written')
    day.must_hold(G2=14, C3=NAME)
    day.close()
    return 'ok, the CSV was in use for 1.5 s and for longer than the program waits'


@contextlib.contextmanager
def in_use(file):
    """Another program reads this file and lets nobody change it"""
    handle = win.kernel.CreateFileW(str(file), 0x80000000, 1, None, 3, 0x80, None)                              # GENERIC_READ, FILE_SHARE_READ
    assert handle not in (None, 2 ** 64 - 1, 2 ** 32 - 1), 'the test itself cannot open %s' % file.name
    try:
        yield
    finally:
        win.kernel.CloseHandle(handle)


def while_it_writes(day):
    """The person presses "Write" and saves in the same moment, now the one first and now the other"""
    day.start()
    day.open()
    day.save(C3='Example Shop 0')
    day.sees('changes')
    there, written = {}, 0
    for number in range(1, 17):
        workbook, pause = edit(day.first, {'C3': 'Example Shop %d' % number}), (number - 6) / 100
        if pause < 0:
            day.excel.save(workbook)
            time.sleep(-pause)
            day.press(WRITE)
        else:
            day.press(WRITE)
            time.sleep(pause)
            day.excel.save(workbook)
        assert day.sees('changes')['changed'] == '1'                                # the list of the new save. It comes after the writing
        if len(day.nm.states('written')) > written:                                 # else the click came when there was a newer list already
            there, written = {'C3': 'Example Shop %d' % (number - 1)}, written + 1
        day.must_hold(**there)
    assert written > 8, 'only %d of 16 clicks have written something' % written
    day.press(WRITE)
    win.wait('the last list is written', 30, lambda: len(day.nm.states('written')) > written)
    day.must_hold(C3='Example Shop 16')
    day.close()
    return 'ok, 16 saves within 0.1 s of the click, %d of the clicks counted' % written


def without_a_question(day):
    """With the box "Always write this file" ticked nobody presses a button any more. The last save stands in the CSV"""
    day.start()
    day.open()
    day.save(C3='Example Shop 0')
    day.sees('changes')
    day.press(TICK)
    day.press(WRITE)
    day.sees('written')
    for number in range(1, 31):
        day.save(C3='Example Shop %d' % number)
        time.sleep(number * 7 % 10 / 10)
    win.wait('the last save is written', 30, lambda: win.read(day.file) == with_these(day.before, {'C3': 'Example Shop 30'}))
    time.sleep(2)
    day.must_hold(C3='Example Shop 30')
    lists, written = len(day.nm.states('changes')), len(day.nm.states('written'))
    assert lists == written, '%d lists, but %d of them were written' % (lists, written)
    day.close()
    return 'ok, 30 saves, %d of them written by itself' % (written - 1)


# ---------------------------------------------------------------- several files, several programs

def with_one_name(exe, csv, folder, running):
    """Six CSV files with the same name, all opened in the same moment. Excel cannot open two workbooks with one name, so they get six"""
    days = [Day(exe, with_these(csv, {'C3': 'Example Shop %d' % number}), folder / str(number), running, folder / 'home') for number in range(6)]
    for day in days:
        day.start()
    first = days[0].nm
    paths = win.wait('six workbooks open', 60, lambda: len(first.opened()) == len(days) and first.opened())
    assert len({path.name.lower() for path in paths}) == len(days), 'two workbooks have one name: %s' % paths
    for path in paths:                                                              # whose it is, only the workbook itself can say
        texts = zipfile.ZipFile(path).read('xl/sharedStrings.xml').decode('utf-8')
        days[int(re.search('Example Shop ([0-9])', texts).group(1))].open(path)
    for number, day in enumerate(days):
        day.save(G2=20 + number)
    win.wait('six lists', 60, lambda: len(first.states('changes')) == len(days) and all_show_a_list(days))
    time.sleep(1)
    for day in days:
        day.must_hold()
        day.press(WRITE)
    win.wait('six files are written', 60, lambda: len(first.states('written')) == len(days))
    time.sleep(1)
    for number, day in enumerate(days):
        day.must_hold(G2=20 + number)
        day.excel.close()
    for day in days:
        day.ends()
    lines = collections.Counter(line['state'] for line in first.states())           # six programs write into one log
    assert lines == {'opened': 6, 'changes': 6, 'written': 6}, 'the log is torn: %s' % lines
    return 'ok, every change has found its own CSV'


def all_show_a_list(days):
    return all(day.nm.shows(SHOWS['changes']) for day in days)


def dropped_together(exe, csv, folder, running):
    """Three files dropped on the program at once: three windows. One of them is opened once more: that only shows its window"""
    home = folder / 'home'
    days = [Day(exe, csv, folder / str(number), running, home, 'list %d.csv' % number) for number in (1, 2, 3)]
    nm = NoMangle(exe, days[0].file, home, 'en', *[day.file for day in days[1:]])
    running.append(nm.program.stop)

    def windows():
        ours = [window for window in win.windows() if win.kind(window) == 'NoMangle']
        found = [[window for window in ours if day.file.name in win.text(window)] for day in days]
        return all(found) and [one[0] for one in found]

    paths = win.wait('three workbooks open', 60, lambda: len(nm.opened()) == 3 and {path.name: path for path in nm.opened()})
    for day, window in zip(days, win.wait('three windows', 30, windows)):
        day.nm = copy.copy(nm)
        day.nm.program = win.program_of(window)
        running.append(day.nm.program.stop)
        day.open(paths[day.file.name + '.xlsx'])
    assert days[0].nm.program.pid == nm.program.pid, 'the first file belongs to the program that was started'

    window = days[0].nm.window()
    win.user.PostMessageW(window, 0x0112, 0xF020, 0)                                # WM_SYSCOMMAND, SC_MINIMIZE
    win.wait('the window is small', 10, lambda: win.user.IsIconic(window))
    again = NoMangle(exe, str(days[0].file).upper(), home)
    running.append(again.program.stop)
    assert again.program.end(20) == 0
    win.wait('the window is back', 10, lambda: not win.user.IsIconic(window))
    assert not again.opened() and len(nm.states('opened')) == 3, 'the file was opened a second time'

    for number, day in enumerate(days):
        day.save(G2=20 + number)
    win.wait('three lists', 60, lambda: len(nm.states('changes')) == 3 and all_show_a_list(days))
    time.sleep(1)
    for number, day in enumerate(days):
        day.press(WRITE)
        win.wait('it is written', 30, lambda: len(nm.states('written')) == number + 1)
        day.must_hold(G2=20 + number)
        day.excel.close()
    for day in days:
        day.ends()
    return 'ok, three windows, and a fourth start brings the first one back'


def write_as_others(file, data):
    """as an editor does it: it empties the file and writes into it. When it is told that somebody has the file, it tries again"""
    for _ in range(500):
        with contextlib.suppress(PermissionError):
            return file.write_bytes(data)
        time.sleep(0.01)
    raise AssertionError('another program could not write the CSV for five seconds')


def another_program(day):
    """Somebody else has written the CSV while the list stood there. It is not written over, and the changes go into a second file"""
    day.start()
    day.open()
    day.save(G2=14)
    day.sees('changes')
    theirs = with_these(day.before, {'C3': NAME})
    write_as_others(day.file, theirs)
    day.press(WRITE)
    assert day.sees('stopped')['why'] == 'csv-changed'
    assert day.file.read_bytes() == theirs, 'what another program wrote is gone'
    assert not day.beside(), 'files stay behind next to the CSV: %s' % day.beside()
    day.press(ANSWER)                                                               # "Save my version as a second file"
    day.sees('written')
    second, = day.beside()
    assert day.file.with_name(second).read_bytes() == with_these(day.before, {'G2': 14}), 'the second file is not what it must be'
    assert day.file.read_bytes() == theirs, 'what another program wrote is gone'
    day.excel.close()
    assert day.nm.program.end(40) == 0
    return 'ok, the second file is called "%s"' % second


def in_the_same_moment(exe, csv, pauses, folder, running):
    """Another program writes the CSV while we write it. Whatever comes first: what the other one wrote is never lost, also after the next start"""
    ends = collections.Counter()
    for number, pause in enumerate(pauses):
        day = Day(exe, csv, folder / str(number), running)
        theirs = with_these(day.before, {'C3': 'Written by another program'})
        day.start()
        day.open()
        day.save(G2=14)
        day.sees('changes')
        if pause < 0:
            write_as_others(day.file, theirs)
            time.sleep(-pause)
            day.press(WRITE)
        else:
            day.press(WRITE)
            time.sleep(pause)
            write_as_others(day.file, theirs)
        end = win.wait('the program says how it ended', 30, lambda: day.nm.states('written') + day.nm.states('stopped'))[-1]
        ends[end.get('why', 'written')] += 1
        time.sleep(1)
        assert day.file.read_bytes() == theirs, 'what another program wrote is gone, and the log says %s' % end
        power_cut(day)
        day.start()
        starts_again(day)
        assert day.file.read_bytes() == theirs, 'the next start has taken away what another program wrote. Before that the log said %s' % end
        day.nm.program.stop()
    return 'ok, %s' % ', '.join('%d x %s' % (count, end) for end, count in ends.most_common())


def without_its_workbook(day):
    """The person closes Excel and deletes our workbook. A list stays and can be written. Without a list the program ends"""
    day.start()
    day.open()
    day.save(G2=14)
    day.sees('changes')
    day.excel.close()
    day.excel.path.unlink()
    time.sleep(5)
    assert day.nm.program.running(), 'the list has gone with the workbook'
    day.press(WRITE)
    day.sees('written')
    day.must_hold(G2=14)
    win.close(day.nm.window())
    day.ends()
    day.start()
    day.open()
    time.sleep(3)
    day.excel.close()
    day.excel.path.unlink()
    day.ends()
    day.must_hold(G2=14)
    return 'ok, with a list and without one'


def held_after_the_swap(exe, csv, folder, running):
    """The new CSV has its place, and in the same moment another program takes it and lets nobody read it for longer than the program waits. The file is
    right, so nobody may say that it is another one, and nothing may be taken back"""
    ends = collections.Counter()
    for number in range(6):
        day = Day(exe, csv, folder / str(number), running)
        day.start()
        day.open()
        day.save(G2=14)
        day.sees('changes')
        new, held = with_these(day.before, {'G2': 14}), []

        def hold():
            end = time.monotonic() + 10
            while not held and time.monotonic() < end:
                with contextlib.suppress(OSError):
                    if day.file.read_bytes() == new:                                # nobody else can open it from here on: no FILE_SHARE_...
                        handle = win.kernel.CreateFileW(str(day.file), 0x80000000, 0, None, 3, 0x80, None)
                        if handle not in (None, 2 ** 64 - 1, 2 ** 32 - 1):
                            held.append(handle)

        other = threading.Thread(target=hold)
        other.start()
        day.press(WRITE)
        other.join()
        assert held, 'the test has never got the file'
        try:
            end = win.wait('the program says how it ended', 30, lambda: day.nm.states('written') + day.nm.states('stopped'))[-1]
            ends[end.get('why', 'written')] += 1
            assert end.get('why', 'written') in ('written', 'not-read-again'), 'the CSV is right, and the program says %s' % end
            time.sleep(1)
        finally:
            win.kernel.CloseHandle(held[0])
        if end['state'] == 'stopped':
            day.sees('stopped')
            day.press(WRITE)                                                        # "Try again"
        day.sees('written')
        day.must_hold(G2=14)
        day.close()
    return 'ok, %s' % ', '.join('%d x %s' % (count, end) for end, count in ends.most_common())


def moved_after_a_failure(exe, csv, folder, running):
    """A writing did not work, she closes everything and moves the CSV into another folder. The next start, with another CSV, must not bring it back"""
    day = Day(exe, csv, folder / 'one', running, folder / 'home')
    day.start()
    day.open()
    day.save(G2=14)
    day.sees('changes')
    with in_use(day.file):
        day.press(WRITE)
        assert day.sees('stopped')['why'] == 'csv-in-use'
    day.excel.close()
    time.sleep(3)
    day.nm.refuse()
    assert day.nm.program.end(30) == 4, 'her price is not written, and the program must say so with its number'
    archive = folder / 'archive'
    archive.mkdir()
    day.file.rename(archive / day.file.name)
    other = Day(exe, csv, folder / 'two', running, day.home, 'other.csv')
    other.start()
    other.open(win.wait('the other workbook opens', 30, lambda: next((path for path in other.nm.opened() if path.name.startswith('other')), None)))
    time.sleep(3)
    assert not day.file.exists(), 'the CSV is back at its old place, with its old content'
    other.close()
    assert (archive / day.file.name).read_bytes() == csv
    return 'ok, it stays where she has put it'


def with_other_capitals(exe, csv, folder, running):
    """Two files whose names differ in one capital letter only, in a folder that knows the difference. Each start opens its own one"""
    place = folder / 'exact'
    place.mkdir(parents=True)
    told = subprocess.run(['fsutil', 'file', 'setCaseSensitiveInfo', str(place), 'enable'], capture_output=True)
    if told.returncode:
        return 'NOT TESTED: this Windows makes no such folder: %s' % (told.stdout + told.stderr).decode('utf-8', 'replace').strip()
    names = 'List.csv', 'list.csv'
    days = [Day(exe, with_these(csv, {'C3': 'Example Shop %d' % number}), place, running, folder / 'home', name) for number, name in enumerate(names)]
    for number, day in enumerate(days):
        day.start()
        day.seen = collections.Counter(line['state'] for line in day.nm.states())      # both write into one log
        path = day.nm.workbook()
        texts = zipfile.ZipFile(path).read('xl/sharedStrings.xml').decode('utf-8')
        assert 'Example Shop %d' % number in texts, '%s was asked for, and another file has opened' % day.file.name
        day.open(path)
        day.save(G2=20 + number)
        day.sees('changes')
        day.press(WRITE)
        day.sees('written')
        day.excel.close()
        assert day.nm.program.end(40) == 0
    for number, day in enumerate(days):
        day.must_hold(G2=20 + number)
    return 'ok, two files'


# ---------------------------------------------------------------- the PC goes off

def power_cut(day, excel_stays=False):
    """The program ends wherever it is, and Excel too: its owner file stays behind"""
    day.nm.program.stop()
    day.nm.program.end(10)
    if day.excel and not excel_stays:
        day.excel.close(crash=True)


def what_lies_there(day):
    """-> which CSV, and what of ours was not done yet"""
    old, new = day.before, with_these(day.before, {'G2': 14})
    now = day.file.read_bytes() if day.file.exists() else None
    assert now in (None, old, new), 'half a CSV: %d bytes, not %d or %d' % (len(now), len(old), len(new))
    half_done = day.beside() + [path.name for path in day.home.glob('*/*/*.tmp')]
    return ' + '.join([{None: 'no CSV', old: 'the old CSV', new: 'the new CSV'}[now]] + [name.replace(day.file.name, '*') for name in sorted(half_done)])


def starts_again(day):
    """-> True: it asks whether it shall go on with the workbook from before. False: it has opened the CSV anew"""
    win.wait('the next start opens the CSV, or it asks', 30, lambda: day.nm.shows(ANSWER + 1) or day.new('opened'))
    time.sleep(1)
    return day.nm.shows(ANSWER + 1)


def and_goes_on(day, is_saved, excel_stays):
    """The next start: the CSV is whole, nothing lies beside it, what the person had saved is there, and the work goes on"""
    old, new = day.before, with_these(day.before, {'G2': 14})
    day.start()
    if excel_stays:
        day.save(G2=14, C3=NAME)
        day.sees_both()
        now = day.file.read_bytes()
    else:
        asks, now = starts_again(day), day.file.read_bytes()
        assert asks == (is_saved and now == old), 'it asks: %s, although the save is %s' % (asks, 'not written' if now == old else 'written')
        if asks:
            day.press(ANSWER)                                                       # "Go on with it"
            assert day.sees('changes')['changed'] == '1', 'what was saved before the power cut is not in the list'
        day.open()
        day.save(G2=14, C3=NAME)
        day.sees('changes')
    assert now in (old, new) and not day.beside(), 'the next start has not repaired it: %s' % day.beside()
    day.press(WRITE)
    day.sees('written')
    day.must_hold(G2=14, C3=NAME)
    day.close()
    code, told = terminal(day.exe, day.home, 'undo', day.file)
    assert code == 0 and day.file.read_bytes() == now, 'undo: %d %s' % (code, told)


def power_cuts(exe, csv, order, moments, in_the_middle, folder, running):
    """moments: functions that play the day until the PC goes off. They say whether something was saved by then. in_the_middle: at least one of them
    must hit a writing that is half done, or this round has tried nothing"""
    found = collections.Counter()
    for number, moment in enumerate(moments):
        day, excel_stays = Day(exe, csv, folder / str(number), running, order=order), number % 4 == 3
        is_saved = moment(day)
        excel_stays = excel_stays and day.excel is not None
        power_cut(day, excel_stays)
        there = what_lies_there(day)
        found[there] += 1
        try:
            and_goes_on(day, is_saved, excel_stays)
        except AssertionError as reason:
            raise AssertionError('power cut %d, %s, %s: %s' % (number, there, 'Excel stays' if excel_stays else 'Excel ends too', reason)) from reason
    return as_table(found, in_the_middle)


def as_table(found, in_the_middle):
    """found: {what lay there: how often}"""
    table = '%d times:%s' % (sum(found.values()), ''.join('\n%5d x %s' % (count, there) for there, count in found.most_common()))
    assert not in_the_middle or any('+' in there for there in found), 'never in the middle of a writing, ' + table
    return 'ok, ' + table


def soon_after_the_start(seconds):
    def moment(day):
        day.start()
        time.sleep(seconds)
        return False
    return moment


def soon_after_a_save(seconds):
    def moment(day):
        day.start()
        day.open()
        day.save(G2=14)
        time.sleep(seconds)
        return True
    return moment


def soon_after_the_click(seconds):
    def moment(day):
        soon_after_a_save(0)(day)
        day.sees('changes')
        day.press(WRITE)
        time.sleep(seconds)
        return True
    return moment


def as_soon_as_there_is(name):
    """name: how a file of ours ends that is only there while the program writes"""
    def moment(day):
        soon_after_a_save(0)(day)
        day.sees('changes')
        notes, = day.home.glob('*/*/state.json')
        path = str(day.file) + name if name.startswith('.nomangle') else str(notes.with_name(name))
        day.press(WRITE)
        end = time.monotonic() + 5
        while not os.path.exists(path) and time.monotonic() < end:
            pass
        return True
    return moment


def excel_goes_on(exe, csv, order, folder, running):
    """Only our program ends, and the next start comes while Excel saves on a slow disk. For a moment nobody has the workbook, and then it is not even
    there. It must not count as closed, and no other one may take its place: the person goes on in it"""
    for number in range(6):
        day = Day(exe, csv, folder / str(number), running, order=order)
        soon_after_a_save(0)(day)
        day.sees('changes')
        power_cut(day, excel_stays=True)
        both, start = edit(day.first, {'G2': 14, 'C3': NAME}), threading.Timer(0.2 + number / 10, day.start)
        start.start()
        day.excel.save(both, slow=0.3)
        start.join()
        day.sees_both()
        assert not day.nm.opened() and len(day.nm.states('opened')) == 1, 'the CSV was opened anew'
        day.press(WRITE)
        day.sees('written')
        day.must_hold(G2=14, C3=NAME)
        day.close()
    return 'ok, 6 starts, from 0.2 to 0.7 s after the save has begun'


@contextlib.contextmanager
def scanner(folder):
    """Virus scanners, the search of Windows and cloud folders look at every file too: at once when it is new, and then again and again. They let
    everybody else do what he wants with it"""
    is_over, known = threading.Event(), set()

    def look(workbook):
        handle = win.kernel.CreateFileW(str(workbook), 0x80000000, 7, None, 3, 0, None)     # GENERIC_READ, FILE_SHARE_READ|WRITE|DELETE
        if handle in (None, 2 ** 64 - 1):
            return
        time.sleep(0.05 if workbook in known else 0.3)                              # shorter than the program waits, longer than it needs to look
        known.add(workbook)
        win.kernel.CloseHandle(handle)

    def scan():
        while not is_over.wait(0.01):
            for workbook in folder.glob('*.xlsx'):
                look(workbook)
            is_over.wait(0.4 if known else 0)

    thread = threading.Thread(target=scan)
    thread.start()
    try:
        yield
    finally:
        is_over.set()
        thread.join()


def with_a_scanner(exe, csv, folder, running):
    """Somebody looks at the workbook all the time. That is not Excel: it is opened all the same, and the program ends when Excel is closed"""
    for number in range(8):
        day = Day(exe, csv, folder / str(number), running)
        with scanner(day.home):
            day.start()
            day.open()
            day.save(G2=14)
            day.sees('changes')
            day.press(WRITE)
            day.sees('written')
            day.must_hold(G2=14)
            day.close()
    return 'ok, 8 days'


def only_for_a_moment(exe, csv, folder, running):
    """Somebody opens the file, has a look and closes Excel again. Its owner file comes a little later than Excel itself, and the program looks at the
    workbook just then. It must have noticed that somebody was there all the same, or it waits forever"""
    for number in range(4):
        day = Day(exe, csv, folder / str(number), running)
        day.start()
        day.open(slow=1.9 - number / 10)                                            # it looks every two seconds
        time.sleep(1)
        day.close()
        day.must_hold()
    return 'ok, 4 times'


def undo_ends_hard(day):
    """"nomangle undo FILE" writes too, and it has no window. It is ended in the middle again and again, and the next command repairs what it finds"""
    soon_after_the_click(0)(day)
    day.sees('written')
    day.close()
    old, new, found, began = day.before, day.file.read_bytes(), collections.Counter(), time.monotonic()
    code, told = terminal(day.exe, day.home, 'undo', day.file)
    whole = time.monotonic() - began
    assert code == 0 and day.file.read_bytes() == old, told
    for number in range(30):
        day.nm.program = win.start([day.exe, 'undo', day.file], {'NOMANGLE_HOME': day.home})
        time.sleep(whole * number / 25)
        power_cut(day, excel_stays=True)
        there = what_lies_there(day)
        found[there] += 1
        code, told = terminal(day.exe, day.home, 'undo', day.file, '--list')
        assert code == 0 and day.file.read_bytes() in (old, new) and not day.beside(), '%s, and then: %d %s' % (there, code, told)
    return as_table(found, True)


# ---------------------------------------------------------------- all of them

def rounds(exe):
    """-> {name: function(folder, running)}, as `side_by_side` takes them"""
    short, long = SHORT.read_bytes(), gzip.decompress(LONG.read_bytes())

    def one(play, csv=short):
        return lambda folder, running: play(Day(exe, csv, folder, running))

    def many(play, *given):
        return functools.partial(play, exe, *given)

    clicks = [soon_after_the_click(number / 250) for number in range(40)]
    names = ('state.json.tmp', 'backup-0001.csv.tmp', '.nomangle.tmp', '.nomangle-old.tmp')
    starts = [soon_after_the_start(seconds) for seconds in (0.05, 0.15, 0.3, 0.5, 0.8, 1.2)]
    saves = [soon_after_a_save(seconds) for seconds in (0, 0.42, 0.5, 0.6, 0.8, 1.1)]
    return {                                                                        # those that take longest come first
        'the PC goes off during the writing of a long file': many(power_cuts, long, 'rename', clicks[3::4], True),
        'another program writes a long file in the same moment': many(in_the_same_moment, long, [number / 100 for number in range(-1, 12, 2)]),
        'a save while the one before is read': one(while_it_reads, long),
        'the program starts again while Excel saves, 1': many(excel_goes_on, short, 'delete'),
        'the program starts again while Excel saves, 2': many(excel_goes_on, short, 'rename'),
        'the PC goes off while the program starts': many(power_cuts, short, 'rename', starts, False),
        'the PC goes off while the program compares': many(power_cuts, long, 'rename', saves, False),
        'the PC goes off during the writing, 1': many(power_cuts, short, 'delete', clicks[0::4], False),
        'the PC goes off during the writing, 2': many(power_cuts, short, 'rename', clicks[1::4], False),
        'the PC goes off during the writing, 3': many(power_cuts, short, 'replace', clicks[2::4], False),
        'the PC goes off between two steps': many(power_cuts, short, 'rename', [as_soon_as_there_is(name) for name in names], True),
        'the PC goes off between two steps of a long file': many(power_cuts, long, 'rename', [as_soon_as_there_is(name) for name in names], True),
        '"undo" in a terminal, ended in the middle': one(undo_ends_hard),
        'another program writes in the same moment': many(in_the_same_moment, short, [number / 100 for number in range(-2, 5)]),
        'another program has written the CSV': one(another_program),
        'a save while the writing waits for another program': one(while_it_waits),
        'a save in the moment of the click': one(while_it_writes),
        'saves without a question': one(without_a_question),
        'six files with one name in the same moment': many(with_one_name, short),
        'three files dropped at once': many(dropped_together, short),
        'the workbook is deleted': one(without_its_workbook),
        'another program takes the new CSV at once': many(held_after_the_swap, short),
        'the CSV is moved after a writing that failed': many(moved_after_a_failure, short),
        'two names that differ in a capital letter': many(with_other_capitals, short),
        'a virus scanner looks at the workbook': many(with_a_scanner, short),
        'Excel is open only for a moment': many(only_for_a_moment, short),
    }


def main():
    words = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    words.add_argument('exe', type=pathlib.Path)
    words.add_argument('--only', default='', help='only the rounds with these words in their names')
    words.add_argument('--yes-change-this-pc', action='store_true', help='.xlsx files belong to like_excel.py while it runs')
    given = words.parse_args()
    if not (os.environ.get('GITHUB_ACTIONS') or given.yes_change_this_pc):
        sys.exit('This test takes the .xlsx files of this PC for a few minutes. Start it with --yes-change-this-pc if that is all right.')
    top = win.new_folder('nomangle bad moments')
    register(True)
    try:
        return 1 if side_by_side(rounds(given.exe.resolve()), top, AT_ONCE, given.only) else 0
    finally:
        register(False)
        win.keep(top)


if __name__ == '__main__':
    sys.exit(main())
