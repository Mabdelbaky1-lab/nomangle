#!/usr/bin/env python3
"""Makes the sample files: the price list of an invented shop, in English and in Arabic, and a short list of genes.

    python3 -I make_sample.py        writes sample-products.csv, sample-products-ar.csv and sample-genes.csv next to this file

Nothing in the price lists is real. The phone numbers are from a range that the British regulator keeps free for films
(https://www.ofcom.org.uk/phones-and-broadband/phone-numbers/numbers-for-drama). The barcodes begin with 2, which is
kept free for use inside a shop. The files hold on purpose what Excel changes when it opens a CSV directly:
zeros in front (0104), long numbers (2000000001046), sizes that look like dates (1-2), a code that looks like a power
of ten (11E2), prices with a zero at the end (13.50), quotation marks around every value, line ends LF, UTF-8.

The names in sample-genes.csv are names of genes that Excel turns into dates or powers of ten, all other values are invented.
"""
from pathlib import Path

HEAD = ('SKU', 'Name', 'Size', 'Barcode', 'Price', 'Stock', 'Supplier phone'), \
       ('الرمز', 'الاسم', 'المقاس', 'الباركود', 'السعر', 'الكمية', 'جوال المورّد')
ONE = 'one size', 'مقاس واحد'
# name, name in Arabic, size, size in Arabic, price, stock. The first one stands in row 2
ITEMS = [
    ('Arabic coffee 500 g', 'قهوة عربية 500 جم', '500 g', '500 جم', '32.00', '60'),
    ('Dates, box 1 kg', 'تمر، علبة 1 كجم', '1 kg', '1 كجم', '18.00', '45'),
    ('Cotton shirt, kids', 'قميص قطن، أطفال', '1-2', '1-2', '29.00', '14'),
    ('Cardamom coffee 250 g', 'قهوة بالهيل 250 جم', '250 g', '250 جم', '13.50', '120'),
    ('Sidr honey 250 g', 'عسل سدر 250 جم', '250 g', '250 جم', '45.00', '30'),
    ('Copper tray 30 cm', 'صينية نحاس 30 سم', '30 cm', '30 سم', '22.00', '12'),
    ('Incense burner', 'مبخرة', *ONE, '9.50', '25'),
    ('Clay cup, small', 'كوب فخار، صغير', 'S', 'صغير', '6.00', '0'),
    ('Clay cup, large', 'كوب فخار، كبير', 'L', 'كبير', '8.00', '18'),
    ('Cotton shirt, kids', 'قميص قطن، أطفال', '3-4', '3-4', '29.00', '9'),
    ('Saffron tea 50 g', 'شاي بالزعفران 50 جم', '50 g', '50 جم', '14.00', '35'),
    ('Tea glasses, set', 'بيالات شاي، طقم', '6', '6', '24.00', '20'),
    ('Date syrup 500 ml', 'دبس تمر 500 مل', '500 ml', '500 مل', '11.00', '27'),
    ('Coffee pot, brass', 'دلة نحاسية', '1 l', '1 لتر', '85.00', '7'),
    ('Coffee cups, set', 'فناجين قهوة، طقم', '12', '12', '27.00', '16'),
    ('Dried mint 50 g', 'نعناع مجفف 50 جم', '50 g', '50 جم', '3.25', '80'),
    ('Black seed 200 g', 'حبة سوداء 200 جم', '200 g', '200 جم', '7.75', '52'),
    ('Sesame bars, 12 pieces', 'سمسمية، 12 قطعة', '12', '12', '16.00', '22'),
    ('Palm leaf basket', 'سلة من سعف النخل', 'M', 'وسط', '19.50', '11'),
    ('Wool blanket', 'بطانية صوف', '150 cm', '150 سم', '99.00', '6'),
    ('Ghee 400 g', 'سمن بلدي 400 جم', '400 g', '400 جم', '28.00', '24'),
    ('Dried lime 100 g', 'لومي 100 جم', '100 g', '100 جم', '5.40', '65'),
    ('Cinnamon sticks 80 g', 'أعواد قرفة 80 جم', '80 g', '80 جم', '6.90', '48'),
    ('Clay water jar', 'زير فخار', '5 l', '5 لتر', '54.00', '3'),
    ('Cotton shirt, kids', 'قميص قطن، أطفال', '5-6', '5-6', '29.00', '12'),
    ('Fig jam 300 g', 'مربى تين 300 جم', '300 g', '300 جم', '8.20', '31'),
    ('Reed mat', 'حصيرة خوص', '120 cm', '120 سم', '36.00', '10'),
    ('Oud oil 3 ml', 'دهن عود 3 مل', '3 ml', '3 مل', '75.00', '8'),
    ('Tea tin, empty', 'علبة شاي معدنية فارغة', *ONE, '4.10', '90'),
    ('Gift box, large', 'علبة هدايا، كبيرة', 'L', 'كبير', '60.00', '40'),
]
SPECIAL = {31: '11E2'}
# old names, as they stand in thousands of older lists. Since 2019 SEPT2 is called SEPTIN2 and MARCH1 is called MARCHF1:
# https://blog.genenames.org/newsletters/2020/08/28/Summer_newsletter/ . The last two are numbers of a mouse library.
GENES = [('gene', 'change', 'p_value', 'note'), ('TP53', '1.80', '0.0040', ''), ('SEPT2', '0.75', '0.0310', ''), ('MARCH1', '2.10', '0.0009', 'see page 1-4'),
         ('BRCA1', '1.05', '0.4100', ''), ('DEC1', '0.60', '0.0200', ''), ('SEPT9', '1.40', '0.0150', ''), ('EGFR', '2.75', '0.0001', ''),
         ('MARCH5', '0.90', '0.2700', ''), ('KRAS', '1.20', '0.1050', '"up, then down"'), ('OCT4', '3.10', '0.0002', ''),
         ('2310009E13', '0.85', '0.1900', ''), ('4930433E02', '1.15', '0.3300', '')]


def rows(ar):
    yield HEAD[ar]
    for i, item in enumerate(ITEMS):
        row = i + 2
        code = '%04d' % (101 + i)
        yield SPECIAL.get(row, code), item[ar], item[2 + ar], '20000000%05d' % ((101 + i) * 10 + i * 7 % 10), item[4], item[5], '07700900%03d' % (104 + row)


def main():
    here = Path(__file__).resolve().parent
    for ar, name in enumerate(('sample-products.csv', 'sample-products-ar.csv')):
        text = ''.join(','.join('"%s"' % f.replace('"', '""') for f in row) + '\n' for row in rows(ar))
        (here / name).write_bytes(text.encode('utf-8'))
        print(name, len(text.encode('utf-8')), 'bytes,', text.count('\n'), 'rows')
    text = ''.join(','.join(row) + '\n' for row in GENES)
    (here / 'sample-genes.csv').write_bytes(text.encode('ascii'))
    print('sample-genes.csv', len(text), 'bytes,', len(GENES), 'rows')


if __name__ == '__main__':
    main()
