"""Do the texts in listing.md keep the limits of the Microsoft Store?   python3 packaging/store/check_listing.py"""
import pathlib
import re
import sys

MOST = {'Short description': 270, 'Description': 10000, 'What a tester should know': 2000, 'Why it needs runFullTrust': 1000}
FEATURES, FEATURE, TERMS, TERM, WORDS = 20, 200, 7, 30, 21
OTHERS = ('excel', 'libreoffice', 'office', 'إكسل', 'اكسل', 'أوفيس', 'اوفيس')                                 # rule 10.1.3: no names of products of others in the search terms
FIRST = {'English': ('Excel', 'LibreOffice', 'needs'), 'Arabic': ('Excel', 'LibreOffice', 'يحتاج')}      # rule 10.2.4: what else is needed stands at the beginning


def main():
    text, bad, seen = (pathlib.Path(__file__).resolve().parent / 'listing.md').read_text('utf-8'), [], set()
    for lang, field, value in re.findall(r'^## (English|Arabic): (.+?)\n\n```text\n(.*?)\n```$', text, re.M | re.S):
        lines, where = value.split('\n'), '%s, %s' % (lang, field)
        seen.add((lang, field))
        if field in MOST and len(value) > MOST[field]:
            bad.append('%s: %d signs, allowed are %d' % (where, len(value), MOST[field]))
        if field == 'Description' and not all(word in lines[0] for word in FIRST[lang]):
            bad.append(where + ': the first line must say what else the PC needs')
        if field == 'Product features' and (len(lines) > FEATURES or max(map(len, lines)) > FEATURE):
            bad.append(where + ': too many or too long')
        if field == 'Search terms' and (len(lines) > TERMS or max(map(len, lines)) > TERM or len(value.split()) > WORDS):
            bad.append(where + ': too many or too long')
        if field == 'Search terms':
            bad += ['%s: %s is a product of somebody else' % (where, line) for line in lines if any(name in line.lower() for name in OTHERS)]
    for lang in FIRST:
        bad += ['%s: %s is missing' % (lang, field) for field in ('Short description', 'Description', 'Product features', 'Search terms') if (lang, field) not in seen]
    print('\n'.join(bad) or '%d texts, all within the limits' % len(seen))
    return bool(bad)


if __name__ == '__main__':
    sys.exit(main())
