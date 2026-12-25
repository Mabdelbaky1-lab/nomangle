"""Works in LibreOffice for whole_way.py. Runs with LibreOffice's own Python, which knows its interface:

    "C:\\Program Files\\LibreOffice\\program\\python.exe" office.py steps.json

steps.json: [["open", "part of the name"], ["type", "G2", "14"], ["save"], ["close"]]. Prints one line of JSON for each step.
"type" goes through the same command as the keyboard, so LibreOffice decides itself what a typed 0501234567 or 1-3 becomes.
"""
import json
import sys
import time

import uno
from com.sun.star.beans import PropertyValue
from com.sun.star.table import TableSortField

PORT = 2002


def keep_trying(seconds, look):
    end = time.monotonic() + seconds
    while True:
        try:
            answer = look()
            if answer:
                return answer
        except Exception as reason:                                                 # not there yet
            answer = reason
        if time.monotonic() > end:
            raise SystemExit('waited %d seconds in vain: %r' % (seconds, answer))
        time.sleep(0.3)


def setting(name, value):
    one = PropertyValue()
    one.Name, one.Value = name, value
    return one


class Office:
    def __init__(self):
        here = uno.getComponentContext()
        door = here.ServiceManager.createInstanceWithContext('com.sun.star.bridge.UnoUrlResolver', here)
        there = keep_trying(120, lambda: door.resolve('uno:socket,host=127.0.0.1,port=%d;urp;StarOffice.ComponentContext' % PORT))
        make = there.ServiceManager.createInstanceWithContext
        self.desktop, self.hand = make('com.sun.star.frame.Desktop', there), make('com.sun.star.frame.DispatchHelper', there)
        self.book = None

    def books(self):
        each = self.desktop.Components.createEnumeration()
        while each.hasMoreElements():
            one = each.nextElement()
            if hasattr(one, 'Sheets'):
                yield one

    def sheet(self):
        return self.book.Sheets.getByIndex(0)

    def do(self, command, **settings):
        self.hand.executeDispatch(self.book.CurrentController.Frame, '.uno:' + command, '', 0,
                                  tuple(setting(name, value) for name, value in settings.items()))

    # ---- the steps

    def open(self, name):
        """waits until the workbook is on the screen"""
        self.book = keep_trying(60, lambda: next((b for b in self.books() if name in uno.fileUrlToSystemPath(b.URL)), None))
        keep_trying(30, lambda: self.book.CurrentController and self.book.CurrentController.Frame)
        return uno.fileUrlToSystemPath(self.book.URL)

    def type(self, cell, text):
        self.do('GoToCell', ToPoint=cell)
        self.do('EnterString', StringName=text)
        return self.sheet().getCellRangeByName(cell).String

    def undo(self):
        self.do('Undo')

    def insert_row(self, number):
        self.sheet().Rows.insertByIndex(number - 1, 1)

    def delete_row(self, number):
        self.sheet().Rows.removeByIndex(number - 1, 1)

    def insert_column(self, number):
        self.sheet().Columns.insertByIndex(number - 1, 1)

    def sort(self, area, column, up):
        """area: the rows without the titles, for example A2:L15. column: 0 is the first"""
        field = TableSortField()
        field.Field, field.IsAscending = column, up
        self.sheet().getCellRangeByName(area).sort((setting('SortFields', uno.Any('[]com.sun.star.table.TableSortField', (field,))),
                                                    setting('ContainsHeader', False)))

    def name_sheet(self, name):
        self.sheet().Name = name

    def add_sheet(self, name):
        self.book.Sheets.insertNewByName(name, self.book.Sheets.Count)

    def save(self):
        self.book.store()
        return self.book.isModified()

    def close(self):
        self.book.close(True)

    def quit(self):
        self.desktop.terminate()


def main():
    with open(sys.argv[1], encoding='utf-8') as file:
        steps = json.load(file)
    office = Office()
    for step in steps:
        print(json.dumps([step[0], getattr(office, step[0].replace('-', '_'))(*step[1:])]), flush=True)


if __name__ == '__main__':
    main()
