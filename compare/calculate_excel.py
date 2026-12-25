#!/usr/bin/env python3
"""Calculates what Excel alone makes of the samples when one price is changed: open sample-products.csv (or the Arabic one)
with a double click, type 14 into E5, save, close.

THIS IS A CALCULATION, NOT A MEASUREMENT. Replace the result by the file that real Excel for Windows has saved, before
anything of it goes public. The rules and where they are written (all pages by Microsoft, read on 24 and 25 Dec 2026):

  zeros in front go, long numbers as 1.23E+15     https://support.microsoft.com/en-us/office/keeping-leading-zeros-and-large-numbers-1bf7b935-36e1-4985-842f-5dfa51f85fe7
  codes become dates, digits around an E          https://support.microsoft.com/en-us/excel/set-automatic-data-conversions
  a CSV gets the values "as they are displayed",
  quotation marks only around values with a comma https://support.microsoft.com/en-us/excel/excel-formatting-and-features-that-are-not-transferred-to-other-file-formats

Arabic letters are left as they are here. Without a mark at the start of the file Excel may show them as strange signs:
  https://support.microsoft.com/en-us/office/opening-csv-utf-8-files-correctly-in-excel-8a935af5-3416-4edd-ba7e-3dfd2bc4a032

    python3 -I calculate_excel.py        writes excel-alone.calculated.csv and excel-alone-ar.calculated.csv
"""
import csv
import re
from pathlib import Path

HERE = Path(__file__).resolve().parent
MONTHS = 'Jan Feb Mar Apr May Jun Jul Aug Sep Oct Nov Dec'.split()


def shown(text):
    """What a cell shows after Excel has opened the CSV with the region United States"""
    m = re.fullmatch(r'([0-9]{1,2})-([0-9]{1,2})', text)
    if m and 1 <= int(m.group(1)) <= 12 and 1 <= int(m.group(2)) <= 31:
        return '%d-%s' % (int(m.group(2)), MONTHS[int(m.group(1)) - 1])
    if re.fullmatch(r'[0-9]+(\.[0-9]+)?[eE][0-9]+', text):
        return '%.2E' % float(text)
    if re.fullmatch(r'[0-9]+(\.[0-9]+)?', text):
        value = float(text)
        if value >= 1e11:
            digits, power = ('%.5e' % value).split('e')
            return '%sE+%02d' % (digits.rstrip('0').rstrip('.'), int(power))
        return '%.10g' % value
    return text


def main():
    for language in ('', '-ar'):
        with open(HERE.parent / 'sample' / ('sample-products%s.csv' % language), encoding='utf-8', newline='') as f:
            rows = [[shown(text) for text in row] for row in csv.reader(f)]
        rows[4][4] = '14'
        with open(HERE / ('excel-alone%s.calculated.csv' % language), 'w', encoding='utf-8', newline='') as f:
            csv.writer(f, lineterminator='\r\n').writerows(rows)


if __name__ == '__main__':
    main()
