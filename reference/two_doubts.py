#!/usr/bin/env python3
"""two_doubts.py: a second round of attacks, by somebody who did not write the rules. Two things are wrong with one value, or two accidents
happened to one column. Writes vectors/18-two-doubts.jsonl.gz, in the form of 8-attacks.

    python3 two_doubts.py            says what comes out for each one, and whether it is what stands here
    python3 two_doubts.py --write    writes the file, always the same bytes"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import cases as K  # noqa: E402
from cases import PRICE, QTY, call, do, put, row  # noqa: E402
from excel_form import Formula, serial  # noqa: E402

RLM, LRM, AR = '\u200f', '\u200e', str.maketrans('0123456789', '\u0660\u0661\u0662\u0663\u0664\u0665\u0666\u0667\u0668\u0669')
PRICES = 'no,price\n1,5.00\n2,12.50\n3,7.10\n4,8.10\n'
PHONES = 'n,phone\n1,0501234567\n2,0501234568\n3,0501234569\n'
DAYS = 'n,day\n1,2026-01-05\n2,2026-02-05\n3,2026-03-05\n'
COMMA = 'n,p\n1,"12,50"\n2,"13,20"\n3,"9,10"\n'
GROUPED = 'n,amount\n1,"1,234.50"\n2,"2,500.00"\n3,900.00\n'
CODES = 'id,code,city\n1,007,A\n2,008,B\n3,009,C\n4,010,D\n5,011,E\n'
CARDS = 'n,card\n1,1234567890123456\n2,1234567890123457\n3,1234567890123458\n'
LIST = 'order,customer,phone,price\n' + ''.join('%d,Name %c,05012345%02d,%d.50\n' % (1000 + i, 64 + i, i * 7 % 90 + 10, i * 3 + 5) for i in range(1, 13))
TWO_LISTS = 'id,v\n1,a\n2,b\n\nid,w\n1,c\n2,d\n'
TOTAL = 'n,p\n1,5\n2,4\n3,3\nTOTAL,12\n'
OUT = []


def go(group, name, csv, edit, verdict, suggested='', why='', how=None, **options):
    """suggested: the answer that stands first in the first question, 'keep' and so on, or '-' when nothing may be suggested"""
    OUT.append((K.Case(group, name, csv.encode(), edit, verdict, why, how or {}, options), suggested))


def by_hand(edit):
    def both(book, sheet):
        book.manual = True
        edit(book, sheet)
    return both


def phones(rows, back=False):
    """"Convert to number" on these rows of LIST"""
    return do(*[put(y, 3, float('05012345%02d' % ((y - 1) * 7 % 90 + 10))) for y in rows])


A = 'a second doubt behind the first'
go(A, 'invisible sign before Arabic digits, phones', PHONES, put(3, 2, LRM + '0501234567'.translate(AR)), 'asked hidden', 'form', 'both are cleaned in one step: 0501234567 is a good phone number')
go(A, 'invisible sign before 12,75, prices', PRICES, put(3, 2, RLM + '12,75'), 'asked hidden', 'keep', '12,75 alone would be asked about, so it is not suggested here')
go(A, 'invisible sign before a day number, prices', PRICES, put(3, 2, RLM + '46380'), 'asked hidden', 'keep', '46380 alone could be the day 2026-12-24')
go(A, 'invisible sign before a forgotten point, prices', PRICES, put(3, 2, RLM + '1250'), 'asked hidden', 'keep', '1250 alone is a hundred times as high as the others')
go(A, 'invisible sign before a day in another form', DAYS, put(3, 2, RLM + '5/1/2026'), 'asked hidden', 'keep', '5 January or 1 May: nobody can know')
go(A, 'invisible sign before a day with one digit', DAYS, put(3, 2, RLM + '2026-1-5'), 'asked hidden', 'keep', 'the answer in the form of the column is 2026-01-05')
go(A, 'invisible sign before a word, prices', PRICES, put(3, 2, RLM + 'free'), 'asked hidden', 'keep', 'no other price is a word')
go(A, 'invisible sign before =', 'n,t\n1,abc\n2,def\n3,ghi\n', put(3, 2, RLM + '=A1+1'), 'asked hidden', 'keep', 'the next program could count with it')
go(A, 'invisible sign before a good price', PRICES, put(3, 2, RLM + '12.75'), 'asked hidden', 'form', 'nothing else is wrong with it')
go(A, 'Arabic digits, a day in another form', DAYS, put(3, 2, '5/1/2026'.translate(AR)), 'asked digits', 'keep')
go(A, 'Arabic digits, a day number, prices', PRICES, put(3, 2, '46380'.translate(AR)), 'asked digits', 'keep')
go(A, 'Arabic digits, a forgotten point, prices', PRICES, put(3, 2, '1250'.translate(AR)), 'asked digits', 'keep')
go(A, 'Arabic digits, 12,75, prices', PRICES, put(3, 2, '12,75'.translate(AR)), 'asked digits', 'keep')
go(A, 'Arabic digits, a sign for thousands, prices', PRICES, put(3, 2, '\u0661\u066c\u0662\u0665\u0660'), 'asked digits', 'keep')
go(A, 'Arabic digits, minus behind, prices', PRICES, put(3, 2, '\u0665-'), 'asked digits', 'keep')
go(A, 'Arabic digits, the Arabic decimal sign, prices', PRICES, put(3, 2, '\u0661\u0662\u066b\u0667\u0665'), 'asked digits', 'form', '12.75 is a good price')
go(A, 'Arabic digits, a point, prices with commas', COMMA, put(3, 2, '12.75'.translate(AR)), 'asked digits', 'form', 'in the form of the column: 12,75')
go(A, '1250 typed into a cell that shows days, prices', PRICES, put(3, 2, 1250, 'd-mmm'), 'asked date', 'keep', 'the number is suggested only when nothing else is wrong with it')
go(A, '12.75 typed into a cell that shows days, prices', PRICES, put(3, 2, 12.75, 'd-mmm'), 'asked date', 'new')
go(A, 'five digits by the form of the cell, prices', PRICES, put(3, 2, 7, '00000'), 'asked form', 'keep', '00007 is no price')

B = 'an old result, and something else'
go(B, 'more digits than the column', PRICES, by_hand(put(3, 2, Formula('B2*1.15', 14.375))), 'asked stale (note formulas)', 'keep', 'Excel calculates only after F9. A rounded old result is still an old one')
go(B, 'nothing else', PRICES, by_hand(put(3, 2, Formula('B2*2', 10.0))), 'asked stale (note formulas)', 'keep')
go(B, 'shown as a day', PRICES, by_hand(put(3, 2, Formula('TODAY()', 46380.0), 'm/d/yy')), 'asked stale (note formulas)', 'keep')
go(B, 'far too high', PRICES, by_hand(put(3, 2, Formula('B2*1000', 5000.0))), 'asked stale (note formulas)', 'keep')
go(B, 'a phone without its zero', PHONES, by_hand(put(3, 2, Formula('VALUE(B2)+1', 501234599.0), '0')), 'asked stale (note formulas)', 'keep')
go(B, 'in a new row', PRICES, by_hand(do(put(6, 1, 5), put(6, 2, Formula('B2*1.15', 14.375)))), 'asked stale (note formulas)', '-')
go(B, 'shown as a percentage', PRICES, by_hand(put(3, 2, Formula('B2/100', 0.05), '0%')), 'asked stale (note formulas)', 'keep')

C = 'made to numbers, and then moved'
go(C, 'phones, then sorted without the others', LIST, do(phones(range(2, 14)), call('sort', 3, columns=[3], descending=True)), 'asked alone', 'keep', 'every phone would stand beside another person')
go(C, 'the same, and the person wants it', LIST, do(phones(range(2, 14)), call('sort', 3, columns=[3], descending=True)), 'asked alone', 'keep', 'with their zeros, as the column has them', answers=[['alone', 3, None, 'new']])
go(C, 'phones and prices, sorted without the names', LIST, do(phones(range(2, 14)), call('sort', 3, columns=[3, 4], descending=True)), 'asked alone', 'keep')
go(C, 'phones, then one cell pushed up', LIST, do(phones(range(2, 14)), call('push', 4, 3, 'up')), 'asked alone, twin', 'keep', 'the ones above it did not move')
go(C, 'prices made to texts, then sorted without the others', LIST, do(*[put(y, 4, '%d.50' % ((y - 1) * 3 + 5), '@') for y in range(2, 14)], call('sort', 4, columns=[4], descending=True)), 'asked alone', 'keep')
go(C, 'half of the phones, the order is the same', LIST, phones(range(2, 8)), 'asked twin', 'keep', 'nothing moved')
go(C, 'prices with commas made to numbers, then sorted without the others, wanted', 'no,price\n1,"5,00"\n2,"12,50"\n3,"7,10"\n4,"8,10"\n5,"9,00"\n',
   do(*[put(y, 2, v) for y, v in enumerate([12.5, 5.0, 8.1, 7.1, 9.0], 2)]), 'asked alone, twin', 'keep', '12,50 and not 12.5', answers=[['alone', 2, None, 'new'], ['twin', 2, None, 'keep']])
go(C, 'a year as title, a small list', '2026,name\n5.00,a\n6.00,b\n7.00,c\n', do(put(2, 1, 6.0), put(3, 1, 7.0), put(4, 1, 5.0)), 'asked alone', 'keep')

D = 'more ideas'
go(D, 'a percent sign that is only a text of the form', PRICES, put(3, 2, 5, '0.00"%"'), None)
go(D, 'percent in a column of texts', 'n,p\n1,5%\n2,7%\n3,9%\n', put(3, 2, 8, '0"%"'), None)
go(D, 'days counted from 1904, prices', PRICES, put(3, 2, 46380 - 1462), None, how={'epoch1904': True})
go(D, 'days counted from 1904, days', DAYS, put(3, 2, serial(2026, 4, 5) - 1462, 'm/d/yy'), None, how={'epoch1904': True})
go(D, 'a time among times', 'n,opens\n1,08:30\n2,09:00\n3,10:15\n', put(3, 2, 8.75 / 24, 'h:mm'), None)
go(D, 'a time among times with seconds', 'n,opens\n1,08:30:00\n2,09:00:00\n3,10:15:00\n', put(3, 2, 8.75 / 24, 'h:mm'), None)
go(D, 'Arabic digits, phones', PHONES, put(3, 2, '0501234567'.translate(AR)), None)
go(D, 'wide digits, prices', PRICES, put(3, 2, '\uff15.\uff10\uff10'), None)
go(D, '966501234567 among 05', PHONES, put(3, 2, 966501234567), None)
go(D, 'shown in thousands', PRICES, put(3, 2, 12500, '0.0,'), None)
go(D, 'the form hides the minus', PRICES, put(3, 2, -5, '0.00;0.00'), None)
go(D, 'the form shows a word for a number below 0', PRICES, put(3, 2, -5, '0.00;"none"'), None)
go(D, 'the form hides 0', PRICES, put(3, 2, 0, '0.00;-0.00;;@'), None)
for text in ('007', '1,234.50', '1.234,50', '(5.00)', '5-', '12,5', '1 250', '1.250'):
    go(D, 'the text %s in prices' % text, PRICES, put(3, 2, text, '@'), None)
go(D, 'the text 1,250 where numbers have three digits behind the point', 'n,kg\n1,1.500\n2,2.250\n3,3.125\n', put(3, 2, '1,250', '@'), None)
go(D, 'a price in millions among groups of three', GROUPED, put(3, 2, 1500000, '#,##0'), None)
go(D, 'version 10 over 10.0', 'n,ver\n1,10.0\n2,10.1\n3,10.10\n4,9.8\n', put(2, 2, 10), None)
go(D, 'a new row with a phone as number', PHONES, row(5, 4, 501234567), None)
go(D, 'a card number with 16 digits as number', CARDS, put(3, 2, 1234567890123450), None)
go(D, 'all card numbers made to numbers', CARDS, do(*[put(y, 2, 1234567890123450) for y in (2, 3, 4)]), None)
go(D, '0x1F became 0', 'n,code\n1,0x1F\n2,0x2A\n3,0x3B\n', put(2, 2, 0), None)
go(D, 'version 1.10 became a day', 'n,v\n1,1.9\n2,1.10\n3,1.11\n', put(3, 2, serial(2026, 1, 10), 'd-mmm'), None)
go(D, '24.12 typed among 24.12.2026', 'n,d\n1,24.12.2026\n2,25.12.2026\n3,26.12.2026\n', put(3, 2, 24.12), None)
go(D, 'a real day among 01/02/2026', 'n,d\n1,01/02/2026\n2,03/04/2026\n3,05/06/2026\n', put(3, 2, serial(2027, 1, 2), 'm/d/yy'), None)
go(D, 'codes made to numbers, one of them is another one', CODES, do(put(2, 2, 7), put(3, 2, 8), put(4, 2, 90), put(5, 2, 10), put(6, 2, 11)), None)
go(D, 'codes made to numbers, two of them changed places', CODES, do(put(2, 2, 8), put(3, 2, 7), put(4, 2, 9), put(5, 2, 10), put(6, 2, 11)), None)
go(D, 'codes made to numbers, one other one, then all sorted', CODES, do(put(2, 2, 7), put(3, 2, 8), put(4, 2, 90), put(5, 2, 10), put(6, 2, 11), call('sort', 2, descending=True)), None)
go(D, 'two rows typed over completely', CODES, row(2, 9, 7, 'Q'), None)
go(D, 'a row removed, its number typed over the next one', CODES, do(call('delete_row', 3), put(3, 1, 2)), None)
go(D, 'two rows changed their numbers', CODES, do(put(2, 1, 2), put(3, 1, 1)), None)
go(D, 'two columns pushed up together', K.ORDERS.decode() if isinstance(K.ORDERS, bytes) else K.ORDERS, do(call('push', 3, PRICE, 'up'), call('push', 3, QTY, 'up')), None)
go(D, 'a title became a number', PRICES, put(1, 2, 2027), None)
go(D, 'a title is gone', PRICES, put(1, 2, None), None)
go(D, 'two titles changed places', 'a,b,c\n1,2,3\n4,5,6\n7,8,9\n', do(put(1, 1, 'b'), put(1, 2, 'a')), None)
go(D, 'no line end at the end, a new row', 'n,p\n1,5\n2,4\n3,3', row(5, 4, 9), None)
go(D, 'no line end at the end, the new order', 'n,p\n1,5\n2,4\n3,3', call('sort', 2), None, order='new')
go(D, 'a total in the last line, all sorted, a new row', TOTAL, do(call('sort', 2, bottom=4), row(6, 4, 9)), None)
go(D, 'a total in the last line, a new row above it', TOTAL, do(call('insert_row', 5), row(5, 4, 9)), None)
go(D, 'two lists in one file', TWO_LISTS, do(put(2, 2, 'q'), put(6, 2, 'r')), None)
go(D, 'two lists in one file, a row removed', TWO_LISTS, call('delete_row', 2), None)
go(D, 'sep=; and the new order', 'sep=;\nn;p\n1;5\n2;4\n3;3\n', call('sort', 2), None, order='new')
go(D, 'a value far below the list', 'a,b,c\n1,2,\n4,5,\n', put(9, 3, 'x'), None)
go(D, 'a value behind the end of a short row', 'a,b,c,d\n1,2\n3,4,5,6\n7,8,9,1\n', put(2, 4, 'x'), None)
go(D, 'a field too many, changed', 'a,b\n1,2,EXTRA\n3,4\n5,6\n', put(2, 3, 'other'), None)
go(D, 'a field too many, emptied', 'a,b\n1,2,EXTRA\n3,4\n5,6\n', put(2, 3, None), None)


E = 'a number that is much too long'
STOCK = 'code,name,price,stock\n0101,Tea,12.50,4\n0102,Dates,18.00,5\n0103,Honey,45.00,6\n0104,Salt,3.25,7\n'
EANS = 'no,barcode\n1,6281000012345\n2,6281000012352\n3,6281000012369\n4,6281000012376\n'
go(E, 'a barcode read into the stock', STOCK, put(3, 4, 6281000012345), 'written (length)')
go(E, '12 digits in the stock', STOCK, put(3, 4, 100000000000), 'written (length)')
go(E, '11 digits in the stock', STOCK, put(3, 4, 99999999999), 'written (high)')
go(E, 'a barcode read into the stock of a row without stock', STOCK.replace('18.00,5', '18.00,'), put(3, 4, 6281000012345), 'written (length)')
go(E, 'a new row with a barcode in the stock', STOCK, row(6, '0105', 'Figs', 7.75, 6281000012345), None)
go(E, 'a barcode read into a price', STOCK, put(3, 3, 6281000012345), 'asked far', 'keep')
go(E, 'a barcode read into the name', STOCK, put(3, 2, '6281000012345', '@'), 'written (length)')
go(E, 'a barcode read into a short code', STOCK, put(3, 1, '6281000012345', '@'), 'written (length)')
go(E, 'the first barcodes in an empty column', STOCK.replace('stock', 'barcode').replace(',4\n', ',\n').replace(',5\n', ',\n').replace(',6\n', ',\n').replace(',7\n', ',\n'),
   do(put(2, 4, '6281000012345', '@'), put(3, 4, '6281000012352', '@')), 'written')
go(E, 'another barcode among barcodes', EANS, put(3, 2, '6281000012383', '@'), 'written')
go(E, 'a barcode among short numbers of articles', EANS.replace('62810000', ''), put(3, 2, 6281000012345), 'written (length)')


def main():
    wrong, again = 0, []
    for c, suggested in OUT:
        result = K.run(c)[1]
        got = K.verdict(result)
        first = next((i for q in result.questions() for i in q['items']), None) if hasattr(result, 'questions') else None
        lead = '' if first is None else first['suggested'] or '-'
        if c.verdict is None:
            again.append(c._replace(verdict=got))
        else:
            again.append(c)
            if got != c.verdict or suggested and lead != suggested:
                wrong += 1
                print('%s, %s: %s, suggested %s. Expected: %s, %s' % (c.group, c.name, got, lead, c.verdict, suggested))
        if '-v' in sys.argv:
            print('%-32s %-60s %s [%s]' % (c.group, c.name, got, lead))
    print('%d cases, %d came out differently' % (len(OUT), wrong))
    if '--write' in sys.argv and not wrong:
        import make_vectors
        make_vectors.attacks(again, [], '18-two-doubts.jsonl.gz', 'A second round of attacks, by somebody who did not write the rules, in the form of 8-attacks. In the first three groups two things are wrong at once: '
                             'an answer must never jump over the second one. suggested in the report counts as much as the new CSV.')
    return wrong


if __name__ == '__main__':
    sys.exit(1 if main() else 0)
