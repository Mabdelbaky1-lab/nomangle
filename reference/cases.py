#!/usr/bin/env python3
"""cases.py: the attacks on the rules. Every case is a CSV, something that a person does in Excel, and the verdict that must
come out, written by hand before the program ran. The workbooks have the form in which Excel saves them (excel_form.py).

    python3 cases.py         tries all of them and names every case with another verdict

Verdicts: same, written, asked KIND, refused CODE. In brackets: what the change list points at, notes and warnings."""
import collections
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import excel_form as xl  # noqa: E402
import nomangle_core as core  # noqa: E402
from excel_form import Err, Formula, Iso, Rich, serial  # noqa: E402

ORDERS = '''order,date,customer,phone,code,qty,price,ean
100001,2026-01-03,Example One,07700900101,007,2,13.50,8710345678901
100002,2026-01-05,Example Two,07700900102,1-2,10,0.99,8711345678902
100003,2026-02-11,Example Three,01632960103,MARCH1,1,1250.00,8712345678903
100004,2026-02-16,Example Four,07700900104,1E5,3,68.40,8713345678904
100005,2026-03-01,Example Five,01632960105,00123,7,7.25,8714345678905
100006,2026-03-09,Example Six,07700900106,1.10,4,19.90,8715345678906
100007,2026-04-20,Example Seven,01632960107,A-7,5,45.00,8716345678907
100008,2026-05-30,Example Eight,07700900108,2E10,6,249.95,8717345678908
'''.replace('\n', '\r\n').encode()
ORDER, DATE, CUSTOMER, PHONE, CODE, QTY, PRICE, EAN = range(1, 9)
Case = collections.namedtuple('Case', 'group name csv edit verdict why how options')
CASES = []


def case(group, name, edit, verdict, why='', csv=ORDERS, how=None, **options):
    """options: answers, order, allowed (what may happen to columns), system, letters"""
    CASES.append(Case(group, name, csv if isinstance(csv, bytes) else csv.encode(), edit, verdict, why, how or {}, options))


def typed(y, x, text, stays=False):
    """Typed as a person does it. stays: the cell keeps its number form, as it does when the column has one"""
    def edit(book, sheet):
        book.form_stays = stays
        book.type(sheet, y, x, text)
    return edit


def put(y, x, value, form=None):
    return lambda book, sheet: book.put(sheet, y, x, value, form)


def do(*edits):
    def edit(book, sheet):
        for e in edits:
            e(book, sheet)
    return edit


def call(name, *args, **kw):
    return lambda book, sheet: getattr(book, name)(sheet, *args, **kw)


def row(y, *values):
    return do(*[put(y, x + 1, v) for x, v in enumerate(values) if v is not None])


# ---------------------------------------------------------------- typed or pasted into a number column
G = 'number column'
case(G, 'a price', typed(3, PRICE, '13.5'), 'written (high)', 'gets the two decimals of its column')
case(G, 'the same price again', typed(2, PRICE, '13.5'), 'same')
case(G, 'a date', typed(3, PRICE, '2026-12-24'), 'asked date')
case(G, 'a date, the cell keeps its form', typed(3, PRICE, '2026-12-24', True), 'asked maybe-date', 'the sheet shows 46380.00')
case(G, 'a time', typed(3, PRICE, '12:30'), 'asked date')
case(G, 'a time, the cell keeps its form', typed(3, PRICE, '12:30', True), 'asked decimals', '0.520833333333333')
case(G, 'a percentage with 17 zeros', put(3, PRICE, 1e15, '0%'), 'asked long', 'more digits than Excel keeps')
case(G, 'noon, the cell keeps its form', typed(3, PRICE, '12:00', True), 'written', 'cannot be known: it is the number 0.5, and the sheet shows 0.50 too')
case(G, '1-2', typed(3, PRICE, '1-2'), 'asked date')
case(G, '1-2, the cell keeps its form', typed(3, PRICE, '1-2', True), 'asked maybe-date')
case(G, '1/2', typed(3, PRICE, '1/2'), 'asked date')
case(G, 'a price typed into a cell that Excel made a date before', put(3, PRICE, 5.25, 'd-mmm'), 'asked date', '5.25 is suggested, though the cell shows 5-Jan')
case(G, 'a price in cents there', put(3, PRICE, 605, 'd-mmm'), 'asked date (high)', '605.00 is suggested: nobody means the year 1901')
case(G, 'a high price among prices of this size', typed(3, 2, '46500', True), 'written', 'no question, though 46500 would also be a day in 2027', csv='no,price\n1,38000.00\n2,45900.50\n3,51250.00\n')
case(G, 'a high price a little higher', typed(3, 2, '19900', True), 'written', '18900 stood there', csv='no,price\n' + ''.join('%d,%d\n' % (n, 100 * n) for n in range(1, 15)).replace('2,200\n', '2,18900\n', 1))
case(G, 'the same number where 300 stood', typed(4, 2, '19900', True), 'asked maybe-date', csv='no,price\n' + ''.join('%d,%d\n' % (n, 100 * n) for n in range(1, 15)).replace('2,200\n', '2,18900\n', 1))
case(G, 'a date in whole numbers', typed(3, QTY, '2026-12-24', True), 'asked maybe-date')
case(G, 'a percentage', typed(3, PRICE, '5%'), 'asked percent')
case(G, 'a percentage, the cell keeps its form', typed(3, PRICE, '5%', True), 'written (low)', 'the sheet shows 0.05 too')
case(G, 'a currency', typed(3, PRICE, '$5'), 'written', '5.00: the sign is only a form of the cell')
case(G, 'TRUE', typed(3, PRICE, 'TRUE'), 'asked truth')
case(G, '1e5', typed(3, PRICE, '1e5'), 'asked form', 'the cell shows 1.00E+05')
case(G, '1e5, the cell keeps its form', typed(3, PRICE, '1e5', True), 'asked far', 'more than ten times the highest price')
case(G, '00123', typed(3, PRICE, '00123'), 'written (high)', 'a price has no zeros in front')
case(G, '16 digits', typed(3, PRICE, '1234567890123456'), 'asked long', 'Excel made the last digit 0')
case(G, 'more decimals than Excel keeps', typed(3, PRICE, '12345678901.23456', True), 'asked decimals (high)')
case(G, 'three decimals', typed(3, PRICE, '13.505', True), 'asked decimals (high)', 'all digits are suggested, as they were typed')
case(G, 'a decimal in whole numbers', typed(3, QTY, '2.5', True), 'asked decimals')
case(G, 'thousands separators', typed(3, PRICE, '1,234.50'), 'written (high)')
case(G, 'a decimal comma', typed(3, PRICE, '12,50'), 'asked word', 'Excel keeps it as text')
case(G, 'spaces around it', typed(3, PRICE, ' 13.5 '), 'written (high)', 'Excel makes the number 13.5 of it')
case(G, 'with a currency word', typed(3, PRICE, '13.5 SAR'), 'asked word')
case(G, 'an error', typed(3, PRICE, '#N/A'), 'asked error')
case(G, 'an Arabic digit', typed(3, PRICE, '\u0665'), 'asked digits', '5 is suggested')
case(G, 'pasted from a web page, with a hard space', put(3, PRICE, '\u00a013.5'), 'asked hidden (high)', '13.5 is suggested')
case(G, 'a new word', put(3, PRICE, 'free'), 'asked word')
case(G, 'a word that the column has', put(3, 2, 'free'), 'written', csv='no,price\n1,5.00\n2,7.50\n3,free\n4,8.10\n5,9.90\n6,1.20\n')
case(G, 'the point was forgotten', typed(3, 2, '1250'), 'asked far', '1250 where 12.50 was, and nothing else is above 20',
     csv='no,price\n1,5.00\n2,12.50\n3,7.10\n4,8.10\n')
MIXED = 'no,weight\n1,1.5\n2,2.25\n3,3\n4,10.75\n5,4\n'
case(G, 'a whole number where 1.5, 2.25 and 3 stand', typed(4, 2, '6', True), 'written', '6 and not 6.00', csv=MIXED)
case(G, 'a decimal there', typed(4, 2, '6.5', True), 'written', '6.5 and not 6.50', csv=MIXED)
case(G, 'a whole number where 1.50, 2 and 3.25 stand', typed(3, 2, '6', True), 'written', '6 and not 6.00', csv='no,weight\n1,1.50\n2,2\n3,3.25\n4,7\n')
case(G, 'emptied', put(3, PRICE, None), 'written (empty)')
case(G, 'zero', typed(3, PRICE, '0'), 'written (zero)')
case(G, 'below zero', typed(3, PRICE, '-5'), 'written (sign)')
case(G, 'the column was made to Text, and 13.50 is the text 13.5 now', put(2, PRICE, '13.5'), 'same', 'the same number, and in the form of the column it is the old text')
case(G, 'a new price typed as text', put(3, PRICE, '5'), 'written', '5.00, as if it was typed as a number')
case(G, 'a day number typed as text', put(3, PRICE, '46380'), 'asked maybe-date', 'a text in a column of numbers goes through the same questions')
case(G, 'the old price as text', put(2, PRICE, '13.50', '@'), 'same')
case(G, 'a form with a unit', put(3, PRICE, 21.5, '0.0" kg"'), 'asked form')
case(G, 'a form with a currency', put(3, PRICE, 21.5, '#,##0.00\\ "\u20ac"'), 'written (high)')
case(G, 'colours and brackets', put(3, PRICE, 21.5, '#,##0.00_);[Red]\\(#,##0.00\\)'), 'written (high)')
case(G, 'a form that hides the number', put(3, PRICE, 21.5, ';;;'), 'asked form')
case(G, 'a number like a date, where all are like that', typed(3, 2, '45000', True), 'written', '45000 km beside 45231 and 45800', csv='no,km\n1,45231\n2,38112\n3,45800\n')
ZIP = 'no,zip\n' + ''.join('%d,%d\n' % (n, 12211 + 997 * n) for n in range(1, 13))
case(G, 'a zip code with a zero in front', typed(3, 2, '02134', True), 'asked zeros (length)', 'all others have 5 digits. Excel made 2134 of it', csv=ZIP)
case(G, 'a shorter number, only a few rows', typed(3, ORDER, '10002', True), 'written (length)', 'eight rows are not enough for a question. It stands at the top of the list')
case(G, 'a code with letters, and two of its digits are missing', typed(3, 1, 'SKU-12'), 'written (length)', 'a clear text. All others are longer, and the list says it', csv='code,item\nSKU-0011,Example Pen\nSKU-0012,Example Cup\nSKU-0013,Example Bag\n')
case(G, 'a time without its zero', typed(3, 2, '8:45'), 'written (length)', 'what was typed is a clear time. All others are longer, and the list says it', csv='day,opens\nMonday,08:30\nTuesday,09:00\nWednesday,10:15\n')

# ---------------------------------------------------------------- numbers and dates in a text column
G = 'text column'
case(G, '007 became 7', put(2, CODE, 7), 'asked twin')
case(G, '1E5 became 100000', put(5, CODE, 100000), 'asked twin')
case(G, '1.10 became 1.1', put(7, CODE, 1.1), 'asked twin')
case(G, 'a phone column converted to numbers', do(*[put(y, PHONE, float(t), '0') for y, t in enumerate(
    '07700900101 07700900102 01632960103 07700900104 01632960105 07700900106 01632960107 07700900108'.split(), 2)]), 'asked twin', 'one question for the whole column')
case(G, 'a new phone number, pasted as a number', put(3, PHONE, 7700900199), 'asked zeros', '07700900199 is suggested')
case(G, 'the same in a new row', row(10, 100009, '2026-06-01', 'Example Nine', 7700900109, 'B-9', 1, 5), 'asked zeros')
PLUS = 'no,phone\n1,+447700900101\n2,+447700900102\n3,+447700900103\n4,+447700900104\n'
case(G, 'a phone number that lost its plus sign', put(3, 2, 447700900199), 'asked plus', '+447700900199 is suggested', csv=PLUS)
case(G, 'the same where some have no plus sign', row(6, 5, 447700900199), 'asked plus', 'nothing is suggested', csv=PLUS.replace('2,+', '2,'))
case(G, 'phones with a plus sign converted to numbers', do(*[put(y, 2, 447700900099 + y) for y in range(2, 6)]), 'asked twin', csv=PLUS)
case(G, 'a number where every text has a dash', put(3, 2, 7700900199), 'asked word', 'Excel dropped the dash', csv='no,phone\n1,0770-0900101\n2,0770-0900102\n3,0163-2960103\n')
case(G, 'a formula out of a phone number', put(3, 2, Formula('+44-7700-900', -8556)), 'asked word (note formulas)', 'pasted into a plain cell, Excel calculates it',
     csv='no,phone\n1,+44-7700-901\n2,+44-7700-902\n3,+44-7700-903\n')
MARKS = "no,code\n1,'0123\n2,'0456\n3,'0789\n"
case(G, "a code typed again where every code begins with '", typed(3, 2, "'0457"), 'asked apostrophe', "Excel takes the first ' for itself. '0457 is suggested", csv=MARKS)
case(G, 'a number pasted there', put(3, 2, 457), 'asked apostrophe', csv=MARKS)
case(G, 'the same number there', put(3, 2, 456), 'asked twin', csv=MARKS)
CITIES = "no,city\n1,'s-Hertogenbosch\n2,Utrecht\n3,Delft\n"
case(G, "'s-Hertogenbosch typed in another row", typed(4, 2, "'s-Hertogenbosch"), 'asked apostrophe', "the form of the cell says that ' was typed", csv=CITIES)
case(G, 'another city', typed(4, 2, 'Leiden'), 'written', csv=CITIES)
AMOUNTS = 'no,amount\n1,"1,234.50"\n2,"12,000.00"\n3,950.00\n4,"2,500.75"\n'
case(G, 'an amount among amounts with thousands separators', put(4, 2, 3950.5, '0.00'), 'asked comma', '3,950.50 is suggested', csv=AMOUNTS)
case(G, 'a small amount among them', put(4, 2, 85.5, '0.00'), 'written (low)', '85.50', csv=AMOUNTS)
case(G, 'a decimal among phone numbers', put(3, PHONE, 13.5, '0.00'), 'asked word', 'no other text there has a decimal point')
case(G, 'an amount below zero where they stand in brackets', put(4, 2, -80.0, '0.00'), 'asked word', '(80.00) is suggested', csv='no,amount\n1,(12.50)\n2,80.00\n3,75.25\n')
case(G, 'amounts in brackets converted to numbers', put(3, 2, -80.0, '0.00'), 'asked twin', csv='no,amount\n1,(12.50)\n2,(80.00)\n3,75.25\n')
case(G, 'typed as text', typed(3, PHONE, '07700900199'), 'written')
case(G, 'Arabic digits', put(3, PHONE, '\u0660\u0667\u0667\u0660\u0660\u0669\u0660\u0660\u0661\u0669\u0669'), 'asked digits', 'the keyboard of a Mac or phone writes them')
case(G, 'a mark that nobody sees', put(3, PHONE, '\u202a07700900102\u202c'), 'asked hidden', 'comes along when a number is copied from a contact')
case(G, 'the same, and one of twenty has such a mark already', put(3, 2, '\u202a07700900102\u202c'), 'asked hidden', 'one other does not make it right',
     csv='no,phone\n' + ''.join('%d,%s077009001%02d\n' % (n, '\u202a' * (n == 9), n) for n in range(1, 21)))
case(G, 'a text with such a mark, changed a little', put(3, 2, '\u200f\u0645\u062b\u0627\u0644 2'), 'written', 'the old text has the mark already',
     csv='no,name\n' + ''.join('%d,%sExample %d\n' % (n, '\u200f' * (n == 2), n) for n in range(1, 21)))
case(G, 'a phone number with a digit too much', put(3, PHONE, '077009001022'), 'written (length)', 'a clear text. It stands at the top of the list')
case(G, '13 digits as a number', put(3, EAN, 8719999999999), 'written')
case(G, '19 digits as a number', put(3, 2, 8710345678901234000), 'asked long', csv='no,parcel\n1,8710345678901234567\n2,8711345678901234567\n')
case(G, 'a real date', put(3, DATE, serial(2027, 1, 5), 'mm-dd-yy'), 'written', 'this column has only dates like 2026-01-05')
case(G, 'a real date that the cell shows in the Hijri calendar', put(3, DATE, serial(2027, 1, 5), '[$-1170000]B2dd/mm/yyyy;@'), 'written', 'the same day, 2027-01-05')
case(G, 'a real date in a column with Hijri years', put(3, 2, serial(2026, 1, 5), 'mm-dd-yy'), 'asked date', 'the column has days like 1447-07-05',
     csv='no,day\n1,1447-07-05\n2,1447-07-12\n3,1447-08-01\n')
case(G, 'a Hijri day typed there', put(3, 2, '1447-07-20'), 'written', 'a day like the others', csv='no,day\n1,1447-07-05\n2,1447-07-12\n3,1447-08-01\n')
case(G, 'a year with two digits, 5/1/30', put(3, DATE, serial(1930, 1, 5), 'mm-dd-yy'), 'asked date', 'Excel takes the last century from 30 on')
case(G, 'a day far away, typed as text', put(3, DATE, '2206-01-05'), 'written (year)', 'a clear text. It stands at the top of the list')
case(G, 'a date with a time', put(3, DATE, serial(2027, 1, 5, 8, 30), 'm/d/yy h:mm'), 'asked date')
case(G, 'a date in another form, as text', typed(3, DATE, '24.12.2026'), 'asked word')
case(G, 'a real date in a day/month column', put(3, 2, serial(2027, 1, 5), 'mm-dd-yy'), 'asked date', '05/01/2027 is offered', csv='no,day\n1,24/12/2026\n2,03/01/2027\n3,31/01/2027\n')
MDY = 'no,day\n1,12/24/2026\n2,01/03/2027\n3,01/31/2027\n'
case(G, 'day and month in the wrong order', put(3, 2, '30/01/2027'), 'asked word', 'the column says month/day/year', csv=MDY)
case(G, 'the zeros of a day are missing', typed(3, 2, '5.1.2026'), 'asked word', '05.01.2026 is offered', csv='no,day\n1,24.12.2026\n2,03.01.2026\n')
case(G, 'a day that does not exist, 2026-02-30', typed(3, 2, '2026-02-30'), 'asked word', 'Excel keeps it as text. A slip of the finger', csv='no,day\n1,2026-12-24\n2,2026-01-03\n')
case(G, 'the last day of a Hijri month', typed(3, 2, '1447-02-30'), 'written', 'before the year 1700 every month can have 30 days', csv='no,day\n1,1447-07-05\n2,1447-07-12\n')
case(G, 'the zeros of a day are missing, 2026-1-5', typed(3, 2, '2026-1-5'), 'asked word', '2026-01-05 is offered', csv='no,day\n1,2026-12-24\n2,2026-01-03\n')
UNKNOWN = 'no,day\n' + ''.join('%d,%02d/12/2026\n' % (n, n + 9) for n in range(1, 13)) + '13,unknown\n'
case(G, 'day and month in the wrong order, and one day is "unknown"', typed(3, 2, '12/24/2026'), 'asked word', csv=UNKNOWN)
case(G, '"unknown" typed once more', typed(3, 2, 'unknown'), 'written', csv=UNKNOWN)
case(G, 'day and month in the right order', put(3, 2, '01/30/2027'), 'written', csv=MDY)
case(G, 'a number among days', put(3, DATE, 13.0), 'asked word', 'every other text there is a day')
case(G, 'a price in a text column', put(3, CODE, 13.5, '0.00'), 'written', '13.50, as the sheet shows it')
case(G, 'more digits than the sheet shows', put(3, CODE, 13.456, '0.00'), 'asked decimals', 'the sheet shows 13.46')
case(G, 'a real date among days like 20261224', put(3, 2, serial(2027, 1, 5), 'mm-dd-yy'), 'asked date', '20270105 is offered', csv='no,day\n1,20261224\n2,20270103\n')
case(G, 'a real date, nobody can tell day and month', put(3, 2, serial(2027, 1, 5), 'mm-dd-yy'), 'asked date', 'offered as 2027-01-05 only', csv='no,day\n1,04/12/2026\n2,03/01/2027\n')
case(G, 'a code became a date', put(3, CODE, serial(2026, 1, 3), 'd-mmm'), 'asked date')
case(G, 'a code became a date, in a plain cell', put(3, CODE, serial(2026, 1, 3), 'General'), 'asked maybe-date')
case(G, 'a formula with VALUE()', put(3, PHONE, Formula('VALUE("07700900102")', 7700900102)), 'asked twin (note formulas)')
case(G, 'text that begins with =', put(3, CODE, '=1+1'), 'asked equals', 'other programs would calculate it')
case(G, 'quotes, separator and line break', put(3, CUSTOMER, 'Shop "Two", Example\nStreet 5'), 'written (break) (note first-quotes, first-breaks)')
case(G, 'only a space', put(3, CUSTOMER, 'Example Two '), 'written (space) (note first-quotes)')
case(G, 'a new text with a space at its end', put(3, CUSTOMER, 'Example Ten '), 'written (edge) (note first-quotes)', 'a clear text. The list shows the space as a dot')
case(G, 'a decimal in a column with decimal commas', put(3, 2, 12.75), 'asked comma', '12,75 is suggested', csv='no;price\n1;13,50\n2;0,99\n3;68,40\n')
case(G, 'a decimal point among decimal commas, typed as text', put(3, 2, '12.75'), 'asked comma', csv='no;price\n1;13,50\n2;0,99\n3;68,40\n')
case(G, 'a formula in a column with decimal commas', put(3, 2, Formula('B2/3', 4.5 / 3.1)), 'asked comma (note formulas)', '1,45 is suggested', csv='no;price\n1;13,50\n2;0,99\n3;68,40\n')
case(G, 'a number among versions', put(3, 2, 3), 'asked spelling', csv='no,version\n1,1.10\n2,1.2\n3,2.0\n')
case(G, 'a percentage among percentages', put(3, 2, 0.5, '0%'), 'asked percent', '50% is offered', csv='no,rate\n1,100%\n2,25%\n')
case(G, 'TRUE among TRUE and FALSE', put(3, 2, True), 'written', csv='no,paid\n1,TRUE\n2,FALSE\n')
case(G, 'TRUE among true and false', put(3, 2, True), 'written', 'written as true', csv='no,paid\n1,true\n2,false\n')
case(G, 'TRUE among yes and no', put(3, 2, True), 'asked truth', csv='no,paid\n1,yes\n2,no\n')
case(G, 'a form with zeros in front', put(3, CODE, 42, '00000'), 'asked form', '00042 is suggested')
case(G, 'a form with a power', put(3, CODE, 123456, '0.00E+00'), 'asked form')
case(G, 'half of the old text is bold now', put(3, CUSTOMER, Rich(('Example', ' Two'))), 'same')
case(G, 'new text, half of it bold', put(3, CUSTOMER, Rich(('Example', ' Ten'))), 'written')
case(G, 'a zero character', put(3, CUSTOMER, 'Example\0Ten'), 'asked hidden', 'only the text without it is offered')
case(G, 'a return sign alone', put(3, CUSTOMER, 'Example\rTen'), 'asked hidden', 'it is no line break here, and nobody sees it')
case(G, 'a text that looks like an escape of Excel', put(3, CUSTOMER, '_x0041_ and _x000D_'), 'written')

# ---------------------------------------------------------------- formulas
G = 'formula'
case(G, 'a result', put(3, PRICE, Formula('G2*2', 27)), 'written (high) (note formulas)')
case(G, 'a result with more decimals', put(3, PRICE, Formula('G2*1.07', 14.445)), 'asked decimals (high) (note formulas)', '14.45 is suggested, as Excel shows it')
case(G, 'a result with decimals among whole numbers', put(3, QTY, Formula('10/3', 3.33333333333333)), 'asked decimals (note formulas)', 'the rounded 3 is offered, not suggested')
case(G, 'an error', put(3, PRICE, Formula('G2/0', Err('#DIV/0!'))), 'asked error (note formulas)')
case(G, 'no result', put(3, PRICE, Formula('G2*2', None)), 'asked no-result (note formulas)', 'other programs save it like this')
case(G, 'nothing', put(3, PRICE, Formula('""', '')), 'written (empty)')
case(G, 'a text', put(3, CUSTOMER, Formula('"Example "&"Ten"', 'Example Ten')), 'written (note formulas)')
case(G, 'the same value as before', put(2, PRICE, Formula('27/2', 13.5)), 'same (note formulas)')


def by_hand(book, sheet):
    book.manual = True
    book.put(sheet, 3, PRICE, Formula('G2*2', 20))


case(G, 'Excel calculates only by hand', by_hand, 'asked stale (note formulas)', 'the result can be old')


def filled(manual):
    """=F2:F9*10 in G2 fills the whole column of prices. Only G2 has the formula, the other cells look typed"""
    def work(book, sheet):
        book.manual = manual
        for y in range(2, 10):
            result = sheet.value(y, QTY) * 10
            book.put(sheet, y, PRICE, Formula('F2:F9*10', result, 'G2:G9') if y == 2 else result)
    return work


case(G, 'one formula fills a column', filled(False), 'written (high, low) (note formulas)', 'eight results')
case(G, 'one formula fills a column, calculated by hand', filled(True), 'asked stale (note formulas)', 'all eight can be old, not only the first')


def net(book, sheet):
    book.manual = True
    for y in range(1, 10):
        book.put(sheet, y, 9, 'net' if y == 1 else Formula('G%d*2' % y, sheet.value(y, PRICE) * 2))


case(G, 'a new column with formulas, calculated by hand', net, 'asked column, stale', 'the results can be old there too', answers=[['column', -9, None, 'in']])

# ---------------------------------------------------------------- rows
G = 'rows'


def pushed(book, sheet):
    prices = [sheet.value(y, PRICE) for y in range(4, 10)]
    for y, price in enumerate([None] + prices, 4):
        book.put(sheet, y, PRICE, price)


NINE = (100009, '2026-06-01', 'Example Nine', '07700900109', 'B-9', 1, 5, '8718345678909')
TITLES = ORDERS.decode().splitlines()[0].split(',')
case(G, 'a row below', row(10, *NINE), 'written')
case(G, 'a second list pasted below, with its titles', do(row(10, *TITLES), row(11, *NINE)), 'asked loose-row', 'the titles once more. Left out is suggested')
case(G, 'a row pasted twice, in a file without a name column', do(row(4, 'Riyadh', 'open'), row(5, 'Riyadh', 'open')), 'written (twice)', 'no two rows were equal before',
     csv='city,state\nJeddah,open\nJeddah,sent\n')
case(G, 'a row below, and its barcode has a digit less', row(10, *NINE[:-1] + ('871834567890',)), 'written (length)', 'a clear text. The list says it beside the row')
case(G, 'a row in the middle', do(call('insert_row', 4), row(4, *NINE)), 'written')
case(G, 'a row deleted', call('delete_row', 4), 'written')
case(G, 'two rows swapped', call('move_row', 4, 6), 'written', order='new')
case(G, 'a row copied, its number not changed', row(10, 100003, '2026-06-01', 'Example Nine', '07700900109', 'B-9', 1, 5, '8718345678909'), 'written (twice)')
case(G, 'sorted by price', call('sort', PRICE), 'same', 'the file keeps its order')
case(G, 'sorted by price, and the person wants the new order', call('sort', PRICE), 'written', order='new')
case(G, 'a new row in the middle, and two rows further down swapped', do(call('insert_row', 4), row(4, *NINE), call('move_row', 7, 8)), 'written', 'it stays below the row above it. At the end of the file it could belong to another invoice or product')
case(G, 'sorted, changed and a new row', do(call('sort', PRICE), typed(3, PRICE, '8.5'), row(10, *NINE)), 'written')
case(G, 'sorted together with the titles', call('sort', PRICE, top=1), 'same')
case(G, 'sorted together with the titles, and the person wants the new order', call('sort', PRICE, top=1), 'asked head', order='new')
case(G, 'only one column sorted', call('sort', PRICE, columns=[PRICE]), 'asked alone', 'the prices stand beside other orders now')
case(G, 'only the order numbers sorted', call('sort', ORDER, columns=[ORDER], descending=True), 'asked alone', 'one question about the numbers, and not seven about all other columns. The old numbers are suggested')
case(G, 'everything but the order numbers sorted', call('sort', PRICE, columns=[2, 3, 4, 5, 6, 7, 8]), 'asked alone', 'the same mistake from the other side, and the same question')
case(G, 'the numbers of two orders exchanged', do(put(3, ORDER, 100003), put(4, ORDER, 100002)), 'written', 'two cells changed. Without the rule of chapter 8 it would be fourteen')
case(G, 'cells inserted in one column, the others pushed down', pushed, 'asked alone, loose-row', 'every price stands one order lower')
case(G, 'cells inserted at two places of one column', do(call('push', 4, PRICE, 'down'), call('push', 7, PRICE, 'down')), 'asked alone, loose-row',
     'the values are the same ones, but in other rows and not all equally far away')
case(G, 'cells deleted at two places of one column, the others move up', do(call('push', 3, PRICE, 'up'), call('push', 5, PRICE, 'up')), 'asked alone', 'two prices are gone, and six stand in another order now')
CITIES = ('Riyadh', 'Jeddah', 'Riyadh', 'Dammam', 'Jeddah', 'Abha', 'Tabuk', 'Hail')
case(G, 'duplicates removed in one column only', do(*[put(y, 3, v) for y, v in enumerate(list(dict.fromkeys(CITIES)) + [None, None], 2)]), 'asked alone', 'from the first removed one on, every city stands in the wrong row',
     csv='no,name,city\n' + ''.join('%d,Example %d,%s\n' % (n, n, c) for n, c in enumerate(CITIES, 1)))
STATES = ('open', 'open', 'closed', 'open', 'closed', 'closed', 'open', 'waiting', 'open', 'closed')
case(G, 'a cell deleted in a column with only three different words', call('push', 3, 2, 'up'), 'asked alone', 'the words are the same ones everywhere, so only the pattern tells it: one deleted cell explains eight changes',
     csv='no,state\n' + ''.join('%d,%s\n' % (n, s) for n, s in enumerate(STATES, 1)))
case(G, 'one half of the table sorted, because Excel stops at an empty column', call('sort', 4, columns=[4, 5]), 'asked alone', 'every city and every address stands beside another shop now',
     csv='no,name,,city,mail\n' + ''.join('%d,Example %s,,%s,%s@example.com\n' % (n, w, c, w.lower()) for n, (w, c) in enumerate((('One', 'Riyadh'), ('Two', 'Jeddah'), ('Three', 'Abha'), ('Four', 'Tabuk'), ('Five', 'Hail')), 1)))
case(G, 'two columns, the lower numbers pushed down by two rows', call('push', 7, 1, 'down', 2), 'asked alone, loose-row', 'the prices stayed in their rows, so the numbers are what moved',
     csv='no,price\n' + ''.join('%d,%d.25\n' % (n, 90 - 7 * n) for n in range(1, 9)))
case(G, 'numbers moved up, and an empty line stands in the middle', call('push', 3, 1, 'up'), 'asked alone', 'the empty line does not hide that this column names the rows',
     csv='no,item\n1,Example Pen\n2,Example Cup\n3,Example Bag\n\n4,Example Map\n5,Example Box\n6,Example Jar\n')
case(G, 'all but one column sorted, and nothing names the rows', call('sort', 2, columns=[1, 2]), 'asked alone', 'every column has exactly its old values: nothing was typed, so every difference is asked',
     csv='shelf,size,count\nA,3,10\nB,1,20\nA,2,10\nC,1,30\nB,3,20\nC,2,40\n')
case(G, 'a cell deleted, the others of the row move to the left', call('push', 3, DATE, 'left'), 'asked shifted-row', 'the customer stands in the column with the dates')
case(G, 'the first cell of a row deleted, the others move to the left', call('push', 3, ORDER, 'left'), 'asked shifted-row', 'nothing stands where it stood, and it is found all the same')
case(G, 'a cell inserted, the others of the row move to the right', call('push', 3, CUSTOMER, 'right'), 'asked column, shifted-row', 'the last value stands behind the last column')
SHOPS = 'name,street,city,mail\n' + ''.join('Example %s,%d Sample Street,%s,%s@example.com\n' % (n, y, c, n.lower()) for y, (n, c) in enumerate((('One', 'Riyadh'), ('Two', 'Jeddah'), ('Three', 'Abha')), 1))
case(G, 'the same among nothing but words', call('push', 3, 2, 'left'), 'asked shifted-row', 'every text fits to every column here, so nothing else would tell it', csv=SHOPS)
case(G, 'the last two values of a row moved by hand', do(put(3, 3, 'two@example.com'), put(3, 4, None)), 'written (empty)', 'only one value moved. That can be meant', csv=SHOPS)
case(G, 'three values of a new row, the others empty', do(put(10, ORDER, 100009), put(10, CUSTOMER, 'Example Nine'), put(10, PRICE, 5)), 'written', 'a new row need not be complete')
case(G, 'a remark directly below the table', put(10, CUSTOMER, 'checked by Example Ten'), 'asked loose-row', 'one filled cell, where every order has eight')
case(G, 'a formula dragged too far', do(*[put(y, PRICE, Formula('F%d*1.5' % y, 0.0)) for y in range(10, 13)]), 'asked loose-row (note formulas)', 'three new rows, and each has nothing but 0.00')
case(G, 'a total that names its cells one by one', do(put(10, CUSTOMER, 'Total'), put(10, PRICE, Formula('G2+G3+G4', 1264.49))), 'asked loose-row (note formulas)', 'no area in the formula, but only two filled cells')
TWELVE = 'no,qty,price\n' + ''.join('%d,%d,%d.50\n' % (n, n, n) for n in range(1, 13))
case(G, 'another list pasted over the numbers', do(*[put(y, x, float(40 - y * x)) for y in range(2, 13) for x in (2, 3)]), 'written (high) (warning most-changed)',
     'more than half of the rows and columns', csv=TWELVE)
case(G, 'the titles deleted', call('delete_row', 1), 'asked head')
case(G, 'a row above the titles', do(call('insert_row', 1), put(1, 1, 'Orders of the example shop')), 'asked loose-row')
case(G, 'a total', put(10, PRICE, Formula('SUM(G2:G9)', 1654.99)), 'asked total-row (note formulas)')
case(G, 'a list of all customers below the table, made by one formula', do(*[put(9 + n, CUSTOMER, Formula('UNIQUE(C2:C9)', 'Example ' + w, 'C10:C12') if n == 1 else 'Example ' + w)
                                                                             for n, w in enumerate(('One', 'Two', 'Three'), 1)]), 'asked total-row (note formulas)', 'three rows, and only the first one has the formula')
case(G, 'a total below an empty row', do(put(11, CUSTOMER, 'Total'), put(11, PRICE, Formula('SUBTOTAL(9,G2:G9)', 1654.99))), 'asked blank-row, total-row (note formulas)')
case(G, 'a remark below the table', put(13, 1, 'call them on Sunday'), 'asked blank-row, loose-row')
case(G, 'an empty row in the middle', call('insert_row', 5), 'asked blank-row')
case(G, 'a row emptied, not deleted', call('clear_row', 5), 'asked emptied-row')
case(G, 'cells merged', do(put(3, CODE, 'same'), call('merge', 'E3:E5')), 'asked merged')
SAME = 'item,qty\nEXAMPLE PEN,1\nEXAMPLE PEN,1\nEXAMPLE PEN,1\nEXAMPLE CUP,2\n'
case(G, 'one of three equal rows deleted', call('delete_row', 3), 'written', csv=SAME)
case(G, 'one of three equal rows changed', typed(3, 2, '5'), 'written', csv=SAME)
case(G, 'equal rows sorted', call('sort', 1), 'written', csv=SAME, order='new')
SOLD = 'item,price\n' + ''.join('Example %s,%s\n' % p for p in (('Pen', '1.00'), ('Cup', '2.00'), ('Pen', '1.00'), ('Bag', '3.00'), ('Map', '4.00'), ('Hat', '5.00')))
case(G, 'sorted, and then one of two equal rows changed', do(call('sort', 2, descending=True), put(7, 2, 1.5)), 'written (warning equal-rows)', csv=SOLD)
case(G, 'the same, and the file takes the new order', do(call('sort', 2, descending=True), put(7, 2, 1.5)), 'written', csv=SOLD, order='new')
case(G, 'the same, not sorted', put(4, 2, 1.5), 'written', csv=SOLD)
case(G, 'another order in the place of an old one', do(row(3, 100077, '2026-07-01', 'Example New', '07700900177', 'N-1', 9), put(3, PRICE, serial(2026, 12, 24), 'mm-dd-yy')),
     'asked date', 'the old price 0.99 is not offered: it belonged to another order')
case(G, 'most rows deleted', do(*[call('delete_row', 3)] * 6), 'written (warning many-removed)')
case(G, 'all rows but the titles deleted', do(*[call('delete_row', 2)] * 8), 'written (warning many-removed)')


def filtered(book, sheet):
    sheet.filter = 'A1:H9'
    sheet.hidden = {3, 4, 5}
    for y in range(2, 8):
        book.put(sheet, y, QTY, 9)


case(G, 'filled down over a filter', filtered, 'written (hidden) (note hidden-rows)', 'rows 3 to 5 were hidden and changed too')
case(G, 'a change in a hidden column', lambda b, s: (s.hidden_columns.add(EAN), b.put(s, 3, EAN, '8710345678999')), 'written (hidden)')
case(G, 'a filter only', lambda b, s: (setattr(s, 'hidden', {3, 4}), setattr(s, 'filter', 'A1:H9')), 'same (note hidden-rows)')

# ---------------------------------------------------------------- columns
G = 'columns'
NEW = do(call('insert_column', 4), *[put(y, 4, v) for y, v in ((1, 'city'), (2, 'Riyadh'), (4, 'Jeddah'))])
case(G, 'an empty column inserted', call('insert_column', 4), 'same')
case(G, 'a filled column inserted', NEW, 'asked column', 'left out is suggested')
case(G, 'the same, the person wants it', NEW, 'asked column', answers=[['column', -4, None, 'in']])
case(G, 'a column added at the right', do(*[put(y, 9, v) for y, v in ((1, 'paid'), (2, 'yes'), (3, 'no'))]), 'asked column', answers=[['column', -9, None, 'in']])
case(G, 'a remark far beside the table', put(4, 12, 'ask again'), 'asked column', 'it can only be left out')
case(G, 'a new column with one value, far below the table', do(put(1, 9, 'paid'), put(30, 9, 'yes')), 'asked column, loose-row', answers=[['column', -9, None, 'in']])
case(G, 'the same, the column stays out', do(put(1, 9, 'paid'), put(30, 9, 'yes')), 'asked column')
case(G, 'a new column with a sum below it', do(*[put(y, 9, y) for y in range(2, 10)], put(1, 9, 'net'), put(10, 9, Formula('SUM(I2:I9)', 44))), 'asked column, total-row',
     answers=[['column', -9, None, 'in']])
case(G, 'a new column beside empty rows only', put(20, 9, 'ask again'), 'asked column', 'it can only be left out')
case(G, 'a day as the title of a new column, counted from 1904', do(call('insert_column', 4), put(1, 4, serial(2026, 12, 24) - 1462, 'mm-dd-yy'), put(2, 4, 'yes')),
     'asked column, date', answers=[['column', -4, None, 'in']], how={'epoch1904': True})
case(G, 'a column deleted', call('delete_column', CODE), 'refused column-deleted')
case(G, 'a column moved', call('move_column', PRICE, 2), 'refused column-moved')
case(G, 'a column deleted, when it is switched on', call('delete_column', CODE), 'written', allowed=['added', 'deleted'])
case(G, 'a column moved, when it is switched on', call('move_column', PRICE, 2), 'written', allowed=['added', 'moved'])
case(G, 'a title changed', put(1, CUSTOMER, 'client'), 'written (title)')
case(G, 'the marks are lost, all titles are there', lambda b, s: None, 'same', how={'names': False})
TWICE = 'no,name,name\n1,Example A,Example B\n2,Example C,Example D\n'
case(G, 'the marks are lost, and one title is a number', lambda b, s: None, 'same', csv='item,qty,0.50\nExample Pen,3,4\nExample Cup,5,6\n', how={'names': False})
case(G, 'the marks are lost, two titles are equal', call('move_column', 2, 3), 'refused sheet-unknown', csv=TWICE, how={'names': False})
case(G, 'two equal titles, a change', put(2, 3, 'Example X'), 'written', csv=TWICE)


def as_table(book, sheet):
    sheet.table = True
    book.put(sheet, 1, 2, 'Column1')
    book.put(sheet, 1, 4, 'name2')


case(G, 'Format as Table filled the titles', as_table, 'asked titles', csv='no,,name,name\n1,a,b,c\n2,d,e,f\n')

# ---------------------------------------------------------------- sheets and forms of the workbook
G = 'sheets'


def copied(book, sheet):
    book.copy_sheet(sheet, 'orders (2)')
    book.put(book.sheets[1], 3, PRICE, 5)


def gone(book, sheet):
    book.add_sheet('Sheet2')
    book.delete_sheet(sheet)


case(G, 'the sheet renamed', lambda b, s: setattr(s, 'name', "Shop's orders"), 'same')
case(G, 'a second sheet', lambda b, s: b.add_sheet('Sheet2'), 'same (note other-sheets)')
case(G, 'worked in a copy of the sheet', copied, 'same (note other-sheets) (warning copy-differs)')
case(G, 'the sheet deleted', gone, 'refused sheet-gone')
case(G, 'everything deleted', do(*[call('delete_row', 1)] * 9), 'refused sheet-empty')
case(G, 'dates counted from 1904', put(3, DATE, serial(2027, 1, 5) - 1462, 'mm-dd-yy'), 'written', '2027-01-05', how={'epoch1904': True})
case(G, 'the strict form', put(3, DATE, Iso('2027-01-05T00:00:00'), 'mm-dd-yy'), 'written', how={'strict': True})
case(G, 'numbers with 15 digits', typed(3, PRICE, '0.3'), 'written', how={'numbers': '15'})
case(G, 'numbers with a power', typed(3, PRICE, '0.3'), 'written', how={'numbers': 'E'})
case(G, 'the workbook of another CSV', 'other', 'refused other-file', 'saved over this one by mistake')

# ---------------------------------------------------------------- letters
G = 'letters'
GERMAN = 'no,name\n1,M\u00fcller\n2,Gr\u00f6\u00dfe\n'.encode('cp1252')
ARABIC = 'no;name\r\n1;\u0645\u062a\u062c\u0631 \u0627\u0644\u0645\u062b\u0627\u0644\r\n2;\u0645\u062e\u0628\u0632 \u0627\u0644\u0645\u062b\u0627\u0644\r\n'.encode('cp1256')
case(G, 'Arabic in a Western file', put(3, 2, '\u0645\u062b\u0627\u0644'), 'asked letters', csv=GERMAN)
case(G, 'a Persian yeh in an Arabic file', put(3, 2, '\u0639\u0644\u06cc'), 'asked letters', 'the Arabic yeh is offered', csv=ARABIC)
case(G, 'a smiley in an Arabic file', put(3, 2, '\u0645\u062b\u0627\u0644 \U0001F642'), 'asked letters', csv=ARABIC)
case(G, 'a new Arabic name in an Arabic file', put(3, 2, '\u0633\u0648\u0642 \u0627\u0644\u0645\u062b\u0627\u0644'), 'written', csv=ARABIC)
case(G, 'the first Arabic name in a file with A to Z', put(3, CUSTOMER, '\u0645\u062b\u0627\u0644'), 'written (note first-letters)')
case(G, 'UTF-16', put(3, 2, 'Example \u0645\u062b\u0627\u0644'), 'written', csv=b'\xff\xfe' + 'no\tname\r\n1\tExample One\r\n2\tExample Two\r\n'.encode('utf-16-le'))

# ---------------------------------------------------------------- CSV files with an unusual form
G = 'odd files'
case(G, 'rows of different length', put(3, 4, 9), 'written', csv='a,b,c,d\n1,2\n3,4\n5,6,7,8\n')
case(G, 'a new row where most rows are short', row(5, 7, 8), 'written', csv='a,b,c,d\n1,2\n3,4\n5,6,7,8\n')
case(G, 'an empty first line', put(4, 2, 'x'), 'written', csv='\r\nno,name\r\n1,Example One\r\n2,Example Two\r\n')
case(G, 'no line end at the end', row(4, 3, 'Example Three'), 'written', csv='no,name\r\n1,Example One\r\n2,Example Two')
case(G, 'mixed line ends', do(put(3, 2, 'x'), row(5, 4, 'new')), 'written', csv='no,name\r\n1,Example One\n2,Example Two\r\n3,Example Three\r\n')
case(G, 'only CR as line end', put(3, 2, 'x'), 'written', csv='no,name\r1,Example One\r2,Example Two\r')
case(G, 'one column, new text with a semicolon', put(3, 1, 'Example; Two'), 'written (note first-quotes)', csv='name\nExample One\nExample Two\nExample Three\n')
case(G, 'one column, a cell emptied', put(3, 1, None), 'asked emptied-row', csv='name\nExample One\nExample Two\nExample Three\n')
case(G, 'one column, the empty row stays', put(3, 1, None), 'asked emptied-row (note first-quotes)', 'written as "", else the row is gone in the next program',
     csv='name\nExample One\nExample Two\nExample Three\n', answers=[['emptied-row', None, 3, 'empty']])
case(G, 'the line sep=;', put(3, 2, 'x;y'), 'written (note first-quotes)', csv='sep=;\r\nno;name\r\n1;Example One\r\n2;Example Two\r\n')
case(G, 'empty lines in the middle and at the end', put(5, 2, 'x'), 'written', csv='no,name\n1,Example One\n\n2,Example Two\n\n\n')
case(G, 'everything in quotes', do(put(3, 2, 'x'), row(4, 3, 'y')), 'written', csv='"no","name"\n"1","Example One"\n"2","Example Two"\n')
case(G, 'quotes only where they are needed', do(put(2, 2, 'x'), put(3, 2, 'a, b')), 'written', csv='no,name\n1,"Example, One"\n2,Example Two\n')
BARE = '07700900101,1.50,2026-01-03\n07700900102,2.75,2026-01-04\n01632960103,3.00,2026-01-05\n'
case(G, 'no titles, the first phone became a number', put(1, 1, 7700900101), 'asked twin', 'the first row is no title here', csv=BARE)
case(G, 'no titles, a date typed into the first price', typed(1, 2, '2026-12-24', True), 'asked maybe-date', csv=BARE)
case(G, 'no titles, the first price changed', typed(1, 2, '14', True), 'written', '14.00', csv=BARE)
case(G, 'no titles, everything sorted', call('sort', 1, top=1), 'written', 'and no question about titles', csv=BARE, order='new')
case(G, 'years as titles', do(typed(1, 3, '2027', True), typed(2, 3, '5', True)), 'written (title)', '2027 and 5.00', csv='item,2025,2026\nExample Pen,1.50,2.50\nExample Cup,3.00,4.75\n')
case(G, 'a date typed as a title over prices', typed(1, 3, '1-2', True), 'asked maybe-date', csv='item,2025,2026\nExample Pen,1.50,2.50\nExample Cup,3.00,4.75\n')
case(G, 'only titles, first rows typed', do(row(2, 1, 'Example One'), row(3, 2, 'Example Two')), 'written', csv='no,name\r\n')
case(G, 'line breaks in fields', put(3, 2, 'new\nlines'), 'written (break)', csv='no,text\r\n1,"two\r\nlines"\r\n2,one\r\n')
case(G, 'something after the closing quote', put(3, 2, 'x'), 'written', csv='no,name\n1,"Example" One\n2,Example Two\n')


# the reasons that are too long for the lines above
REASONS = {
    'number column': {
        'the same price again': 'the value is the one that we put there, so the old bytes stay',
        'a date': 'the cell shows 24-Dec or 12/24/26. Only a column of days like 2026-12-24 takes it',
        'a time': 'the cell shows 12:30',
        '1-2': 'Excel made 2 January of it',
        '1-2, the cell keeps its form': 'the sheet shows 46024.00, and no price here is like that',
        '1/2': 'Excel made 2 January of it, or 1 February with another region',
        'the same number where 300 stood': 'far above the old price, and for Excel it is a day in 1954',
        'a date in whole numbers': '10 stood there, and 46380 is a day in 2026',
        'a percentage': '5% or 0.05: both can be meant',
        'TRUE': 'no word that this column has',
        'more decimals than Excel keeps': '15 digits are there, the others are lost. All of the 15 are suggested, the number with two decimals is offered',
        'a decimal in whole numbers': 'every number here is whole. 2.5 or 3?',
        'thousands separators': 'typed as 1,234.50, Excel makes the number 1234.5 of it',
        'with a currency word': 'a text now. Every other value is a number',
        'an error': 'nobody wants #N/A in a file',
        'a new word': 'perhaps a remark that belongs somewhere else',
        'a word that the column has': '"free" stands in another row already',
        'emptied': 'an empty cell is clear. It stands at the top of the list',
        'zero': 'a clear number. It stands at the top of the list',
        'below zero': 'a clear number. It stands at the top of the list',
        'the old price as text': 'the text 13.50 is the old text',
        'a form with a unit': 'the cell shows 21.5 kg, and we would write 21.50',
        'a form with a currency': 'the sign is only a form of the cell',
        'colours and brackets': 'only a form of the cell',
        'a form that hides the number': 'the cell looks empty'},
    'text column': {
        '007 became 7': 'the same number in another form. 007 is suggested',
        '1E5 became 100000': 'the same number in another form. 1E5 is suggested',
        '1.10 became 1.1': 'the same number in another form. 1.10 is suggested',
        'the same in a new row': 'there is no old text, but all others have 11 digits',
        'phones with a plus sign converted to numbers': 'one question for the whole column, the old texts are suggested',
        'a number pasted there': "every code here begins with '",
        'the same number there': "'0456 is the same number, and it is suggested",
        'another city': 'a text among texts',
        'amounts in brackets converted to numbers': '(80.00) is -80. The old text is suggested',
        'typed as text': 'typed into a cell with the form Text: exactly these letters',
        '13 digits as a number': 'Excel keeps 15 digits, and all others here have 13',
        '19 digits as a number': 'Excel made the last four digits 0',
        'a date with a time': 'the column has days without a time',
        'a date in another form, as text': 'every other text here is a day like 2026-01-05',
        'day and month in the wrong order, and one day is "unknown"': 'nine of ten days are enough to know the form',
        '"unknown" typed once more': 'the column has this word already',
        'day and month in the right order': 'the form of the column',
        'a code became a date': 'the cell shows 3-Jan where 1-3 was typed',
        'a code became a date, in a plain cell': 'the cell shows 46025 where 1-3 was typed',
        'a formula with VALUE()': 'the result is the same number in another form',
        'quotes, separator and line break': 'a clear text. The field gets quotes',
        'only a space': 'a space at the end is a clear text. Nobody sees it in the sheet, so the list shows a dot',
        'a decimal point among decimal commas, typed as text': '12.75 where all others have a comma. 12,75 is suggested',
        'a number among versions': '3, 3.0 or 3.00? These are three different versions here',
        'TRUE among TRUE and FALSE': 'a word of this column',
        'TRUE among yes and no': 'not a word of this column',
        'a form with a power': 'the cell shows 1.23E+05',
        'half of the old text is bold now': 'the letters are the same',
        'new text, half of it bold': 'both parts together are the text',
        'a text that looks like an escape of Excel': '_x0041_ typed by a person stays _x0041_'},
    'formula': {
        'a result': 'the number, with the two decimals of its column',
        'an error': '#DIV/0! does not belong into a file',
        'nothing': 'the result is an empty text',
        'a text': 'the text of the result',
        'the same value as before': 'the old bytes stay'},
    'rows': {
        'a row below': 'written below the old ones, in the forms of the columns',
        'a row in the middle': 'written where it stands in the sheet, because no old row has moved',
        'a row deleted': 'named in the list',
        'two rows swapped': 'the person wants the new order here',
        'a row copied, its number not changed': 'two rows with the same order number. It stands at the top of the list',
        'sorted by price, and the person wants the new order': 'whole rows moved, every one with its own bytes',
        'sorted, changed and a new row': 'each change is found although the rows have moved',
        'sorted together with the titles': 'the file keeps its order, so the titles are on top again',
        'sorted together with the titles, and the person wants the new order': 'the titles would stand in the middle',
        'the titles deleted': 'the next program would take the first order for the titles',
        'a row above the titles': 'the next program would take this row for the titles',
        'a total': 'a sum of the rows is no order',
        'a total below an empty row': 'both stand outside the list',
        'a remark below the table': 'it stands outside the list',
        'an empty row in the middle': 'many programs stop at an empty line',
        'a row emptied, not deleted': 'Delete on the keyboard empties the cells and leaves the row. Which one was meant?',
        'cells merged': 'Excel keeps only the first value, the others are gone',
        'one of three equal rows deleted': 'which one does not matter, they are equal',
        'one of three equal rows changed': 'the other two keep their bytes',
        'equal rows sorted': 'equal rows keep their order among themselves',
        'sorted, and then one of two equal rows changed': 'the file keeps its order, and nobody can see which of the two it was',
        'the same, and the file takes the new order': 'every row stands where it stands in Excel',
        'the same, not sorted': 'the other one did not change its place',
        'most rows deleted': 'a clear change with a warning above the list',
        'all rows but the titles deleted': 'a clear change with a warning above the list',
        'a change in a hidden column': 'the person did not see it. It stands at the top of the list',
        'a filter only': 'hidden rows are still there'},
    'columns': {
        'an empty column inserted': 'there is nothing in it to write',
        'the same, the person wants it': 'after the answer: every line gets one more field',
        'a column added at the right': 'a remark, or a new column of the file? Left out is suggested',
        'a new column with one value, far below the table': 'two questions: does the column belong to the file, and does this row? Before, the value was lost without a word',
        'the same, the column stays out': 'one question is enough',
        'a new column with a sum below it': 'the column goes in, and the row with the sum is a question of its own',
        'a day as the title of a new column, counted from 1904': 'the question names the day that the sheet shows',
        'a column deleted': 'perhaps only to see more of the others. A lost column is not noticed for weeks',
        'a column moved': 'the next program may count columns and not read titles',
        'a column deleted, when it is switched on': 'after a question',
        'a column moved, when it is switched on': 'after a question',
        'a title changed': 'a clear change. It stands at the top of the list',
        'the marks are lost, all titles are there': 'the titles say it as clearly',
        'the marks are lost, and one title is a number': 'compared with the value that we put there: 0.50 is 0.5 in Excel',
        'the marks are lost, two titles are equal': 'nobody can say which of the two is which',
        'two equal titles, a change': 'the marks know the columns, titles are not needed',
        'Format as Table filled the titles': 'Excel invents Column1 for an empty title'},
    'sheets': {
        'the sheet renamed': 'the marks move with the sheet',
        'a second sheet': 'it stays in the workbook',
        'worked in a copy of the sheet': 'only the first sheet counts, and a warning says so',
        'the sheet deleted': 'there is nothing to read',
        'everything deleted': 'this tool never makes a CSV empty',
        'the strict form': '"Strict Open XML" in the list of Excel. Other names for the same things',
        'numbers with 15 digits': '0.1+0.2 is saved as 0.30000000000000004 and is 0.3',
        'numbers with a power': '3E-1 in the file is 0.3'},
    'letters': {
        'Arabic in a Western file': 'there is no place for these letters. Never a question mark',
        'a smiley in an Arabic file': 'there is no place for it. Only the old text or another one',
        'a new Arabic name in an Arabic file': 'the alphabet has all its letters',
        'the first Arabic name in a file with A to Z': 'UTF-8. A note says that some programs cannot read it',
        'UTF-16': 'written in the same form, with its mark'},
    'odd files': {
        'rows of different length': 'every old row keeps its number of fields',
        'a new row where most rows are short': 'as many fields as most rows have',
        'an empty first line': 'it stays, and the titles are found in the second one',
        'no line end at the end': 'the new file has none either',
        'mixed line ends': 'every old row keeps its own',
        'only CR as line end': 'new rows get CR too',
        'one column, new text with a semicolon': 'it gets quotes, or the next program finds two columns',
        'one column, a cell emptied': 'an empty line, or a row that should be gone?',
        'the line sep=;': 'it stays the first line, and nobody sees it in the sheet',
        'empty lines in the middle and at the end': 'they stay, also those that Excel cannot show',
        'everything in quotes': 'new fields have them too',
        'quotes only where they are needed': 'new fields have none',
        'no titles, a date typed into the first price': 'the first row is a row like all others here',
        'a date typed as a title over prices': 'the cell shows 46024, and for Excel this is 2 January 2026',
        'only titles, first rows typed': 'every column is empty, so every value is right',
        'line breaks in fields': 'the new break has the same bytes as the old ones',
        'something after the closing quote': 'no legal CSV. The field stays as it is'}}
CASES[:] = [c if c.why else c._replace(why=REASONS[c.group][c.name]) for c in CASES]


# ---------------------------------------------------------------- the whole new file, written by hand
STOCK = 'no,size,shelf\n100001,,\n100002,5,\n100003,x,\n100004,,\n100005,x,\n100006,5,\n100007,,\n100008,5,\n'
LIST = 'no,item,price\r\n1,Example Pen,2.50\r\n2,Example Cup,0.99\r\n3,Example Bag,12.00\r\n4,Example Map,7.25\r\n'
Exact = collections.namedtuple('Exact', 'name csv edit new options')
date_in_price = put(3, 3, serial(2026, 12, 24), 'mm-dd-yy')
COLUMNS = 'no,item,qty\n1,Example Pen,2\n2,Example Cup,3\n3,Example Bag,4\n'
SIZE = lambda x: (put(1, x, 'size'), put(2, x, 'M'), put(4, x, 'L'))
SHORT = 'no,item,qty,note\n1,Example Pen,2,x\n2,Example Cup\n\n3,Example Bag,4,y\n5\n'
INVOICES = 'kind,what,amount\ninvoice,Example One,\nline,Pen,2\ninvoice,Example Two,\nline,Pen,2\ninvoice,Example Three,\nline,Bag,7\n'
days_in_two = do(call('insert_column', 2), put(1, 2, 'size'), put(2, 2, 'M'), put(3, 2, serial(2026, 1, 2), 'd-mmm'), put(3, 3, serial(2026, 12, 24), 'mm-dd-yy'))
EXACT = [Exact(name, csv.encode(), edit, new and new.encode(), options) for name, csv, edit, new, options in (
    ('two decimals, as the column has them', LIST, put(3, 3, 3), LIST.replace('0.99', '3.00'), {}),
    ('an open question: nothing is written', LIST, do(date_in_price, put(5, 3, 8)), None, {}),
    ('what is clear goes on, the row with the question stays', LIST, do(date_in_price, put(5, 3, 8)), LIST.replace('7.25', '8.00'), {'rest': 'stay'}),
    ('half a row is a wrong row: the new name in the same row waits too', LIST, do(date_in_price, put(3, 2, 'New Cup'), put(5, 3, 8)), LIST.replace('7.25', '8.00'), {'rest': 'stay'}),
    ('answered, everything goes on', LIST, do(date_in_price, put(3, 2, 'New Cup'), put(5, 3, 8)), LIST.replace('7.25', '8.00').replace('Example Cup,0.99', 'New Cup,1.99'),
     {'answers': [['date', 3, 3, {'text': '1.99'}]]}),
    ('a new row with a question is not there yet', LIST, do(row(6, 5, 'Example Box', 1.5), row(7, 6, 'Example Jar', Err('#N/A'))), LIST + '5,Example Box,1.50\r\n', {'rest': 'stay'}),
    ('an emptied row stays until somebody decides', LIST, do(call('clear_row', 3), put(5, 3, 8)), LIST.replace('7.25', '8.00'), {'rest': 'stay'}),
    ('a new column stays out, the rest goes on', LIST, do(put(1, 4, 'size'), put(2, 4, 'M'), put(5, 3, 8)), LIST.replace('7.25', '8.00'), {'rest': 'stay'}),
    ('a new column, and a question in one row: the row stays as it was, and its new field waits too', LIST, do(*[put(y, 4, v) for y, v in enumerate(('size', 'M', 'L', 'S', 'S'), 1)], date_in_price),
     'no,item,price,size\r\n1,Example Pen,2.50,M\r\n2,Example Cup,0.99,\r\n3,Example Bag,12.00,S\r\n4,Example Map,7.25,S\r\n', {'answers': [['column', -4, None, 'in']], 'rest': 'stay'}),
    ('a row typed over, and its new price is a date: the old row stays until somebody decides', LIST,
     do(put(3, 1, 9), put(3, 2, 'Example Box'), date_in_price, put(5, 3, 8)), LIST.replace('7.25', '8.00'), {'rest': 'stay'}),
    ('the same, sorted by price, in the new order', LIST, do(put(3, 1, 9), put(3, 2, 'Example Box'), date_in_price, put(5, 3, 8), call('sort', 3, descending=True)),
     'no,item,price\r\n3,Example Bag,12.00\r\n4,Example Map,8.00\r\n1,Example Pen,2.50\r\n2,Example Cup,0.99\r\n', {'rest': 'stay', 'order': 'new'}),
    ('one row deleted, two new ones below, and one of them waits: nobody can say which one was the old row', LIST,
     do(call('delete_row', 3), row(5, 8, 'Example Hat', 4.5), row(6, 9, 'Example Box'), put(6, 3, serial(2026, 12, 24), 'mm-dd-yy'), put(2, 3, 3)),
     LIST.replace('2.50', '3.00'), {'rest': 'stay'}),
    ('two new rows, one of them waits, and no row is gone', LIST,
     do(row(6, 8, 'Example Hat', 4.5), row(7, 9, 'Example Box'), put(7, 3, serial(2026, 12, 24), 'mm-dd-yy')), LIST + '8,Example Hat,4.50\r\n', {'rest': 'stay'}),
    ('sorted, and a new row waits: no row gets the name of another one, or one would be missing', STOCK, do(
        call('sort', 1, descending=True), call('insert_row', 3), put(3, 2, serial(2028, 5, 22), 'mm-dd-yy'), put(4, 3, serial(2027, 7, 7), 'mm-dd-yy'), put(10, 3, 4431955)), STOCK, {'rest': 'stay'}),
    ('a remark below an empty row, and a row is gone: it stays until somebody decides', LIST, do(call('delete_row', 3), put(7, 1, 'call them')), LIST, {'rest': 'stay'}),
    ('sorted by price, one price changed, one new row', LIST, do(call('sort', 3, descending=True), put(2, 3, 13), row(6, 5, 'Example Box', 1.5)),
     LIST.replace('12.00', '13.00') + '5,Example Box,1.50\r\n', {}),
    ('the same in the new order', LIST, do(call('sort', 3, descending=True), put(2, 3, 13), row(6, 5, 'Example Box', 1.5)),
     'no,item,price\r\n3,Example Bag,13.00\r\n4,Example Map,7.25\r\n1,Example Pen,2.50\r\n2,Example Cup,0.99\r\n5,Example Box,1.50\r\n', {'order': 'new'}),
    ('a new column with numbers: as they stand there, also one that could be a day', LIST, do(*[put(y, 4, v) for y, v in enumerate(('stock', 25000, 2.5, 46380, 7), 1)]),
     'no,item,price,stock\r\n1,Example Pen,2.50,25000\r\n2,Example Cup,0.99,2.5\r\n3,Example Bag,12.00,46380\r\n4,Example Map,7.25,7\r\n', {'answers': [['column', -4, None, 'in']]}),
    ('switched on: a deleted column, and an empty line in the file', 'no,note\n1,one\n\n2,two\n', call('delete_column', 1), 'note\none\n\ntwo\n', {'allowed': ['added', 'deleted']}),
    ('switched on: a deleted column, and a row that had nothing else', 'no,item,qty\n1,Example Pen,2\n2\n3,Example Bag,4\n', call('delete_column', 1),
     'item,qty\nExample Pen,2\n""\nExample Bag,4\n', {'allowed': ['added', 'deleted']}),
    ('a new column goes in, and an empty row between the others has something only there', LIST, do(call('insert_row', 3), *[put(y, 4, v) for y, v in enumerate(('size', 'M', 'ask', 'L'), 1)]),
     'no,item,price,size\r\n1,Example Pen,2.50,M\r\n,,,ask\r\n2,Example Cup,0.99,L\r\n3,Example Bag,12.00,\r\n4,Example Map,7.25,\r\n',
     {'answers': [['column', -4, None, 'in'], ['loose-row', None, 3, 'new']]}),
    ('a row in the middle stays in the middle', LIST, do(call('insert_row', 3), row(3, 5, 'Example Box', 1.5)), LIST.replace('2,Ex', '5,Example Box,1.50\r\n2,Ex'), {}),
    ('quotes only where they are needed', 'no,note\n1,"small, but nice"\n2,\n3,"a, b"\n', put(3, 2, 'new note'), 'no,note\n1,"small, but nice"\n2,new note\n3,"a, b"\n', {}),
    ('quotes everywhere', '"no","note"\n"1","small, but nice"\n"2",""\n', put(3, 2, 'new note'), '"no","note"\n"1","small, but nice"\n"2","new note"\n', {}),
    ('quotes around texts, none around numbers', 'no,note\n1,"one"\n2,"two"\n', row(4, 3, 'three'), 'no,note\n1,"one"\n2,"two"\n3,"three"\n', {}),
    ('no line end at the end', 'no,note\n1,one\n2,two', row(4, 3, 'three'), 'no,note\n1,one\n2,two\n3,three', {}),
    ('every line keeps its own line end', 'no,note\r\n1,one\n2,two\r\n3,three\r\n', put(3, 2, 'x'), 'no,note\r\n1,one\n2,x\r\n3,three\r\n', {}),
    ('a return sign alone, and the person keeps it: it stays what it is', LIST, put(3, 2, 'Example\rCup'), LIST.replace('Example Cup', '"Example\rCup"'), {'answers': [['hidden', 2, 3, 'new']]}),
    ('only the numbers sorted, and the suggested answer: the file is as before', LIST, call('sort', 1, columns=[1], descending=True), LIST, {'answers': 'suggested'}),
    ('everything but the numbers sorted by price, the suggested answer, and the new order: every number goes with its row', LIST, call('sort', 3, columns=[2, 3]),
     'no,item,price\r\n2,Example Cup,0.99\r\n1,Example Pen,2.50\r\n4,Example Map,7.25\r\n3,Example Bag,12.00\r\n', {'answers': 'suggested', 'order': 'new'}),
    ('a cell deleted in one column, the empty line in the middle got a value, and the suggested answer: the empty line is an empty line again',
     LIST.replace('4,Ex', '\r\n4,Ex') + '5,Example Box,1.50\r\n', call('push', 3, 3, 'up'), LIST.replace('4,Ex', '\r\n4,Ex') + '5,Example Box,1.50\r\n', {'answers': 'suggested'}),
    ('remarks behind the last column sorted alone, the suggested answer, and one other change: no remark is lost',
     'no,item\n1,Example Pen,old\n2,Example Cup\n3,Example Bag,new\n4,Example Map\n5,Example Box,ask\n6,Example Jar\n', do(call('sort', 3, columns=[3]), put(3, 2, 'Example Mug')),
     'no,item\n1,Example Pen,old\n2,Example Mug\n3,Example Bag,new\n4,Example Map\n5,Example Box,ask\n6,Example Jar\n', {'answers': 'suggested'}),
    ('a cell deleted, and the person wants the row as it was', SHOPS, call('push', 3, 2, 'left'), SHOPS, {'answers': [['shifted-row', None, 3, 'keep']]}),
    ('a cell deleted, and it was meant', SHOPS, call('push', 3, 2, 'left'), SHOPS.replace('2 Sample Street,Jeddah,two@example.com', 'Jeddah,two@example.com,'), {'answers': [['shifted-row', None, 3, 'new']]}),
    ('a cell deleted, and nobody has answered yet: the other change goes on', SHOPS, do(call('push', 3, 2, 'left'), put(4, 3, 'Hail')), SHOPS.replace('Abha', 'Hail'), {'rest': 'stay'}),
    ('a row moved to the right, into a column that only one row has, and the person wants it as it was', 'a,b,c,d\n1,x,y,z\n2,p,q,r\n3,k,l,m,more\n', call('push', 2, 2, 'right'), 'a,b,c,d\n1,x,y,z\n2,p,q,r\n3,k,l,m,more\n',
     {'answers': [['shifted-row', None, 2, 'keep']]}),
    ('a comma without quotes had split a name: put together again, and the row has as many fields as the others', SHOPS.replace('Two,', 'Two, Ltd,'), do(call('push', 3, 2, 'left'), put(3, 1, 'Example Two, Ltd')),
     SHOPS.replace('Example Two', '"Example Two, Ltd"'), {}),
    ('a field too many: its empty cell deleted. No question, the row was wrong before', SHOPS.replace('Two,', 'Two,,'), call('push', 3, 2, 'left'), SHOPS, {}),
    ('a comma was missing: a cell inserted, the two values put into their columns', SHOPS.replace('Street,Jeddah', 'Street Jeddah'),
     do(call('push', 3, 3, 'right'), put(3, 2, '2 Sample Street'), put(3, 3, 'Jeddah')), SHOPS, {}),
    ('a remark behind the last column is taken out again', LIST.replace('0.99', '0.99,old price'), put(3, 4, None), LIST, {}),
    ('an empty field behind the last column that nobody touched stays', LIST.replace('0.99', '0.99,'), put(3, 3, 1.5), LIST.replace('0.99', '1.50,'), {}),
    ('a row with fewer fields', 'a,b,c,d\n1,2\n3,4,5,6\n', put(2, 4, 9), 'a,b,c,d\n1,2,,9\n3,4,5,6\n', {}),
    ('semicolons and decimal commas', 'no;price\n1;12,50\n2;0,99\n', put(3, 2, 13.5), 'no;price\n1;12,50\n2;13,50\n', {'answers': 'suggested'}),
    ('tabs, and a text with a tab', 'no\tnote\n1\tone\n', put(2, 2, 'a\tb'), 'no\tnote\n1\t"a\tb"\n', {}),
    ('one column: a comma needs quotes too', 'item\nExample Pen\nExample Cup\n', put(3, 1, 'Cup, red'), 'item\nExample Pen\n"Cup, red"\n', {}),
    ('illegal quotes nobody touched stay', 'no,size,note\n1,5" pipe,x\n2,"a"b,y\n', put(3, 3, 'z'), 'no,size,note\n1,5" pipe,x\n2,"a"b,z\n', {}),
    ('two new columns in the middle, and only the second one goes in', COLUMNS, do(call('insert_column', 2), call('insert_column', 3), put(1, 2, 'colour'), put(2, 2, 'red'), put(3, 2, 'blue'), *SIZE(3)),
     'no,size,item,qty\n1,M,Example Pen,2\n2,,Example Cup,3\n3,L,Example Bag,4\n', {'answers': [['column', -2, None, 'out'], ['column', -3, None, 'in']]}),
    ('two new columns at the right, and only the second one goes in', COLUMNS, do(put(1, 4, 'colour'), put(2, 4, 'red'), put(3, 4, 'blue'), *SIZE(5)),
     'no,item,qty,size\n1,Example Pen,2,M\n2,Example Cup,3,\n3,Example Bag,4,L\n', {'answers': [['column', -4, None, 'out'], ['column', -5, None, 'in']]}),
    ('a day in a new column and a day in the old column with the same number: every answer counts for one cell', LIST, days_in_two,
     'no,size,item,price\r\n1,M,Example Pen,2.50\r\n2,1-2,Example Mug,0.99\r\n3,,Example Bag,12.00\r\n4,,Example Map,7.25\r\n',
     {'answers': [['column', -2, None, 'in'], ['date', -2, 3, {'text': '1-2'}], ['date', 2, 3, {'text': 'Example Mug'}]]}),
    ('the same, and only the new column has its answer: the old one is still open', LIST, days_in_two, None, {'answers': [['column', -2, None, 'in'], ['date', -2, 3, {'text': '1-2'}]]}),
    ('switched on: the first column moved to the end, and short rows: every value stays below its title', SHORT, call('move_column', 1, 4),
     'item,qty,note,no\nExample Pen,2,x,1\nExample Cup,,,2\n\nExample Bag,4,y,3\n,,,5\n', {'allowed': ['added', 'moved']}),
    ('switched on: the second column moved to the end', SHORT, call('move_column', 2, 4),
     'no,qty,note,item\n1,2,x,Example Pen\n2,,,Example Cup\n\n3,4,y,Example Bag\n5\n', {'allowed': ['added', 'moved']}),
    ('switched on: the last column moved to the front', SHORT, call('move_column', 4, 1),
     'note,no,item,qty\nx,1,Example Pen,2\n,2,Example Cup\n\ny,3,Example Bag,4\n,5\n', {'allowed': ['added', 'moved']}),
    ('a new column goes in, and what stands in it beside short rows is left empty: they stay short', SHORT, do(put(1, 5, 'size'), put(2, 5, 'M'), put(3, 5, Err('#N/A')), put(4, 5, Err('#N/A'))),
     'no,item,qty,note,size\n1,Example Pen,2,x,M\n2,Example Cup\n\n3,Example Bag,4,y,\n5\n', {'answers': [['column', -5, None, 'in'], ['error', -5, 3, 'empty'], ['loose-row', None, 4, 'out'], ['error', -5, 4, 'empty']]}),
    ('two invoices with the same line, and the line of the first one changed', INVOICES, do(put(3, 3, 5), put(7, 3, 8)), INVOICES.replace('One,\nline,Pen,2', 'One,\nline,Pen,5').replace('Bag,7', 'Bag,8'), {}),
    ('the line of the first one deleted', INVOICES, do(call('delete_row', 3), put(6, 3, 8)), INVOICES.replace('One,\nline,Pen,2\n', 'One,\n').replace('Bag,7', 'Bag,8'), {}),
    ('the line of the first one changed, and a new line below the third', INVOICES, do(put(3, 3, 5), put(7, 3, 8), call('insert_row', 7), row(7, 'line', 'Cup', 4)),
     INVOICES.replace('One,\nline,Pen,2', 'One,\nline,Pen,5').replace('line,Bag,7', 'line,Cup,4\nline,Bag,8'), {}),
    ('two lines typed over, so that each one looks like the other', INVOICES.replace('Two,\nline,Pen,2', 'Two,\nline,Pen,3'), do(put(3, 3, 3), put(5, 3, 2)),
     INVOICES.replace('One,\nline,Pen,2', 'One,\nline,Pen,3'), {}),
    ('all prices raised, and three rows look like rows further down now', 'item,price\nPen,1.00\nPen,1.10\nCup,2.00\nPen,1.21\nCup,2.20\n',
     do(*[put(y, 2, v) for y, v in ((2, 1.1), (3, 1.21), (4, 2.2), (5, 1.33), (6, 2.42))]), 'item,price\nPen,1.10\nPen,1.21\nCup,2.20\nPen,1.33\nCup,2.42\n', {}),
    ('a field changed that had illegal quotes', 'no,size,note\n1,5" pipe,x\n2,"a"b,y\n', put(2, 2, '6" pipe'), 'no,size,note\n1,"6"" pipe",x\n2,"a"b,y\n', {}))]


# ---------------------------------------------------------------- answered, and then Excel saves again
Save = collections.namedtuple('Save', 'name csv first answers then asked new')      # asked: what is asked again. new: the CSV after the second save
nothing = do()
jar = row(6, 5, 'Example Jar', serial(2026, 12, 24))
jar_day = do(jar, put(6, 3, serial(2026, 12, 24), 'mm-dd-yy'))
two_jars = do(jar_day, row(7, 5, 'Example Jar'), put(7, 3, serial(2026, 12, 24), 'mm-dd-yy'))
cup = LIST.replace('0.99', '1.99')
KNOWN = [['date', 3, 3, {'text': '1.99'}]]
total = do(put(6, 1, 'Total'), put(6, 3, Formula('SUM(C2:C5)', 22.74)))
sizes = do(*[put(y, 4, v) for y, v in enumerate(('size', 'M', 'L'), 1)])
SIZES = 'no,item,price,size\r\n1,Example Pen,2.50,M\r\n2,Example Cup,0.99,L\r\n3,Example Bag,12.00,%s\r\n4,Example Map,7.25,%s\r\n'
CODES = 'no,code\n1,1.1\n2,A-7\n3,1.10\n'
SAVES = [Save(name, csv.encode(), first, answers, then, asked, new and new.encode()) for name, csv, first, answers, then, asked, new in (
    ('nothing new', LIST, date_in_price, KNOWN, nothing, [], cup),
    ('a row was put in above, so the question stands in another row', LIST, date_in_price, KNOWN, do(call('insert_row', 2), row(2, 5, 'Example Box', 1.5)), [],
     cup.replace('1,Ex', '5,Example Box,1.50\r\n1,Ex')),
    ('sorted in between', LIST, date_in_price, KNOWN, call('sort', 1, descending=True), [], cup),
    ('another day in the same cell', LIST, date_in_price, KNOWN, put(3, 3, serial(2026, 12, 25), 'mm-dd-yy'), ['date'], None),
    ('the same day in another cell too', LIST, date_in_price, KNOWN, put(4, 3, serial(2026, 12, 24), 'mm-dd-yy'), ['date'], None),
    ('another cell of the row', LIST, date_in_price, KNOWN, put(3, 2, 'New Cup'), [], cup.replace('Example Cup', 'New Cup')),
    ('the price typed again', LIST, date_in_price, KNOWN, put(3, 3, 1.5, '0.00'), [], LIST.replace('0.99', '1.50')),
    ('the price typed again, and Excel still shows it as a date', LIST, date_in_price, KNOWN, put(3, 3, 1.5), ['date'], None),
    ('the old price stays, and then too', LIST, date_in_price, [['date', 3, 3, 'keep']], put(5, 3, 8), [], LIST.replace('7.25', '8.00')),
    ('the day was fine, and now the cell shows a number', LIST, date_in_price, [['date', 3, 3, 'form']], put(3, 3, serial(2026, 12, 24), '0.00'), ['maybe-date'], None),
    ('the answer would write another text now', CODES, put(3, 2, 2.345, '0.0'), [['decimals', 2, 3, 'form']], put(3, 2, 2.345, '0.00'), ['decimals'], None),
    ('a new row', LIST, jar_day, [['date', 3, 6, {'text': '4.50'}]], call('sort', 1, descending=True), [], LIST + '5,Example Jar,4.50\r\n'),
    ('another cell of a new row: nobody can tell that it is the same row', LIST, jar_day, [['date', 3, 6, {'text': '4.50'}]], put(6, 2, 'New Jar'), ['date'], None),
    ('a formula in a new row has another result now, and it would be the same kind of question', LIST, do(row(6, 5, 'Example Jar'), put(6, 3, Formula('Rates!B2*3', 13.3333))), [['decimals', 3, 6, 'empty']],
     put(6, 3, Formula('Rates!B2*3', 7.1234)), ['decimals'], None),
    ('the same result, and another cell is new', LIST, do(row(6, 5, 'Example Jar'), put(6, 3, Formula('Rates!B2*3', 13.3333))), [['decimals', 3, 6, 'empty']],
     put(5, 3, 8), [], LIST.replace('7.25', '8.00') + '5,Example Jar,\r\n'),
    ('two equal new rows with two answers', LIST, two_jars, [['date', 3, 6, {'text': '4.50'}], ['date', 3, 7, {'text': '5.50'}]], nothing, ['date'], None),
    ('a row with totals stays out, and another price changes the total', LIST, total, [['total-row', None, 6, 'out']], do(put(5, 3, 8), put(6, 3, Formula('SUM(C2:C5)', 23.49))), [],
     LIST.replace('7.25', '8.00')),
    ('the total counts other rows now', LIST, total, [['total-row', None, 6, 'out']], put(6, 3, Formula('SUM(C2:C4)', 15.49)), ['total-row'], None),
    ('a new column goes in, and gets one more value', LIST, sizes, [['column', -4, None, 'in']], put(4, 4, 'S'), [], SIZES % ('S', '')),
    ('a second new column on its left', LIST, sizes, [['column', -4, None, 'in']], do(call('insert_column', 4), put(1, 4, 'colour'), put(2, 4, 'red')), ['column'], None),
    ('a new column goes in, and a day in it was answered', LIST, do(sizes, put(4, 4, serial(2026, 1, 2), 'd-mmm')), [['column', -4, None, 'in'], ['date', -4, 4, {'text': '1-2'}]], put(5, 4, 'S'), [],
     SIZES % ('1-2', 'S')),
    ('a new column stays out, and the person renames it', LIST, sizes, [['column', -4, None, 'out']], put(1, 4, 'Size'), ['column'], None),
    ('a second new column with the same title: which one was it?', LIST, sizes, [['column', -4, None, 'in']], do(put(1, 5, 'size'), put(3, 5, 'S')), ['column', 'column'], None),
    ('the titles were deleted, and the person wants them back', LIST, call('delete_row', 1), [['head', None, None, 'top']], put(4, 3, 8), [], LIST.replace('7.25', '8.00')))]


def build(c, table, module=core):
    """-> the workbook as Excel saves it after the edit"""
    source = module.Table(ORDERS.replace(b'100008', b'100009')) if c.edit == 'other' else table
    book = xl.Book(module.workbook_bytes(source, 'orders'))
    if callable(c.edit):
        c.edit(book, book.sheets[0])
    return book.bytes(**c.how)


def run(c):
    """-> (workbook, Result or Refused)"""
    table = core.Table(c.csv, system=c.options.get('system'))
    data = build(c, table)
    try:
        review = core.Review(data, c.csv, table.note(), c.options.get('allowed', ['added']))
        return data, review.result(c.options.get('answers', 'suggested'), c.options.get('order', 'old'), c.options.get('rest', 'wait'))
    except core.Refused as e:
        return data, e


def saved_twice(s):
    """-> (the first and the second workbook, the answers that still count, the second Result without an answer for the others)"""
    table = core.Table(s.csv)
    book = xl.Book(core.workbook_bytes(table, 'list'))
    s.first(book, book.sheets[0])
    one = book.bytes()
    memory = core.remember(core.Review(one, s.csv, table.note()).result(s.answers))
    s.then(book, book.sheets[0])
    two = book.bytes()
    review = core.Review(two, s.csv, table.note())
    answers = core.answers_again(review, memory)
    return one, two, answers, review.result(answers)


def asked_again(result):
    """-> the kind of every question that has no answer yet"""
    return sorted(q['kind'] for q in result.questions() if any(i['answer'] is None for i in q['items']))


def exact(e):
    """-> the new CSV, or None. Questions stay open here when no answer is given"""
    return run(Case('', e.name, e.csv, e.edit, '', '', {}, dict({'answers': None}, **e.options)))[1].csv


# What must stand in the CSV after some of the attacks, written by hand and not by the program. Each of them changes one cell. The words "written" alone would
# not notice a day too much or a zero too few
TEXTS = {
    'a price': '13.50', 'a price in cents there': '605.00', 'a high price among prices of this size': '46500.00', 'noon, the cell keeps its form': '0.50', 'a percentage, the cell keeps its form': '0.05',
    'a currency': '5.00', '00123': '123.00', 'thousands separators': '1234.50', 'spaces around it': '13.50', 'emptied': '', 'zero': '0.00', 'below zero': '-5.00', 'a new price typed as text': '5.00',
    'a real date': '2027-01-05', 'a real date that the cell shows in the Hijri calendar': '2027-01-05', 'dates counted from 1904': '2027-01-05', 'the strict form': '2027-01-05', 'numbers with 15 digits': '0.30',
    'numbers with a power': '0.30', 'TRUE among true and false': 'true', 'a whole number where 1.5, 2.25 and 3 stand': '6', 'a decimal there': '6.5', 'a whole number where 1.50, 2 and 3.25 stand': '6'}


def text_of(result):
    """-> the new text of the only changed cell"""
    return result.changed[0]['new'] if not isinstance(result, core.Refused) and len(result.changed) == 1 else None


def verdict(result):
    if isinstance(result, core.Refused):
        return 'refused ' + result.code
    kinds = [q['kind'] for q in result.questions()]
    looks = sorted({l[0] for e in result.changed + result.added for l in e['look']})
    out = 'asked ' + ', '.join(dict.fromkeys(kinds)) if kinds else 'same' if result.csv == result.table.data else 'written'
    if looks:
        out += ' (%s)' % ', '.join(looks)
    for word, names in (('note', result.notes), ('warning', result.warnings)):
        if names:
            out += ' (%s %s)' % (word, ', '.join(n[0] for n in names))
    return out


if __name__ == '__main__':
    wrong = 0
    for c in CASES:
        got = verdict(run(c)[1])
        if got != c.verdict:
            wrong += 1
            print('%s, %s: %s. Expected: %s' % (c.group, c.name, got, c.verdict))
        if c.name in TEXTS and text_of(run(c)[1]) != TEXTS[c.name]:
            wrong += 1
            print('%s, %s: %r. Expected: %r' % (c.group, c.name, text_of(run(c)[1]), TEXTS[c.name]))
    for e in EXACT:
        got = exact(e)
        if got != e.new:
            wrong += 1
            print('%s:\n  got      %r\n  expected %r' % (e.name, got, e.new))
    for s in SAVES:
        result = saved_twice(s)[3]
        asked = asked_again(result)
        if (asked, result.csv) != (s.asked, s.new):
            wrong += 1
            print('%s:\n  got      %s %r\n  expected %s %r' % (s.name, asked, result.csv, s.asked, s.new))
    print('%d cases, %d whole files and %d second saves, %d came out differently' % (len(CASES), len(EXACT), len(SAVES), wrong))
    sys.exit(bool(wrong))
