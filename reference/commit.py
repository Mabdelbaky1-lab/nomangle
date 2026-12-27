#!/usr/bin/env python3
"""commit.py: puts the new CSV on the disk, and takes it back. The order of the steps is the rule. Whatever breaks off, and wherever:
- the CSV is the complete old file or the complete new one, never half of one;
- a complete copy of the old file exists before the new one gets its name;
- what another program wrote into the CSV is never lost, also when it came in the last moment.
Nothing is ever written into the CSV itself: always into a new file beside it, and then that one gets the name.

The steps on the disk are methods of Disk, so that a test can break off at every one of them (Rust: a trait)."""
import hashlib
import json
import os

STOPS = {
    'csv-changed': 'Another program changed the CSV after it was opened. It is not touched.',
    'csv-gone': 'The CSV is not there any more.',
    'no-backup': 'The backup could not be made, and without a backup nothing is written.',
    'cannot-write': 'The new file could not be written into the folder of the CSV. The CSV is not touched.',
    'csv-in-use': 'Another program has the CSV open. The CSV is not touched.',
    'csv-lost': 'The CSV could not be put back in its place. The complete old file is in the backup.',
    'check-after': 'The CSV does not hold what was written. The backup has the old file.',
    'not-read-again': 'The new CSV has its name, but it could not be read again just now.',
    'nothing-to-undo': 'There is nothing to undo.',
    'backup-changed': 'This version was changed or removed after it was kept. It is not brought back.',
}


class Stopped(Exception):
    def __init__(self, code):
        super().__init__(STOPS[code])
        self.code = code


def sha(data):
    return hashlib.sha256(data).hexdigest()


KEEP = 20                                                           # backups for one CSV, and always the very first one
NEW, OLD = '.nomangle.tmp', '.nomangle-old.tmp'                     # beside the CSV. OneDrive leaves files with .tmp at the end alone


class Disk:
    """Real files. An error is an OSError, on Windows only after some tries in 3 seconds, because a virus scanner often holds a new file
    for a moment"""

    def read(self, path):
        with open(path, 'rb') as f:
            return f.read()

    def new(self, path, data):
        """Writes a file that does not exist yet, down to the disk. Windows: CREATE_NEW, FlushFileBuffers"""
        with open(path, 'xb') as f:
            f.write(data)
            f.flush()
            os.fsync(f.fileno())

    def swap(self, temp, path, old):
        """temp gets the name path, and the file that had it is called old now. Windows: ReplaceFileW(path, temp, old, 0), because it
        keeps the rights, the streams and the date of birth of path"""
        os.link(path, old)
        os.replace(temp, path)

    def place(self, temp, path):
        """temp gets the name path, and never takes it away from another file. Windows: MoveFileExW without MOVEFILE_REPLACE_EXISTING"""
        os.link(temp, path)
        os.remove(temp)

    def over(self, temp, path):
        """Only for our own state.json: temp gets the name path, whatever was there. Windows: MoveFileExW with MOVEFILE_REPLACE_EXISTING"""
        os.replace(temp, path)

    def there(self, path):
        return os.path.exists(path)

    def remove(self, path):
        os.remove(path)


class Desk:
    """What NoMangle remembers about one CSV: the fingerprint that the CSV must have, and the backups, the oldest first. `about` is what the
    list of versions will show, for example the time and the number of changes. This part has no clock and only keeps it"""

    def __init__(self, disk, folder, csv, last):
        self.disk, self.folder, self.csv = disk, folder, csv
        self.state = {'last': last, 'next': None, 'backups': []}    # last: what we know to be there. next: what we are writing now

    @classmethod
    def open(cls, disk, folder, csv, data):
        """A person opens the CSV, and data is what stands there now. Backups from earlier days stay"""
        try:
            desk = cls.load(disk, folder, csv)
        except (OSError, ValueError, KeyError, TypeError):          # the first time, or the state is damaged
            desk = cls(disk, folder, csv, None)
        try:
            desk._save(last=sha(data), next=None)
        except OSError:
            raise Stopped('no-backup')                              # the folder for the backups cannot be written
        return desk

    @classmethod
    def load(cls, disk, folder, csv):
        """At every start, for every CSV that has a folder. After a break the CSV itself says how far we came. No state, or a damaged
        one: an error that is not Stopped (Rust: None)"""
        desk = cls(disk, folder, csv, None)
        desk.state = json.loads(disk.read(desk._at('state.json')))
        if desk.state['next']:
            try:
                desk._home()                                        # broken off in the middle of the swap
                now = sha(disk.read(csv))
            except OSError:
                raise Stopped('csv-in-use' if disk.there(csv) else 'csv-lost')
            if now == desk.state['next']:
                desk._done()
            elif now == desk.state['last']:
                try:
                    desk._save(next=None)
                except OSError:
                    pass                                            # next time
        desk._clear()                                               # neither of them: see put_back
        return desk

    def _at(self, name):
        return os.path.join(self.folder, name)

    def _fresh(self, path, data):
        """A new file, read again and compared. What a break left over under this name goes first"""
        if self.disk.there(path):
            self.disk.remove(path)
        self.disk.new(path, data)
        if self.disk.read(path) != data:
            raise OSError('it does not hold what was written')

    def _save(self, **news):
        """The state gets its name when it is complete, so it is never half"""
        self.state.update(news)
        self._fresh(self._at('state.json.tmp'), json.dumps(self.state).encode())
        self.disk.over(self._at('state.json.tmp'), self._at('state.json'))

    def _keep(self, data, about):
        """One more backup. It gets its name when it is complete, so a file called backup-... is never half, and none is ever written over"""
        number = max([int(b['file'][7:-4]) for b in self.state['backups']], default=0) + 1
        while self.disk.there(self._at('backup-%04d.csv' % number)):
            number += 1                                             # a break, or the state was lost: it stays, although nobody knows it
        name = 'backup-%04d.csv' % number
        self._fresh(self._at(name + '.tmp'), data)
        self.disk.place(self._at(name + '.tmp'), self._at(name))
        return {'file': name, 'sha256': sha(data), 'about': about}

    def _backup(self, number):
        """The bytes of a backup, only while they are what was kept: somebody may have opened it in Excel and saved it"""
        kept = self.state['backups'][number]
        data = self.disk.read(self._at(kept['file']))
        if sha(data) != kept['sha256']:
            raise OSError('it is not what was kept')
        return data

    def _home(self):
        """No file has the name of the CSV: a swap broke off in the middle. The file that had it gets it back, whatever it holds, with its
        rights and its date of birth. Only when that one is gone too our copy is written, and it gets the name when it is complete"""
        if self.disk.there(self.csv):
            return
        if self.disk.there(self.csv + OLD):
            self.disk.place(self.csv + OLD, self.csv)
            return
        self._fresh(self.csv + NEW, self._backup(-1))
        self.disk.place(self.csv + NEW, self.csv)

    def _clear(self):
        """The two files beside the CSV go. The old one holds what stood in the CSV in the last moment before the swap: when that is none of
        our backups, another program wrote it, and it becomes one"""
        try:
            if self.disk.there(self.csv + NEW):
                self.disk.remove(self.csv + NEW)
            if self.disk.there(self.csv + OLD):
                data = self.disk.read(self.csv + OLD)
                if sha(data) not in [b['sha256'] for b in self.state['backups']]:
                    self._save(backups=self.state['backups'] + [self._keep(data, None)])
                self.disk.remove(self.csv + OLD)
        except OSError:
            pass                                                    # load() does it next time

    def _done(self):
        """The CSV is right. The state gets to know it, and backups over KEEP go, but never the very first one"""
        self._clear()
        kept = self.state['backups']
        kept, away = kept[:1] + kept[1:][-KEEP:], kept[1:][:-KEEP]
        try:
            self._save(last=self.state['next'], next=None, backups=kept)
            for backup in away:                                     # only after the state has forgotten them
                self.disk.remove(self._at(backup['file']))
        except OSError:
            pass                                                    # the CSV is right all the same, and load() sees it by the fingerprint

    def write(self, new, about=None):
        """-> True when something was written, False when the CSV is the same already"""
        disk, csv = self.disk, self.csv
        try:                                                        # 1. is it still the file that we know?
            old = disk.read(csv)
        except OSError:                                             # the last try has written it, and it is still held
            raise Stopped('csv-gone' if not disk.there(csv) else 'not-read-again' if self.state['next'] == sha(new) else 'csv-in-use')
        if sha(old) == self.state['next']:                          # the last check-after was too careful: the CSV is right
            self._done()
        if sha(old) != self.state['last']:
            raise Stopped('csv-changed')
        if new == old:
            return False
        self._clear()
        if disk.there(csv + OLD):                                   # it must not be there, or nobody knows later which one it is
            raise Stopped('cannot-write')
        try:                                                        # 2. the backup, and then the state: "I am writing now"
            kept = self.state['backups']
            if kept and kept[-1]['sha256'] == sha(old) and self._same(-1, old):
                kept = kept[:-1] + [dict(kept[-1], about=about)]    # from the last try, which was stopped. One copy is enough
            else:
                kept = kept + [self._keep(old, about)]
            self._save(next=sha(new), backups=kept)
        except OSError:
            self.state['next'] = None
            raise Stopped('no-backup')
        try:                                                        # 3. the new file, beside the CSV
            self._fresh(csv + NEW, new)
        except OSError:
            self._clear()
            self._forget()
            raise Stopped('cannot-write')
        tried = False
        try:                                                        # 4. still nobody else? Then the swap, in one step
            if disk.read(csv) != old:
                self._clear()
                self._forget()
                raise Stopped('csv-changed')
            tried = True
            disk.swap(csv + NEW, csv, csv + OLD)
        except OSError:                                             # ReplaceFileW can fail half way: then the CSV is called OLD
            if self._back(new, tried):
                self._clear()
                raise Stopped('csv-in-use')
        try:                                                        # 5. what does the disk say?
            if disk.read(csv) != new:
                raise Stopped('check-after')
            if disk.there(csv + OLD) and disk.read(csv + OLD) != old:
                try:
                    self._return()                                  # another program wrote between step 4 and the swap
                except OSError:
                    raise Stopped('check-after')
                self._forget()
                raise Stopped('csv-changed')
        except OSError:                                             # nobody knows what stands there. Who writes the same once more gets to know it
            raise Stopped('not-read-again')
        self._away(csv + OLD)
        self._done()
        return True

    def _same(self, number, data):
        try:
            return self._backup(number) == data
        except OSError:
            return False

    def _back(self, new, tried):
        """After a swap that failed. -> True: the old CSV is there. False: the new one is there after all. tried: False when we could not even look before it"""
        try:
            self._home()
            if self.disk.read(self.csv) == new:
                return False
        except OSError:
            if not self.disk.there(self.csv):
                raise Stopped('csv-lost')
            if tried:
                return True                                         # it is there, and nobody knows which one: the next start looks
        self._forget()
        return True

    def _forget(self):
        """This writing is over, and the CSV is what it was. Else the next start would take it for one that broke off, and bring a CSV back that somebody
        has moved or deleted in the meantime"""
        try:
            self._save(next=None)
        except OSError:
            pass

    def _return(self):
        """The file of the other program gets its name back, and ours goes"""
        try:
            self.disk.swap(self.csv + OLD, self.csv, self.csv + NEW)
        except OSError:
            if self.disk.there(self.csv):
                raise                                               # ours is still there. _clear() makes a backup of the other one
            self._home()
        self._clear()

    def versions(self):
        """-> the numbers of the backups that undo can bring back, the newest first. Not those that are the same as the CSV"""
        kept = self.state['backups']
        return [n for n in reversed(range(len(kept))) if kept[n]['sha256'] != self.state['last']]

    def undo(self, which=None, about=None):
        """Brings back one of the versions, the newest one when nothing is said, and only while the CSV is what we know. The undone file is
        kept too, so undo a second time brings it back"""
        found = self.versions()
        if not found or which is not None and which not in found:
            raise Stopped('nothing-to-undo')
        try:
            old = self._backup(found[0] if which is None else which)
        except OSError:
            raise Stopped('backup-changed')
        return self.write(old, about)

    def put_back(self, about=None):
        """Only when the person asks for it, after check-after: the CSV holds neither the old nor the new file, and nobody knows why.
        What stands there is kept as one more backup, then the file from before comes back: the one that is `last`. When this is stopped too,
        `last` stays what it was, because who asks again means the same file"""
        last, old = self.state['last'], None
        for number, kept in enumerate(self.state['backups']):
            if kept['sha256'] == last:
                try:
                    old = self._backup(number)
                except OSError:
                    pass                                            # somebody has touched it. There can be a second one
        if old is None:
            raise Stopped('backup-changed')
        try:
            self.state.update(last=sha(self.disk.read(self.csv)), next=None)
        except OSError:
            raise Stopped('csv-in-use' if self.disk.there(self.csv) else 'csv-gone')
        try:
            return self.write(old, about)
        except Stopped:
            self.state['last'] = last
            raise

    def _away(self, path):
        try:
            if self.disk.there(path):
                self.disk.remove(path)
        except OSError:
            pass                                                    # load() takes it away next time


# ---------------------------------------------------------------- a disk for tests

class Cut(BaseException):
    """The power is gone, or somebody ended the program"""


class TestDisk(Disk):
    """Files in memory. Breaks at one step: before it, in the middle of it, after it, or with an error of the system. `late`: another
    program writes the CSV in the last moment, between our last look and the swap"""

    def __init__(self, files, at=None, how=None, late=False):
        self.files, self.at, self.how, self.late, self.steps = files, at, how, late, []

    def _do(self, name, path, work, half=None, lost=None):
        self.steps.append('%s %s' % (name, os.path.basename(path)))
        now = len(self.steps) == self.at
        if now and self.how == 'half' and half:
            half()
        if now and self.how in ('before', 'half'):
            raise Cut()
        if now and self.how == 'error':
            raise OSError()
        if now and self.how in ('lost', 'gone', 'vanished'):
            lost()
            raise Cut() if self.how == 'gone' else OSError()
        out = work()
        if now and self.how == 'other':                             # another program writes right behind us
            self.files[path] = b'other'
        if now and self.how == 'after':
            raise Cut()
        return out

    def there(self, path):
        return path in self.files

    def read(self, path):
        if path not in self.files:
            raise FileNotFoundError(path)
        return self._do('read', path, lambda: self.files[path])

    def new(self, path, data):
        def work(part=data):
            if path in self.files:
                raise FileExistsError(path)
            self.files[path] = part
        return self._do('new', path, work, lambda: work(data[:len(data) // 2]))

    def swap(self, temp, path, old):
        if self.late:
            self.files[path], self.late = b'other', False

        def work():
            if path not in self.files:
                raise FileNotFoundError(path)
            if old in self.files:
                raise FileExistsError(old)
            self.files[old] = self.files[path]
            self.files[path] = self.files.pop(temp)

        def lost():                                                 # the worst end of ReplaceFileW (error 1177): the file has got its
            data = self.files.pop(path)                             # second name, and nothing has the first one. 'gone': and then the
            if self.how != 'vanished':                              # power too. 'vanished': and somebody has cleaned up the .tmp files
                self.files[old] = data
        return self._do('swap', path, work, lost=lost)

    def place(self, temp, path):
        def work():
            if path in self.files:
                raise FileExistsError(path)
            self.files[path] = self.files.pop(temp)
        return self._do('place', path, work)

    def over(self, temp, path):
        def work():
            self.files[path] = self.files.pop(temp)
        return self._do('over', path, work)

    def remove(self, path):
        if path not in self.files:
            raise FileNotFoundError(path)
        return self._do('remove', path, lambda: self.files.pop(path))


BEFORE, AFTER = b'no,price\r\n1,2.50\r\n', b'no,price\r\n1,3.00\r\n'  # the CSV, and what the person makes of it
WAYS = 'before', 'half', 'after', 'error', 'lost', 'gone', 'vanished', 'other'


def word(data):
    return {BEFORE: 'old', AFTER: 'new', None: 'gone', b'other': 'something else'}.get(data, 'half')


def start(at=None, how=None, late=False):
    files = {'orders.csv': BEFORE}
    desk = Desk.open(TestDisk(files), 'desk', 'orders.csv', BEFORE)
    desk.disk = TestDisk(files, at, how, late)
    return files, desk


def attempt(work):
    try:
        return 'written' if work() else 'same'
    except Stopped as e:
        return e.code
    except Cut:
        return 'cut'
    except OSError:                                                 # load(): the state could not be read
        return 'no-state'


def possible(step, how):
    return (how != 'half' or step.startswith('new ')) and (how in WAYS[:4] or step == 'swap orders.csv')


def kept(files, data):
    """Is data in one of the backups that the state knows?"""
    return data in [files.get('desk/' + b['file']) for b in json.loads(files['desk/state.json'])['backups']]


STAYS = 'no-backup', 'cannot-write', 'csv-in-use', 'csv-changed'      # nothing was written, and that is all


def moved_away(files):
    """Nothing was written, and later somebody moves the CSV into another folder, or deletes it. What stands in its place after the next start?"""
    now = {path: data for path, data in files.items() if path != 'orders.csv'}
    attempt(lambda: Desk.load(TestDisk(now), 'desk', 'orders.csv'))
    return word(now.get('orders.csv'))


def next_start(files, other):
    """The next start breaks off too, at every step and in every way. The one after that finds a complete file"""
    at = 0
    while True:
        at += 1
        for how in WAYS[:4]:
            now = dict(files)
            disk = TestDisk(now, at, how)
            attempt(lambda: Desk.load(disk, 'desk', 'orders.csv'))
            if len(disk.steps) < at:
                return
            assert word(now.get('orders.csv')) != 'half', (at, how)
            desk = Desk.load(TestDisk(now), 'desk', 'orders.csv')
            assert word(now['orders.csv']) in ('old', 'new', 'something else'), (at, how)
            assert not other or now['orders.csv'] == b'other' or kept(now, b'other'), (at, how)
            assert not [name for name in now if '.nomangle' in name], (at, how)
            if now['orders.csv'] != b'other':
                desk.write(AFTER)
                assert word(now['orders.csv']) == 'new', (at, how)


def breaks():
    """-> the steps of one writing, and one case for every step and every way to break off there"""
    files, desk = start()
    desk.write(AFTER)
    steps, cases = desk.disk.steps, []
    for at, step in enumerate(steps, 1):
        for how in WAYS:
            if not possible(step, how):
                continue
            files, desk = start(at, how)
            end = attempt(lambda: desk.write(AFTER))
            case = {'step': at, 'at': step, 'break': how, 'end': end, 'csv': word(files.get('orders.csv'))}
            assert case['csv'] != 'half' and (case['csv'] != 'gone' or how == 'gone'), case
            if end not in ('written', 'cut') and how != 'other':    # the same window can try again at once
                again = dict(files)
                desk.disk = TestDisk(again)
                desk.write(AFTER)
                assert word(again['orders.csv']) == 'new' and not [f for f in again if f.endswith('.tmp')], case
                assert len(desk.state['backups']) == 1, case        # and that makes no second copy
            if end in STAYS:
                case['moved away, after the next start'] = moved_away(files)
                assert case['moved away, after the next start'] == 'gone', case
            next_start(files, how == 'other')
            desk = Desk.load(TestDisk(files), 'desk', 'orders.csv')
            case['csv after the next start'], case['backups after the next start'] = word(files['orders.csv']), len(desk.state['backups'])
            assert case['csv'] == case['csv after the next start'] or how == 'gone', case
            assert not [name for name in files if '.nomangle' in name], case
            if how == 'other':
                assert case['csv after the next start'] == 'something else' and end == 'check-after', case
                desk.put_back()
                assert word(files['orders.csv']) == 'old' and kept(files, b'other'), case
            assert word(files['orders.csv']) == 'old' or kept(files, BEFORE), case
            desk.write(AFTER)                                       # the same work once more, then undo, then undo of undo
            assert word(files['orders.csv']) == 'new', case
            desk.undo()
            assert word(files['orders.csv']) == 'old', case
            desk.undo()
            assert word(files['orders.csv']) == 'new', case
            cases.append(case)
    return steps, cases


def late():
    """The same, and another program writes in the last moment before the swap. What it wrote is never lost, and it never says 'written'"""
    files, desk = start(late=True)
    assert attempt(lambda: desk.write(AFTER)) == 'csv-changed' and files['orders.csv'] == b'other'
    steps, cases = desk.disk.steps, []
    for at, step in enumerate(steps, 1):
        for how in WAYS[:7]:
            if not possible(step, how):
                continue
            files, desk = start(at, how, late=True)
            end = attempt(lambda: desk.write(AFTER))
            case = {'step': at, 'at': step, 'break': how, 'end': end, 'csv': word(files.get('orders.csv'))}
            came = not desk.disk.late                               # the other program had its moment
            assert case['csv'] != 'half' and (not came or end != 'written'), case
            assert not came or how == 'vanished' or b'other' in (files.get('orders.csv'), files.get('orders.csv' + OLD), files.get('orders.csv' + NEW)) \
                or kept(files, b'other'), case
            if end in STAYS:
                case['moved away, after the next start'] = moved_away(files)
                assert case['moved away, after the next start'] == 'gone' or 'state.json' in step, case                    # the note itself could not be written
            if how != 'vanished':
                next_start(files, came)
                Desk.load(TestDisk(files), 'desk', 'orders.csv')
                case['csv after the next start'] = word(files['orders.csv'])
                assert not came or files['orders.csv'] == b'other' or kept(files, b'other'), case
            cases.append(case)
    return steps, cases


if __name__ == '__main__':
    for case in breaks()[1] + late()[1]:
        print(case)
