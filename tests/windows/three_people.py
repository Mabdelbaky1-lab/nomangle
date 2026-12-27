"""Three people and their CSV files, with LibreOffice in the place of Excel, once in English and once in Arabic.

    python tests/windows/three_people.py target/release/nomangle.exe --pictures pictures

    ten prices       somebody gets a price list from a shop system and changes ten prices. The next day the old ones are wanted again. The copies
                     of the list are deleted, and the program is not wanted any more
    sorting          somebody sorts the list, writes three prices, takes one of them back and writes again
    others           another program writes the CSV while somebody works on it, twice. The second time she closes everything and comes back later

What must stand in the CSV files afterwards is made here, byte for byte, without the program under test. And there is a picture of the whole screen
for every step: what makes a person hesitate is often not inside one window, but where it stands, what it covers and who has the keyboard.
"""
import argparse
import collections
import ctypes
import functools
import os
import pathlib
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import win                                                                          # noqa: E402
from bad_moments import ANSWER, write_as_others                                     # noqa: E402
from first_start import entries                                                     # noqa: E402
from like_excel import LATER, OPEN, WRITE, NoMangle, terminal                        # noqa: E402
from whole_way import look, office, one_by_one, said                                # noqa: E402

UNDO, FORGET, VERSION = 15, 27, 200                                                 # our button and our link, and the first version that can come back
FILE_NAME = 1148                                                                    # the field for the name in the file dialog of Windows, `cmb13`
PRODUCTS, PRICE, STOCK = 240, 4, 5                                                  # so many rows, and the places of two columns
NAMES = {'en': ('Notebook, ruled', 'Pencil ""HB""', 'Folder', 'Glue stick'), 'ar': ('دفتر مسطر', 'قلم رصاص ""HB""', 'ملف أوراق', 'صمغ')}


# ---------------------------------------------------------------- the file of the shop

def price_list(language):
    """As a shop system gives it out: zeros in front, sizes that look like dates, long numbers, and nothing at the top that says UTF-8"""
    lines = ['sku;ean;name;size;price;stock;updated']
    for product in range(1, PRODUCTS + 1):
        lines.append('%05d;0628%09d;"%s";%d-%d;%.2f;%d;2026-12-%02d' % (
            product, product * 7, NAMES[language][product % 4], product % 9 + 1, product % 9 + 3, price(cheaper(product)), product * 37 % 50, product % 28 + 1))
    return ('\n'.join(lines) + '\n').encode('utf-8')


def cheaper(product):
    """-> how many cost less. No two products cost the same, so after sorting by price there is only one order"""
    return product * 89 % PRODUCTS


def price(place):
    return 3 + place / 4


def with_values(csv, column, values):
    """-> the CSV with other values for some products, and every other byte as it was. values: {product: text}"""
    lines = csv.split(b'\n')
    for product, value in values.items():
        fields = lines[product].split(b';')
        fields[column] = value.encode('ascii')
        lines[product] = b';'.join(fields)
    return b'\n'.join(lines)


# ---------------------------------------------------------------- one person

class Person:
    def __init__(self, name, book, exe, folder, language, pictures, running):
        folder.mkdir(parents=True)
        self.name, self.exe, self.language, self.pictures, self.running = name, exe, language, pictures, running
        self.home, self.file, self.before = folder / 'home', folder / (book + '.csv'), price_list(language)
        self.file.write_bytes(self.before)
        self.nm, self.seen = None, collections.Counter()

    def starts(self, file=None):
        """without a file: a double click on the program"""
        self.nm = NoMangle(self.exe, file, self.home, self.language)
        self.running.append(self.nm.program.stop)

    def works(self, *steps):
        """in the table, as soon as it is on the screen. A second Excel file for the same CSV has a number in its name"""
        office(['open', self.file.stem], *steps)

    def sees(self, step, number=None, behind_the_table=False):
        """number: something that our window has as soon as it is so far. -> what a screen reader finds in it"""
        win.wait('our window has %s' % number, 40, lambda: number is None or self.nm.shows(number))
        told, place = look(self.nm, self.picture(step)), win.wintypes.RECT()
        win.screen(self.picture(step) + '-screen.png')
        win.user.GetWindowRect(self.nm.window(), ctypes.byref(place))
        print('  %-9s our window: from %d, %d to %d, %d. The keyboard belongs to "%s"' % (
            step, place.left, place.top, place.right, place.bottom, win.text(win.user.GetForegroundWindow())))
        assert win.is_in_view(self.nm.window()) != behind_the_table, 'our window lies %s the table' % ('over' if behind_the_table else 'behind')
        return told

    def picture(self, step):
        """-> its path without the end"""
        return str(self.pictures / ('%s-%s-%s' % (self.name, step, self.language)))

    def chooses_the_file(self):
        """in the dialog of Windows: the whole path as its name, then "Open". The dialog does not listen in its first moment, so this is done again
        until it is gone"""
        def send(window, message, number=0, words=None):
            answer = ctypes.c_size_t()
            win.user.SendMessageTimeoutW(window, message, number, words, 2, 5000, ctypes.byref(answer))
            return answer.value

        def dialog():
            return next((window for window in win.windows(self.nm.program.pid) if win.control(window, FILE_NAME)), None)

        def is_gone():
            window = dialog()
            if window:
                field = send(win.control(window, FILE_NAME), 0x0407)                # CBEM_GETEDITCONTROL
                send(field, 0x000C, 0, ctypes.create_unicode_buffer(str(self.file)))                            # WM_SETTEXT
                win.user.PostMessageW(window, 0x0111, 1, 0)                         # WM_COMMAND, IDOK
            return not window

        win.wait('the file dialog of Windows', 20, dialog)
        time.sleep(1.5)
        win.screen(self.picture('dialog') + '-screen.png')
        win.wait('the file dialog has taken the file', 20, is_gone, 1)

    def hears(self, state):
        """-> the next line of this kind in the log of the program, as soon as its window takes a click"""
        line = self.nm.next(state, self.seen[state], 60)
        self.seen[state] = len(self.nm.states(state))
        return line

    def presses(self, number):
        win.press(self.nm.window(), number)

    def writes(self, changed):
        """`changed` values are in the list, and she writes them"""
        assert self.hears('changes')['changed'] == str(changed)
        self.presses(WRITE)
        self.hears('written')

    def must_hold(self, wanted, file=None):
        assert (file or self.file).read_bytes() == wanted, '%s is not what it must be' % (file or self.file).name

    def second_files(self):
        """what lies beside her CSV"""
        return sorted(path for path in self.file.parent.iterdir() if path not in (self.file, self.home))

    def ends(self, code=0):
        told = self.nm.program.end(60)
        assert told == code, 'the program ended with %d, not with %d' % (told, code)


def ten_prices(person):
    person.starts()
    person.sees('first', OPEN)
    person.presses(OPEN)
    person.chooses_the_file()
    person.works()
    person.sees('open', behind_the_table=True)
    prices = {product: '%.2f' % (20 + product / 10) for product in (4, 16, 29, 41, 57, 70, 98, 119, 179, 232)}
    person.works(*[['type', 'E%d' % (product + 1), text] for product, text in prices.items()], ['save'])
    assert person.hears('changes')['changed'] == '10'
    person.sees('list')
    person.must_hold(person.before)
    person.presses(WRITE)
    person.hears('written')
    person.sees('written')
    person.must_hold(with_values(person.before, PRICE, prices))
    person.works(['close'])
    person.ends()

    person.starts()                                                                 # the next day
    person.sees('home', UNDO)
    person.presses(UNDO)
    person.sees('undo', VERSION)
    person.presses(WRITE)                                                           # "Bring back"
    person.hears('undone')
    person.sees('undone')
    person.must_hold(person.before)
    for _ in 'back to the list', 'the end':
        win.close(person.nm.window())
        time.sleep(1)
    person.ends()

    def removes():
        return terminal(person.exe, person.home, 'remove', '--lang', person.language)

    code, told = removes()                                                          # the new prices stand in the Excel file still
    assert code == 2 and said('again.new', person.language) in told, '"remove" does not say how to go on: %s' % told
    person.starts(person.file)
    person.sees('again', ANSWER)
    person.presses(ANSWER + 1)                                                      # "Start again from the CSV"
    person.works(['close'])
    person.ends()
    ours, = (person.home / 'files').iterdir()
    assert (ours / 'workbooks').is_dir(), 'the old Excel file was not put away, so the next step tries nothing'
    person.starts()                                                                 # she does not want the copies any more
    person.sees('home-again', UNDO)
    person.presses(FORGET)
    win.wait('the question comes', 20, lambda: person.nm.shows(ANSWER) and not person.nm.shows(UNDO))
    time.sleep(1)
    person.sees('forget')
    person.presses(ANSWER)                                                          # "Delete the copies"
    win.wait('the first window is back, because there is no file any more', 20, lambda: person.nm.shows(OPEN) and not person.nm.shows(UNDO))
    assert not ours.exists(), 'still there: %s' % sorted(path.name for path in ours.rglob('*'))
    win.close(person.nm.window())
    person.ends()
    code, told = removes()
    assert code == 0 and not entries(), '"remove" has left something: %s' % told
    person.must_hold(person.before)


def sorting(person):
    person.starts(person.file)
    person.works(['sort', 'A2:G%d' % (PRODUCTS + 1), PRICE, True], ['save'])
    person.hears('nothing')
    person.sees('sorted')
    person.must_hold(person.before)
    at = {cheaper(product): product for product in range(1, PRODUCTS + 1)}          # which product stands where now
    new = {4: '21.00', 11: '22.00', 30: '23.00'}
    person.works(*[['type', 'E%d' % (place + 2), text] for place, text in new.items()], ['save'])
    assert person.hears('changes')['changed'] == '3'
    person.sees('three')
    person.presses(WRITE)
    person.hears('written')
    person.sees('written')
    person.must_hold(with_values(person.before, PRICE, {at[place]: text for place, text in new.items()}))

    del new[11]
    person.works(['type', 'E13', '%.2f' % price(11)], ['save'])
    assert person.hears('changes')['changed'] == '1'
    assert said('changed.restored', person.language) in person.sees('back'), 'the list does not say that the first value is back'
    person.presses(WRITE)
    person.hears('written')
    person.must_hold(with_values(person.before, PRICE, {at[place]: text for place, text in new.items()}))
    person.works(['close'])
    person.ends()
    assert not person.second_files()


def others(person):
    warning = said('wait.changed', person.language).split('}')[-1].strip()          # what stands behind the names

    def is_warned():
        try:
            return warning in win.reader(person.nm.program.pid)
        except AssertionError:                                                      # just now one window goes and the next one comes
            return False

    person.starts(person.file)
    person.works(['type', 'E8', '17.90'])                                           # and does not save yet
    theirs = with_values(person.before, STOCK, {20: '0', 21: '0'})
    write_as_others(person.file, theirs)
    win.wait('our window says what has happened', 10, is_warned)
    person.sees('warned')
    person.works(['save'])
    assert person.hears('stopped')['why'] == 'csv-changed'
    person.sees('conflict', ANSWER)
    person.presses(LATER)
    win.wait('she can go on in the table', 10, is_warned)
    person.works(['type', 'E9', '18.90'], ['save'])
    person.hears('stopped')
    person.presses(ANSWER)                                                          # "Save my version as a second file"
    person.hears('written')
    person.sees('second')
    mine = with_values(person.before, PRICE, {7: '17.90', 8: '18.90'})
    second, = person.second_files()
    person.must_hold(mine, second)
    person.works(['type', 'E10', '19.90'], ['save'])
    person.writes(1)
    person.must_hold(with_values(mine, PRICE, {9: '19.90'}), second)
    person.must_hold(theirs)
    person.works(['close'])
    person.ends()

    person.starts(person.file)                                                      # a new Excel file, for the other one belongs to the second CSV
    person.works(['type', 'E11', '20.90'], ['save'])
    person.hears('changes')
    theirs = with_values(theirs, STOCK, {22: '0'})
    write_as_others(person.file, theirs)
    person.presses(WRITE)
    assert person.hears('stopped')['why'] == 'csv-changed'
    person.presses(LATER)
    person.works(['close'])
    person.sees('closed', ANSWER)
    person.presses(LATER)
    person.ends(4)
    person.starts(person.file)
    person.sees('again', ANSWER)
    person.presses(ANSWER)                                                          # "Go on with it"
    person.hears('stopped')                                                         # the same question at once: her price from before stands there still
    person.works(['type', 'E11', '20.90'], ['save'])
    person.hears('stopped')                                                         # and once more after her save. An answer in between would not count
    person.presses(ANSWER)
    person.hears('written')
    person.sees('third')
    third, = set(person.second_files()) - {second}
    print('  her two files are called "%s" and "%s"' % (second.name, third.name))
    person.must_hold(with_values(with_values(theirs, STOCK, {22: '%d' % (22 * 37 % 50)}), PRICE, {10: '20.90'}), third)
    person.must_hold(theirs)
    person.works(['close'])
    person.ends()


PEOPLE = {'ten-prices': (ten_prices, {'en': 'price list', 'ar': 'قائمة الأسعار'}), 'sorting': (sorting, {'en': 'products', 'ar': 'المنتجات'}),
          'others': (others, {'en': 'stock', 'ar': 'المخزون'})}


def main():
    words = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    words.add_argument('exe', type=pathlib.Path)
    words.add_argument('--pictures', type=pathlib.Path, default=pathlib.Path('pictures'))
    words.add_argument('--only', default='', help='only the people with these words in their names, for example "sorting, ar"')
    given = words.parse_args()
    given.pictures.mkdir(parents=True, exist_ok=True)
    top = win.new_folder('nomangle people')

    def meet(name, language, running):
        play, books = PEOPLE[name]
        play(Person(name, books[language], given.exe.resolve(), top / language / name, language, given.pictures, running))

    rounds = {'%s, %s' % (name, language): functools.partial(meet, name, language) for language in ('en', 'ar') for name in PEOPLE}
    win.large_screen()
    try:
        return 1 if one_by_one({name: play for name, play in rounds.items() if given.only in name}, given.pictures) else 0
    finally:
        win.keep(top)


if __name__ == '__main__':
    sys.exit(main())
