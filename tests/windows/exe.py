"""Reads the finished .exe and says what is inside: size, libraries, manifest, name, sign. Stops the build when a promise is broken.

    python tests/windows/exe.py target/release/nomangle.exe --limit-mb 5

The page says "no network, no administrator rights, nothing hooked into other programs, no other files needed".
A program can only do these things with functions of Windows, and their names stand in the .exe. So a machine can look.
Runs on every system, standard library only.
"""
import argparse
import os
import struct
import sys

NETWORK = {'ws2_32', 'wsock32', 'mswsock', 'winhttp', 'wininet', 'urlmon', 'dnsapi', 'httpapi', 'webio', 'rasapi32', 'winrnr'}
OUTSIDE = ('vcruntime', 'msvcp', 'msvcr', 'concrt')     # not a part of Windows: the person would need a second download
INSIDE_OTHERS = {'SetWindowsHookExW', 'SetWindowsHookExA', 'CreateRemoteThread', 'CreateRemoteThreadEx', 'WriteProcessMemory',
                 'VirtualAllocEx', 'QueueUserAPC', 'NtCreateThreadEx', 'AdjustTokenPrivileges', 'CreateServiceW'}
MANIFEST = {'asInvoker': 'asks for no administrator rights',
            'Microsoft.Windows.Common-Controls': 'new look of the controls, task dialogs',
            'PerMonitorV2': 'sharp on every screen',
            'longPathAware': 'long paths'}


class Exe:
    def __init__(self, data):
        self.data = data
        if data[:2] != b'MZ':
            raise ValueError('not a Windows program')
        start = self.number('<I', 0x3C)
        if data[start:start + 4] != b'PE\0\0':
            raise ValueError('not a Windows program')
        self.machine, sections = self.number('<H', start + 4), self.number('<H', start + 6)
        head = start + 24
        self.wide = self.number('<H', head) == 0x20B
        self.subsystem, self.flags = self.number('<H', head + 68), self.number('<H', head + 70)
        self.tables = head + (112 if self.wide else 96)
        first = head + self.number('<H', start + 20)
        self.sections = [struct.unpack_from('<8sIIII', data, first + 40 * i) for i in range(sections)]

    def number(self, form, place):
        return struct.unpack_from(form, self.data, place)[0]

    def place(self, address):
        """from an address in memory to the place in the file"""
        for _, size, start, raw_size, raw in self.sections:
            if start <= address < start + max(size, raw_size):
                return raw + address - start
        raise ValueError('address %x is in no section' % address)

    def word(self, address):
        start = self.place(address)
        return self.data[start:self.data.index(b'\0', start)].decode('ascii', 'replace')

    def libraries(self):
        """name of the library -> names of the functions, from the normal and from the late list"""
        found = {}
        for table, size, name_at, list_at in ((1, 20, 12, 0), (13, 32, 4, 16)):
            address = self.number('<I', self.tables + 8 * table)
            while address:
                entry = self.data[self.place(address):][:size]
                if not any(entry):
                    break
                name, functions = (struct.unpack_from('<I', entry, at)[0] for at in (name_at, list_at))
                functions = functions or struct.unpack_from('<I', entry, 16)[0]
                found.setdefault(self.word(name), []).extend(self.functions(functions))
                address += size
        return found

    def search_flag(self):
        """0x800 when Windows may look for the libraries of this program only in its own folder, not next to the .exe"""
        address = self.number('<I', self.tables + 8 * 10)
        return self.number('<H', self.place(address) + (78 if self.wide else 54)) if address else 0

    def resources(self):
        """what the .exe carries: 14 is an icon, 16 the version information, 24 the manifest"""
        address = self.number('<I', self.tables + 8 * 2)
        if not address:
            return set()
        start = self.place(address)
        named, numbered = self.number('<H', start + 12), self.number('<H', start + 14)
        return {self.number('<I', start + 16 + 8 * (named + n)) for n in range(numbered)}

    def said(self, key):
        """a line of the version information. FileDescription stands in the Task Manager and, without a better name, under "Open with" too"""
        start = self.data.find((key + '\0').encode('utf-16-le'))
        if start < 0:
            return ''
        start += 2 * len(key) + 2
        while self.data[start:start + 2] == b'\0\0':
            start += 2
        end = start
        while self.data[end:end + 2] not in (b'\0\0', b''):
            end += 2
        return self.data[start:end].decode('utf-16-le', 'replace')

    def functions(self, address):
        form, step, top = ('<Q', 8, 1 << 63) if self.wide else ('<I', 4, 1 << 31)
        while True:
            value = self.number(form, self.place(address))
            if not value:
                return
            yield 'number %d' % (value & 0xFFFF) if value & top else self.word(value + 2)
            address += step


def main():
    words = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    words.add_argument('exe')
    words.add_argument('--limit-mb', type=float, default=5)
    words.add_argument('--name', default='NoMangle')
    words.add_argument('--no-manifest', action='store_true', help='for programs without a window')
    given = words.parse_args()
    with open(given.exe, 'rb') as file:
        exe = Exe(file.read())
    size, libraries, broken = len(exe.data), exe.libraries(), []

    def rule(good, promise, detail=''):
        if not good:
            broken.append(promise)
        rows.append('| %s | %s | %s |' % (promise, 'yes' if good else '**NO**', detail))

    rows = ['### %s' % os.path.basename(given.exe), '', '| Promise | Kept | What the file says |', '|---|---|---|']
    names = {library.lower().rsplit('.', 1)[0]: library for library in libraries}
    used = {function for functions in libraries.values() for function in functions}
    net = sorted(names[n] for n in names if n in NETWORK)
    more = sorted(names[n] for n in names if n.startswith(OUTSIDE))
    other = sorted(used & INSIDE_OTHERS)
    rule(size <= given.limit_mb * 1e6, 'small', '%.2f MB, the limit is %g MB' % (size / 1e6, given.limit_mb))
    rule(not net, 'no network', ', '.join(net) or 'no network library in the list')
    rule(not more, 'nothing else to install', ', '.join(more) or 'only libraries that belong to Windows')
    rule(not other, 'nothing inside other programs, no higher rights', ', '.join(other) or 'none of the functions for that')
    rule(exe.flags & 0x160 == 0x160, 'the usual protections', 'ASLR, high entropy, DEP: flags %04x' % exe.flags)
    rule(exe.search_flag() == 0x800, 'takes no library from the folder of the download', 'search flag %04x' % exe.search_flag())
    if not given.no_manifest:
        rule(exe.subsystem == 2, 'no black window', 'subsystem %d' % exe.subsystem)
        rule(exe.said('FileDescription') == given.name, 'Windows shows its name', 'FileDescription: ' + (exe.said('FileDescription') or 'nothing'))
        rule(14 in exe.resources(), 'has its own sign', 'kinds of resources: ' + ', '.join(map(str, sorted(exe.resources()))))
        for word, meaning in MANIFEST.items():
            rule(word.encode() in exe.data, meaning, 'manifest: ' + word)
    rows += ['', '<details><summary>All %d libraries and %d functions</summary>' % (len(libraries), len(used)), '']
    rows += ['- `%s`: %s' % (library, ', '.join(sorted(set(libraries[library])))) for library in sorted(libraries, key=str.lower)]
    text = '\n'.join(rows + ['', '</details>', ''])
    print(text)
    if os.environ.get('GITHUB_STEP_SUMMARY'):
        with open(os.environ['GITHUB_STEP_SUMMARY'], 'a', encoding='utf-8') as page:
            page.write(text + '\n')
    sys.exit('not kept: ' + ', '.join(broken) if broken else 0)


if __name__ == '__main__':
    main()
