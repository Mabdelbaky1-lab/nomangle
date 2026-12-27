"""The whole way with a real program for tables: LibreOffice stands in for Excel, because Excel is not on GitHub's machines.

    python tests/windows/whole_way.py target/release/nomangle.exe --pictures pictures

A person opens a CSV, changes three cells, adds a row, saves, looks at the list and writes. Then she types a date into a price, takes that
back, takes back a price that is written already, writes again, closes, and brings the version before back. Once in English and once in Arabic.
What stands in the CSV afterwards is compared byte for byte with what must stand there.

At the end it takes the first picture of both READMEs, main-en.png and main-ar.png: the sample, two new values, and our window in front of the table.
"""
import argparse
import csv as csv_files
import functools
import json
import os
import pathlib
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import win                                                                          # noqa: E402
from bad_moments import ANSWER                                                      # noqa: E402
from first_start import BEFORE, entries                                             # noqa: E402
from like_excel import DECIDE, LATER, WRITE, NoMangle, terminal                      # noqa: E402

HERE = pathlib.Path(__file__).resolve().parent
PROGRAM = pathlib.Path(os.environ.get('ProgramFiles', r'C:\Program Files')) / 'LibreOffice' / 'program'

QUIET = """<?xml version="1.0" encoding="UTF-8"?>
<oor:items xmlns:oor="http://openoffice.org/2001/registry" xmlns:xs="http://www.w3.org/2001/XMLSchema">
<item oor:path="/org.openoffice.Setup/Product"><prop oor:name="WhatsNew" oor:op="fuse"><value>false</value></prop></item>
<item oor:path="/org.openoffice.Office.Common/Misc"><prop oor:name="ShowTipOfTheDay" oor:op="fuse"><value>false</value></prop></item>
</oor:items>
"""


def start_office():
    """With an open door for office.py. A new LibreOffice greets with a window that blocks everything behind it, so that is switched
    off first, but only where nobody has worked with LibreOffice yet"""
    settings = pathlib.Path(os.environ['APPDATA']) / 'LibreOffice' / '4' / 'user' / 'registrymodifications.xcu'
    if not settings.exists():
        settings.parent.mkdir(parents=True, exist_ok=True)
        settings.write_text(QUIET, 'utf-8')
    return win.start([PROGRAM / 'soffice.exe', '--accept=socket,host=127.0.0.1,port=2002;urp;', '--norestore', '--nologo', '--nodefault'])


def stop_office():
    """without a question, also when a table is not saved. Its own way to end would ask, and nobody would answer"""
    for name in ('soffice.bin', 'soffice.exe'):
        subprocess.run(['taskkill', '/f', '/t', '/im', name], capture_output=True)
    win.wait('LibreOffice is gone', 30, lambda: b'soffice' not in subprocess.run(['tasklist'], capture_output=True).stdout)


def office(*steps):
    """-> the answer of each step. The python.exe of LibreOffice starts a second one, and when LibreOffice is silent, because it waits for an answer in a
    window for example, both must go. They write into files: a pipe would stay open as long as one of them lives, and we would wait for ever"""
    page, told, wrong = (pathlib.Path(tempfile.gettempdir()) / ('nomangle-steps.' + end) for end in ('json', 'out', 'err'))
    page.write_text(json.dumps(steps), 'utf-8')
    around = {k: v for k, v in os.environ.items() if not k.upper().startswith('PYTHON')}
    with open(str(told), 'wb') as out, open(str(wrong), 'wb') as err:
        helper = subprocess.Popen([str(PROGRAM / 'python.exe'), str(HERE / 'office.py'), str(page)], env=around, stdout=out, stderr=err)
        try:
            code = helper.wait(200)
        except subprocess.TimeoutExpired:
            subprocess.run(['taskkill', '/f', '/t', '/pid', str(helper.pid)], capture_output=True)
            raise AssertionError('LibreOffice does not answer. Asked: %s. Done: %s' % (steps, told.read_text('utf-8', 'replace').split('\n'))) from None
    assert code == 0, 'LibreOffice, %s: %s' % (steps, wrong.read_text('utf-8', 'replace')[-600:])
    return [json.loads(line) for line in told.read_text('utf-8').splitlines() if line.startswith('[')]


def one_by_one(rounds, pictures):
    """rounds: {name: function(running)}. LibreOffice is one program for all of them, so they do not run side by side. running: what must be
    stopped when something goes wrong. -> how many went wrong"""
    bad, table = 0, start_office()
    try:
        for name, play in rounds.items():
            running = []
            if not table.running():
                table = start_office()
            try:
                play(running)
                print('%s: ok' % name)
            except (AssertionError, OSError, subprocess.TimeoutExpired) as reason:
                bad += 1
                print('%s: WRONG: %s' % (name, reason))
                win.screen(str(pictures / ('wrong-%s.png' % name)))
                stop_office()                                                       # the next one gets a new one, without this table
            finally:
                for stop in running:
                    stop()
    finally:
        try:
            if table.running():
                office(['quit'])
                table.end(30)
        except (AssertionError, subprocess.TimeoutExpired):
            stop_office()
    if entries():
        bad += 1
        print('WRONG: the program wrote into the registry although nobody asked for the entry in the right-click menu: %s' % entries())
    return bad


def look(nm, picture):
    """a picture of our window, and what a screen reader finds in it. picture: the path without its end"""
    time.sleep(0.5)
    win.picture(nm.window(), '%s.png' % picture)
    told = win.reader(nm.program.pid)
    pathlib.Path('%s.txt' % picture).write_text(told, 'utf-8')
    return told


def said(key, language):
    """what the program says, as it stands in texts.csv"""
    with open(HERE.parents[1] / 'texts.csv', encoding='utf-8-sig', newline='') as file:
        return next(line for line in csv_files.DictReader(file) if line['key'] == key)[{'en': 'english', 'ar': 'arabic'}[language]]


def way(exe, csv, folder, language, pictures, running):
    folder.mkdir(parents=True)
    file, before = folder / csv.name, csv.read_bytes()
    file.write_bytes(before)

    def see(name):
        return look(nm, pictures / ('way-%s-%s' % (name, language)))

    code, told = terminal(exe, folder / 'home', 'check', file, '--lang', language)
    assert code == 0 and file.read_bytes() == before and not (folder / 'home').exists(), 'check must only read'
    print(told)

    nm = NoMangle(exe, file, folder / 'home', language)
    running.append(nm.program.stop)
    office(['open', csv.stem])
    see('waiting')

    office(['open', csv.stem], ['type', 'J2', 'plain'], ['save'])                   # one word typed again: nothing changed
    nm.next('nothing', 0, 60)
    assert file.read_bytes() == before, 'the CSV changed without a change'

    steps = office(['open', csv.stem], ['type', 'G2', '14'], ['type', 'C3', 'Example Shop LLC'], ['type', 'E4', '1-3'],
                   ['type', 'A16', '900001'], ['type', 'C16', 'Example Shop New'], ['type', 'D16', '0501234567'])
    print('typed:', steps)
    front = win.user.GetForegroundWindow()
    office(['open', csv.stem], ['save'])
    told = nm.next('changes', 0, 60)
    assert (told['changed'], told['added'], told['removed'], told['unclear']) == ('3', '1', '0', '0'), told
    assert win.user.GetForegroundWindow() == front, 'our window took the keyboard away from the table'
    seen = see('changed')
    for word in ('14.00', 'Example Shop LLC', '1-3', '0501234567'):
        assert word in seen, 'a screen reader cannot find %s in the list' % word
    assert file.read_bytes() == before, 'the CSV changed before the person said yes'
    win.press(nm.window(), WRITE)
    nm.next('written', 0)
    see('written')
    wanted = before.replace(b',13.50,910', b',14.00,910').replace(b',Example Shop Ltd,', b',Example Shop LLC,').replace(b',MARCH1,', b',1-3,') \
        + b'900001,,Example Shop New,"0501234567",,,,,,,,\r\n'
    assert file.read_bytes() == wanted, 'the CSV is not what it must be:\n%s' % file.read_text('utf-8-sig')

    office(['open', csv.stem], ['type', 'G3', '2026-12-24'], ['save'])              # a date in a column of prices
    told = nm.next('changes', 1, 60)
    assert told['unclear'] == '1', 'the date in the price was not noticed'
    assert (told['changed'], told['added']) == ('0', '0'), 'what is written already is no change any more: %s' % told
    see('unclear')
    assert not nm.shows(WRITE), 'nothing is clear, and still there is a button that writes'
    win.press(nm.window(), DECIDE)                                                  # "Answer 1 question"
    win.wait('the question comes', 10, lambda: nm.shows(ANSWER))
    see('question')
    win.press(nm.window(), LATER)                                                   # "Cancel", and the list is back
    win.wait('the list is back', 10, lambda: nm.shows(DECIDE))
    win.press(nm.window(), LATER)                                                   # "Not now"
    time.sleep(2)
    assert file.read_bytes() == wanted, 'a doubtful value was written, or a change that was written before is gone'
    office(['open', csv.stem], ['undo'], ['save'])                                  # the person sees it and takes it back
    nm.next('nothing', 1, 60)

    office(['open', csv.stem], ['type', 'G2', '13.5'], ['save'])                    # the price from the beginning, although 14.00 is written already
    told = nm.next('changes', 2, 60)
    assert (told['changed'], told['added'], told['unclear']) == ('1', '0', '0'), 'what she has taken back is not in the list: %s' % told
    assert said('changed.restored', language) in see('back'), 'the list does not say that the first value is back'
    win.press(nm.window(), WRITE)
    nm.next('written', 1)
    assert file.read_bytes() == wanted.replace(b',14.00,910', b',13.50,910'), 'the price that she has taken back is still in the CSV'

    office(['open', csv.stem], ['close'])
    code = nm.program.end(60)
    assert code == 0, 'the program ended with %d' % code
    code, told = terminal(exe, folder / 'home', 'undo', file, '--lang', language)
    assert code == 0 and file.read_bytes() == wanted, 'undo did not bring back the file from before the last writing'
    print(told)
    left = [p.name for p in folder.iterdir() if p.name not in (file.name, 'home')]
    assert not left, 'files stay behind next to the CSV: %s' % left


def new_row(exe, folder, running):
    """A product is added between two others and written. Then she sorts by price, changes one and writes again: the new product must still stand where she
    has put it. And after sorting alone there is nothing to write and nothing to report"""
    folder.mkdir(parents=True)
    file = folder / 'five products.csv'
    lines = ['code,name,price'] + ['01%02d,Product %d,%d0.00' % (number, number, number) for number in range(1, 6)]
    file.write_bytes(('\r\n'.join(lines) + '\r\n').encode())
    nm = NoMangle(exe, file, folder / 'home', 'en')
    running.append(nm.program.stop)
    office(['open', file.stem], ['insert-row', 4], ['type', 'A4', '0199'], ['type', 'B4', 'Product 99'], ['type', 'C4', '25'], ['save'])
    told = nm.next('changes', 0, 60)
    assert (told['changed'], told['added'], told['unclear']) == ('0', '1', '0'), told
    win.press(nm.window(), WRITE)
    nm.next('written', 0)
    lines.insert(3, '0199,Product 99,25.00')
    assert file.read_bytes() == ('\r\n'.join(lines) + '\r\n').encode(), 'the new row is not where it must be:\n%s' % file.read_text()

    office(['open', file.stem], ['sort', 'A2:C7', 2, False], ['save'])              # the most expensive one stands on top now
    nm.next('nothing', 0, 60)
    assert not nm.states('stopped'), 'sorting alone has stopped it: %s' % nm.states('stopped')
    office(['open', file.stem], ['type', 'C2', '55'], ['save'])
    told = nm.next('changes', 1, 60)
    assert (told['changed'], told['added'], told['removed'], told['unclear']) == ('1', '0', '0', '0'), told
    win.press(nm.window(), WRITE)
    nm.next('written', 1)
    lines[6] = '0105,Product 5,55.00'
    assert file.read_bytes() == ('\r\n'.join(lines) + '\r\n').encode(), 'a row has changed its place:\n%s' % file.read_text()
    office(['open', file.stem], ['close'])
    code = nm.program.end(60)
    assert code == 0, 'the program ended with %d' % code


def front_page(exe, folder, language, pictures, running):
    """Somebody has typed two new values into the sample and saved, and our window comes. Then she writes them"""
    folder.mkdir(parents=True)
    file, before = folder / 'sample-products.csv', BEFORE[language].read_bytes()
    file.write_bytes(before)
    nm = NoMangle(exe, file, folder / 'home', language)
    running.append(nm.program.stop)
    office(['open', file.stem], ['type', 'F9', '24'], ['type', 'E5', '14'], ['save'])
    assert nm.next('changes', 0, 60)['changed'] == '2', 'the list does not hold her two values'
    assert win.is_in_view(nm.window()), 'our window lies behind the table'
    win.screen(str(pictures / ('main-%s.png' % language)), with_the_taskbar=False)
    win.press(nm.window(), WRITE)
    nm.next('written', 0)
    office(['open', file.stem], ['close'])
    code = nm.program.end(60)
    assert code == 0, 'the program ended with %d' % code
    wanted = before.replace(b'1041","13.50"', b'1041","14.00"').replace(b'1089","6.00","0"', b'1089","6.00","24"')
    assert file.read_bytes() == wanted, 'the CSV is not what it must be'


def main():
    words = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    words.add_argument('exe', type=pathlib.Path)
    words.add_argument('--csv', type=pathlib.Path, default=pathlib.Path('vectors/real-excel/1-utf8-bom-comma-crlf.csv'))
    words.add_argument('--pictures', type=pathlib.Path, default=pathlib.Path('pictures'))
    given = words.parse_args()
    given.pictures.mkdir(parents=True, exist_ok=True)
    top = win.new_folder('nomangle way')
    place = top / 'قائمة الأسعار'
    win.large_screen()
    exe, both = given.exe.resolve(), ('en', 'ar')
    ways = {'the whole way, %s' % language: functools.partial(way, exe, given.csv.resolve(), place / language, language, given.pictures)
            for language in both}
    ways['a row that was added in the middle'] = functools.partial(new_row, exe, place / 'new row')
    fronts = {'the picture of the front page, %s' % language: functools.partial(front_page, exe, top / language, language, given.pictures)
              for language in both}
    try:
        bad = one_by_one(ways, given.pictures)
        win.larger_letters(200)                                                     # a page shows the picture smaller than it is
        return 1 if bad + one_by_one(fronts, given.pictures) else 0
    finally:
        win.larger_letters(100)
        win.keep(top)


if __name__ == '__main__':
    sys.exit(main())
